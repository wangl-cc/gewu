use std::sync::Arc;

use arrow::array::{ArrayRef, Int32Array, StringArray};

use crate::{ColumnFilter, ColumnId, Error, Filter};

#[test]
fn combined_filters_preserve_source_rows_after_a_failed_query() {
    let len = 140_000;
    let numbers: ArrayRef = Arc::new(Int32Array::from_iter_values(0..len));
    let groups: ArrayRef = Arc::new(Int32Array::from_iter_values((0..len).map(|i| i % 3)));
    let text: ArrayRef = Arc::new(StringArray::from_iter_values(
        (0..len).map(|i| if i % 2 == 0 { "keep" } else { "skip" }),
    ));
    let doc = crate::dataset::fixture::from_columns(vec![
        ("id", numbers),
        ("group", groups),
        ("text", text),
    ]);
    let (c0, c1, c2) = (
        ColumnId::from_raw(0),
        ColumnId::from_raw(1),
        ColumnId::from_raw(2),
    );
    let view = doc
        .filter(&[
            doc.unfiltered()
                .unsorted()
                .exact_filter_for_cell(c1, crate::ViewRow(2))
                .unwrap()
                .unwrap(),
            ColumnFilter {
                column: c0,
                filter: Filter::range(Some("65530.5".into()), Some("131080".into()), false),
            },
            ColumnFilter {
                column: c2,
                filter: Filter::contains("keep".into(), false, false),
            },
        ])
        .unwrap()
        .unsorted();
    let expected = (65531..=131080)
        .filter(|i| i % 3 == 2 && i % 2 == 0)
        .map(|i| i as u64)
        .collect::<Vec<_>>();
    assert_eq!(
        view.source_rows(crate::ViewRow(0), len as u32)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        expected
    );

    let invalid = [ColumnFilter {
        column: c0,
        filter: Filter::range(Some("20".into()), Some("10".into()), false),
    }];
    assert!(matches!(
        doc.filter(&invalid),
        Err(Error::Filter(crate::FilterError::ReversedRange { .. }))
    ));
    assert_eq!(
        view.source_rows(crate::ViewRow(0), 1)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        expected[..1]
    );
}

#[test]
fn text_and_range_filters_intersect_in_either_order() {
    let len = 50_000;
    let numbers: ArrayRef = Arc::new(Int32Array::from_iter_values(0..len));
    let text: ArrayRef = Arc::new(StringArray::from_iter_values(
        (0..len).map(|i| if i % 5 == 0 { "match_target" } else { "other" }),
    ));
    let dataset = crate::dataset::fixture::from_columns(vec![("id", numbers), ("text", text)]);
    let (c0, c1) = (ColumnId::from_raw(0), ColumnId::from_raw(1));
    assert_eq!(dataset.n_rows(), len as usize);
    assert_eq!(dataset.unfiltered().row_count() as usize, len as usize);

    let text = ColumnFilter {
        column: c1,
        filter: Filter::contains("match_target".into(), true, false),
    };
    let range = ColumnFilter {
        column: c0,
        filter: Filter::range(Some("100".into()), Some("200".into()), false),
    };

    let expected: Vec<u64> = (100..=200)
        .filter(|i| i % 5 == 0)
        .map(|i| i as u64)
        .collect();
    for filters in [[text.clone(), range.clone()], [range, text]] {
        let view = dataset.filter(&filters).unwrap().unsorted();
        assert_eq!(
            view.source_rows(crate::ViewRow(0), 100)
                .map(|r| r.0)
                .collect::<Vec<_>>(),
            expected
        );
    }
}
