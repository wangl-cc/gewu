use std::io::Write;

use gewu_core::{ColumnId, ColumnSort};

use super::*;

#[test]
fn equal_display_rows_can_have_different_filter_choices() {
    use gewu_core::Filter;

    let mut file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    write!(file, "city,score\nA,99\nB,65\nA,95\n").unwrap();
    let dataset = Arc::new(Dataset::open(file.path()).unwrap());
    let city = dataset.column_id("city").unwrap();
    let score = dataset.column_id("score").unwrap();
    let mut query = TableQuery::default();
    query.set_filter(city, Filter::contains("A".into(), true, false));
    let by_city = AppliedView::new(dataset).applying(Arc::new(query)).unwrap();
    let mut query = TableQuery::default();
    query.set_filter(score, Filter::range(Some("90".into()), None, false));
    let by_score = by_city.applying(Arc::new(query)).unwrap();
    let rows = |v: &AppliedView| {
        v.view()
            .source_rows(gewu_core::ViewRow(0), 3)
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&by_city), rows(&by_score));
    assert!(!Arc::ptr_eq(by_city.analyses(), by_score.analyses()));
    let choices = |v: &AppliedView| {
        let values = v.analyses().filter_choices(city).unwrap();
        values.values.as_ref().unwrap().len()
    };
    // The editor ignores its own condition but still applies the score filter.
    assert_eq!(choices(&by_city), 2);
    assert_eq!(choices(&by_score), 1);
}

#[test]
fn unchanged_rows_share_results_and_failed_queries_preserve_the_snapshot() {
    let mut file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    write!(file, "score\n3\n1\n").unwrap();
    let dataset = Arc::new(Dataset::open(file.path()).unwrap());
    let score = dataset.column_id("score").unwrap();
    let original = AppliedView::new(dataset);
    let same = original.applying(Arc::default()).unwrap();
    assert!(Arc::ptr_eq(original.view(), same.view()));
    let statistics = original.analyses().statistics(score).unwrap();
    let query = |column| {
        let mut query = TableQuery::default();
        query.edit_sort(SortEdit::SetDirection(ColumnSort {
            column,
            descending: false,
        }));
        Arc::new(query)
    };
    let sorted = original.applying(query(score)).unwrap();
    assert!(Arc::ptr_eq(original.filtered(), sorted.filtered()));
    assert!(Arc::ptr_eq(original.analyses(), sorted.analyses()));
    assert!(Arc::ptr_eq(
        &statistics,
        &sorted.analyses().statistics(score).unwrap()
    ));
    assert_eq!(
        sorted
            .view()
            .source_rows(gewu_core::ViewRow(0), 2)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [1, 0]
    );
    assert!(sorted.applying(query(ColumnId::from_raw(100))).is_err());
    assert_eq!(
        sorted
            .view()
            .source_rows(gewu_core::ViewRow(0), 2)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [1, 0]
    );
}
