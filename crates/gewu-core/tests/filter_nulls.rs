#![cfg(feature = "parquet")]

use std::sync::Arc;

use arrow::array::{ArrayRef, Float64Array, RecordBatch, StringArray};
use gewu_core::{ColumnFilter, ColumnId, Filter};
use parquet::arrow::ArrowWriter;

fn document() -> Arc<gewu_core::Dataset> {
    let score: ArrayRef = Arc::new(Float64Array::from(vec![
        None,
        Some(1.0),
        Some(2.0),
        Some(3.0),
        None,
        Some(f64::NAN),
        Some(2.0),
    ]));
    let text: ArrayRef = Arc::new(StringArray::from(vec![
        None,
        Some("alpha"),
        Some("beta"),
        Some("alphabet"),
        Some("alpha"),
        Some("alphabet"),
        None,
    ]));
    let category: ArrayRef = Arc::new(StringArray::from(vec!["A", "A", "B", "A", "B", "A", "A"]));
    let marker: ArrayRef = Arc::new(StringArray::from(vec![
        "needle", "needle", "needle", "other", "needle", "needle", "other",
    ]));
    let batch = RecordBatch::try_from_iter(vec![
        ("score", score),
        ("text", text),
        ("category", category),
        ("marker", marker),
    ])
    .unwrap();
    let file = tempfile::NamedTempFile::new().unwrap();
    let mut writer = ArrowWriter::try_new(file.reopen().unwrap(), batch.schema(), None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    Arc::new(gewu_core::Dataset::open(file.path()).unwrap())
}

fn range(include_nulls: bool) -> Filter {
    Filter::range(Some("1".into()), Some("2".into()), include_nulls)
}

fn contains(include_nulls: bool) -> Filter {
    Filter::contains("ALPHA".into(), false, include_nulls)
}

fn rows(doc: &Arc<gewu_core::Dataset>, filters: &[ColumnFilter]) -> Vec<u64> {
    let view = doc.filter(filters).unwrap().unsorted();
    view.source_rows(gewu_core::ViewRow(0), 20)
        .map(|r| r.0)
        .collect::<Vec<_>>()
}

#[test]
fn range_null_policy_keeps_nulls_without_matching_nan_or_outside_values() {
    let doc = document();
    let c0 = ColumnId::from_raw(0);
    for (filter, expected) in [
        (range(false), vec![1, 2, 6]),
        (range(true), vec![0, 1, 2, 4, 6]),
        (Filter::OnlyNulls, vec![0, 4]),
        (Filter::NotNull, vec![1, 2, 3, 5, 6]),
    ] {
        assert_eq!(rows(&doc, &[ColumnFilter { column: c0, filter }]), expected);
    }
}

#[test]
fn contains_null_policy_preserves_case_matching_and_only_nulls() {
    let doc = document();
    let c1 = ColumnId::from_raw(1);
    for (filter, expected) in [
        (contains(false), vec![1, 3, 4, 5]),
        (contains(true), vec![0, 1, 3, 4, 5, 6]),
        (Filter::contains("ALPHA".into(), true, true), vec![0, 6]),
        (Filter::OnlyNulls, vec![0, 6]),
    ] {
        assert_eq!(rows(&doc, &[ColumnFilter { column: c1, filter }]), expected);
    }
}

#[test]
fn included_nulls_still_obey_other_column_filters() {
    let doc = document();
    let (c0, c1, c2, c3) = (
        ColumnId::from_raw(0),
        ColumnId::from_raw(1),
        ColumnId::from_raw(2),
        ColumnId::from_raw(3),
    );
    for (filter, expected) in [(range(true), vec![0, 1]), (contains(true), vec![0, 1, 5])] {
        let col = if matches!(filter, Filter::Condition {
            condition: gewu_core::FilterCondition::Range { .. },
            ..
        }) {
            c0
        } else {
            c1
        };
        assert_eq!(
            rows(&doc, &[
                ColumnFilter {
                    column: col,
                    filter
                },
                ColumnFilter {
                    column: c2,
                    filter: Filter::exact(vec!["A".into()], false, false),
                },
                ColumnFilter {
                    column: c3,
                    filter: Filter::contains("needle".into(), false, false),
                },
            ]),
            expected
        );
    }
}

#[test]
fn exact_values_combine_with_an_independent_null_policy() {
    let doc = document();
    let c1 = ColumnId::from_raw(1);
    for (values, include_nulls, expected) in [
        (vec![], true, vec![0, 6]),
        (vec!["alpha".into()], false, vec![1, 4]),
        (vec!["beta".into()], true, vec![0, 2, 6]),
    ] {
        assert_eq!(
            rows(&doc, &[ColumnFilter {
                column: c1,
                filter: Filter::exact(values, false, include_nulls),
            }]),
            expected
        );
    }
}

#[test]
fn choices_count_included_nulls_and_respect_the_other_filters() {
    let doc = document();
    let (c0, c2, c3) = (
        ColumnId::from_raw(0),
        ColumnId::from_raw(2),
        ColumnId::from_raw(3),
    );
    let filters = [
        ColumnFilter {
            column: c0,
            filter: range(true),
        },
        ColumnFilter {
            column: c2,
            filter: Filter::exact(vec!["A".into()], false, false),
        },
        ColumnFilter {
            column: c3,
            filter: Filter::contains("needle".into(), false, false),
        },
    ];
    let filtered = doc.filter(&filters).unwrap();
    let values = filtered.filter_choices(c2).unwrap().values.unwrap();
    assert_eq!(
        values
            .iter()
            .map(|value| (value.value.as_str(), value.count))
            .collect::<Vec<_>>(),
        [("A", 2), ("B", 2)],
        "The edited column's own filter does not hide its alternatives"
    );

    // Without its own range filter, column 0 keeps the rows the other filters
    // leave; included nulls are counted separately from values.
    let choices = filtered.filter_choices(c0).unwrap();
    let values = choices.values.unwrap();
    let others = doc.filter(&filters[1..]).unwrap();
    assert_eq!(
        values.iter().map(|value| value.count).sum::<u64>() + choices.null_count,
        others.row_count()
    );
    assert!(choices.null_count >= 1);
}
