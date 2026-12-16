#![cfg(feature = "parquet")]

use std::sync::Arc;

use arrow::array::{ArrayRef, Int32Array, RecordBatch, StringArray};
use gewu_core::{ColumnFilter, ColumnId, Error, Filter};
use parquet::arrow::ArrowWriter;

#[test]
fn batch_queries_preserve_source_codes_composition_and_highlights() {
    let len = 140_000;
    let numbers: ArrayRef = Arc::new(Int32Array::from_iter_values(0..len));
    let groups: ArrayRef = Arc::new(Int32Array::from_iter_values((0..len).map(|i| i % 3)));
    let text: ArrayRef = Arc::new(StringArray::from_iter_values((0..len).map(|i| {
        if i % 2 == 0 {
            "keep"
        } else {
            "skip"
        }
    })));
    let batch =
        RecordBatch::try_from_iter(vec![("id", numbers), ("group", groups), ("text", text)])
            .unwrap();
    let file = tempfile::NamedTempFile::new().unwrap();
    let mut writer = ArrowWriter::try_new(file.reopen().unwrap(), batch.schema(), None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    let doc = Arc::new(gewu_core::Dataset::open(file.path()).unwrap());
    let (c0, c1, c2) = (
        ColumnId::from_raw(0),
        ColumnId::from_raw(1),
        ColumnId::from_raw(2),
    );
    let view = doc
        .filter(&[
            ColumnFilter {
                column: c1,
                filter: Filter::exact(vec!["2".into()], false, false),
            },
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
        view.source_rows(gewu_core::ViewRow(0), len as u32)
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
        Err(Error::Filter(gewu_core::FilterError::ReversedRange { .. }))
    ));
    assert_eq!(
        view.source_rows(gewu_core::ViewRow(0), 1)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        expected[..1]
    );
}

#[test]
fn query_spec_reorders_predicates_by_cost_and_shares_dataset() {
    let len = 50_000;
    let numbers: ArrayRef = Arc::new(Int32Array::from_iter_values(0..len));
    let text: ArrayRef = Arc::new(StringArray::from_iter_values((0..len).map(|i| {
        if i % 5 == 0 {
            "match_target"
        } else {
            "other"
        }
    })));
    let batch = RecordBatch::try_from_iter(vec![("id", numbers), ("text", text)]).unwrap();
    let file = tempfile::NamedTempFile::new().unwrap();
    let mut writer = ArrowWriter::try_new(file.reopen().unwrap(), batch.schema(), None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();

    let dataset = Arc::new(gewu_core::Dataset::open(file.path()).unwrap());
    let (c0, c1) = (ColumnId::from_raw(0), ColumnId::from_raw(1));
    assert_eq!(dataset.n_rows(), len as usize);
    assert_eq!(dataset.unfiltered().row_count() as usize, len as usize);

    // Pass filters in reverse cost order: expensive text search first, cheap range second.
    let expensive_first = [
        ColumnFilter {
            column: c1,
            filter: Filter::contains("match_target".into(), true, false),
        },
        ColumnFilter {
            column: c0,
            filter: Filter::range(Some("100".into()), Some("200".into()), false),
        },
    ];

    let view = dataset.filter(&expensive_first).unwrap().unsorted();
    let expected: Vec<u64> = (100..=200)
        .filter(|i| i % 5 == 0)
        .map(|i| i as u64)
        .collect();
    assert_eq!(
        view.source_rows(gewu_core::ViewRow(0), 100)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        expected
    );
}
