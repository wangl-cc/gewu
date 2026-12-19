use std::sync::Arc;

use arrow::array::{Int64Array, StringArray};

use crate::{AxisScale, ColumnFilter, Error, Filter, FilteredView};

#[test]
fn analysis_and_scatter_remain_bound_to_independent_views() {
    let dataset = crate::dataset::fixture::from_columns(vec![
        ("number", Arc::new(Int64Array::from(vec![1, 2, 3]))),
        ("text", Arc::new(StringArray::from(vec!["a", "b", "b"]))),
        ("x", Arc::new(Int64Array::from(vec![30, 20, 10]))),
    ]);
    let c0 = dataset.column_id("number").unwrap();
    let c1 = dataset.column_id("text").unwrap();
    let x = dataset.column_id("x").unwrap();
    let original = dataset.unfiltered();
    let current = dataset
        .filter(&[ColumnFilter {
            column: c1,
            filter: Filter::contains("b".into(), true, false),
        }])
        .unwrap();
    drop(dataset);
    assert_eq!(original.statistics(c0).unwrap().mean, Some(2.0));
    assert_eq!(current.statistics(c0).unwrap().mean, Some(2.5));
    assert_eq!(
        current
            .statistics(c0)
            .unwrap()
            .median
            .as_ref()
            .map(|v| v.label.as_str()),
        Some("2.5")
    );
    let scatter = |view: &FilteredView, x| {
        view.scatter(x, c0, 8, AxisScale::Linear, AxisScale::Linear)
            .unwrap()
    };
    assert_eq!(scatter(&original, None).eligible_rows, 3);
    assert_eq!(
        scatter(&current, Some(x))
            .points()
            .iter()
            .map(|p| (p.source_row.0, p.x, p.y))
            .collect::<Vec<_>>(),
        [(1, 20., 2.), (2, 10., 3.)]
    );
    assert_eq!(original.count_nulls(c0).unwrap(), 0);
    assert!(matches!(current.statistics(c1), Err(Error::Analysis(_))));
}

#[test]
fn analysis_distribution_includes_the_columns_own_filter() {
    let doc = crate::dataset::fixture::from_columns(vec![(
        "id",
        Arc::new(Int64Array::from(vec![3, 1, 4, 2, 9_007_199_254_740_993])),
    )]);
    let c0 = doc.column_id("id").unwrap();
    let filters = [ColumnFilter {
        column: c0,
        filter: Filter::range(Some("2".into()), Some("4".into()), false),
    }];
    let view = doc.filter(&filters).unwrap();
    let filter_histogram = view
        .filter_distribution(c0, 8, AxisScale::Linear)
        .map(|result| result.expect("histogram domain").histogram)
        .unwrap();
    let view_histogram = view
        .distribution_with_ranges(c0, 8, AxisScale::Linear)
        .unwrap()
        .histogram;
    // The editor's histogram ignores the column's own filter; analysis does not.
    assert_eq!(filter_histogram.counts.iter().sum::<u64>(), 5);
    assert_eq!(view_histogram.counts.iter().sum::<u64>(), 3);
    let _other = doc.filter(&[]).unwrap();
    assert_eq!(
        view.distribution(c0, 8, AxisScale::Linear).unwrap().counts,
        view_histogram.counts
    );
}
