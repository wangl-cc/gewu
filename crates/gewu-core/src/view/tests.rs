use arrow::array::{Int32Array, StringArray};

use super::*;
use crate::{AxisScale, ColumnError, ColumnFilter, ColumnOperation, Error, Filter};

fn dataset() -> Arc<Dataset> {
    let numbers: ArrayRef = Arc::new(Int32Array::from_iter_values(0..12_000));
    let labels: ArrayRef = Arc::new(StringArray::from_iter_values(
        (0..12_000).map(|row| if row % 2 == 0 { "even" } else { "odd" }),
    ));
    crate::dataset::fixture::from_columns(vec![("number", numbers), ("label", labels)])
}

#[test]
fn unfiltered_and_unsorted_keep_zero_alloc_all_rows_across_operations() {
    let ds = dataset();
    let c0 = ds.column_id("number").unwrap();
    let c1 = ds.column_id("label").unwrap();

    let unfiltered = ds.unfiltered();
    assert!(matches!(unfiltered.rows, RowIds::All(12_000)));
    assert_eq!(unfiltered.row_count(), 12_000);

    let empty_filter = ds.filter(&[]).unwrap();
    assert!(matches!(empty_filter.rows, RowIds::All(12_000)));
    assert!(unfiltered.rows.ptr_eq(&empty_filter.rows));

    let unsorted = unfiltered.unsorted();
    assert!(matches!(unsorted.rows, RowIds::All(12_000)));
    assert_eq!(unsorted.row_count(), 12_000);
    assert_eq!(
        unsorted.display_row_for_source(SourceRow(11999)),
        Some(ViewRow(11999))
    );
    assert_eq!(unsorted.display_row_for_source(SourceRow(12000)), None);

    let empty_sort = unfiltered.sort(&[]).unwrap();
    assert!(matches!(empty_sort.rows, RowIds::All(12_000)));

    // Works across rows, stats, find, and export.
    assert_eq!(
        unsorted
            .source_rows(crate::ViewRow(0), 3)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert_eq!(
        unsorted
            .reader(c0)
            .unwrap()
            .text(crate::ViewRow(0))
            .unwrap(),
        Some("0")
    );
    assert_eq!(
        unsorted
            .reader(c1)
            .unwrap()
            .text(crate::ViewRow(1))
            .unwrap(),
        Some("odd")
    );

    assert_eq!(unfiltered.count_nulls(c0).unwrap(), 0);
    assert_eq!(unfiltered.statistics(c0).unwrap().mean, Some(5999.5));
    assert_eq!(
        unfiltered
            .distribution(c0, 4, AxisScale::Linear)
            .unwrap()
            .counts
            .iter()
            .sum::<u64>(),
        12_000
    );
    assert_eq!(unfiltered.values(c1).unwrap().distinct_count, 2);

    let find = unsorted.find("odd", &[c1]).unwrap();
    let first = find.step(None, 1).unwrap().unwrap().hit;
    assert_eq!(first.display_row.0, 1);
    assert_eq!(first.column, c1);
    let next = find.step(Some(first), 1).unwrap().unwrap();
    assert_eq!(next.hit.display_row.0, 3);
    assert!(!next.wrapped);

    #[cfg(feature = "csv")]
    {
        let dir = tempfile::tempdir().unwrap();
        let export_path = dir.path().join("all.csv");
        let export = unsorted.export(&[c0, c1], crate::FileType::Csv).unwrap();
        assert_eq!(export.progress().total_rows, 12_000);
        export.write(&export_path).unwrap();
        assert_eq!(export.progress().rows_written, 12_000);
    }
}

#[test]
fn repeated_sorts_on_one_filtered_view_are_independent_and_empty_sort_shares_rows() {
    let ds = dataset();
    let c0 = ds.column_id("number").unwrap();
    let c1 = ds.column_id("label").unwrap();

    let filtered = ds
        .filter(&[ColumnFilter {
            column: c0,
            filter: Filter::range(Some("11997".into()), None, false),
        }])
        .unwrap();
    assert_eq!(filtered.row_count(), 3);
    assert!(matches!(filtered.rows, RowIds::Selected(_)));

    let unsort_1 = filtered.unsorted();
    let unsort_2 = filtered.sort(&[]).unwrap();
    assert!(unsort_1.rows.ptr_eq(&filtered.rows));
    assert!(unsort_2.rows.ptr_eq(&filtered.rows));
    assert_eq!(
        unsort_1
            .source_rows(crate::ViewRow(0), 3)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [11997, 11998, 11999]
    );

    let desc = filtered
        .sort(&[ColumnSort {
            column: c0,
            descending: true,
        }])
        .unwrap();
    let by_label_then_num = filtered
        .sort(&[
            ColumnSort {
                column: c1,
                descending: false,
            },
            ColumnSort {
                column: c0,
                descending: true,
            },
        ])
        .unwrap();

    assert_eq!(
        desc.source_rows(crate::ViewRow(0), 3)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [11999, 11998, 11997]
    );
    assert_eq!(
        desc.display_row_for_source(SourceRow(11999)),
        Some(ViewRow(0))
    );
    assert_eq!(
        desc.display_row_for_source(SourceRow(11997)),
        Some(ViewRow(2))
    );
    assert_eq!(desc.display_row_for_source(SourceRow(0)), None);
    assert_eq!(desc.display_row_for_source(SourceRow(u64::MAX)), None);
    assert_eq!(
        by_label_then_num
            .source_rows(crate::ViewRow(0), 3)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [11998, 11999, 11997]
    );
    // Original filtered and unsorted views remain unaffected.
    assert_eq!(
        unsort_1
            .source_rows(crate::ViewRow(0), 3)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [11997, 11998, 11999]
    );
}

#[test]
fn facet_drops_only_its_own_condition_and_matches_refiltering() {
    let ds = dataset();
    let c0 = ds.column_id("number").unwrap();
    let c1 = ds.column_id("label").unwrap();
    let number = ColumnFilter {
        column: c0,
        filter: Filter::range(Some("100".into()), Some("9000".into()), false),
    };
    let label = ColumnFilter {
        column: c1,
        filter: Filter::exact(vec!["odd".into()], false, false),
    };
    let filtered = ds.filter(&[number.clone(), label.clone()]).unwrap();
    assert_eq!(filtered.row_count(), 4_450);

    let source_rows = |view: &FilteredView| view.rows.as_slice().iter_u32().collect::<Vec<_>>();
    let number_facet = filtered.facet(c0).unwrap();
    assert_eq!(
        source_rows(&number_facet),
        source_rows(&ds.filter(std::slice::from_ref(&label)).unwrap())
    );
    let label_facet = filtered.facet(c1).unwrap();
    assert_eq!(
        source_rows(&label_facet),
        source_rows(&ds.filter(std::slice::from_ref(&number)).unwrap())
    );
    let choices = label_facet.filter_choices(c1).unwrap().values.unwrap();
    assert_eq!(choices.iter().map(|c| c.count).collect::<Vec<_>>(), [
        4_451, 4_450
    ]);

    // An unfiltered column keeps the view; the last condition yields all rows.
    let only_number = ds.filter(std::slice::from_ref(&number)).unwrap();
    assert!(Arc::ptr_eq(&only_number.facet(c1).unwrap(), &only_number));
    assert!(matches!(
        only_number.facet(c0).unwrap().rows,
        RowIds::All(12_000)
    ));
    assert!(matches!(
        number_facet.facet(c1).unwrap().rows,
        RowIds::All(12_000)
    ));
    let unfiltered = ds.unfiltered();
    assert!(Arc::ptr_eq(&unfiltered.facet(c0).unwrap(), &unfiltered));
    assert!(unfiltered.facet(ColumnId::new(9)).is_err());
}

#[test]
fn duplicate_columns_in_filter_and_sort_return_specific_operation() {
    let ds = dataset();
    let c0 = ds.column_id("number").unwrap();
    let dup_filter = ds.filter(&[
        ColumnFilter {
            column: c0,
            filter: Filter::range(Some("1".into()), None, false),
        },
        ColumnFilter {
            column: c0,
            filter: Filter::range(None, Some("10".into()), false),
        },
    ]);
    assert!(matches!(
        dup_filter,
        Err(Error::Column(ColumnError::Duplicate {
            operation: ColumnOperation::Filter,
            column,
        })) if column == c0
    ));

    let unfiltered = ds.unfiltered();
    let dup_sort = unfiltered.sort(&[
        ColumnSort {
            column: c0,
            descending: false,
        },
        ColumnSort {
            column: c0,
            descending: true,
        },
    ]);
    assert!(matches!(
        dup_sort,
        Err(Error::Column(ColumnError::Duplicate {
            operation: ColumnOperation::Sort,
            column,
        })) if column == c0
    ));
}

#[test]
fn ordered_view_stays_valid_after_dropping_filtered_view_and_dataset() {
    let ds = dataset();
    let c0 = ds.column_id("number").unwrap();
    let c1 = ds.column_id("label").unwrap();
    let filtered = ds
        .filter(&[ColumnFilter {
            column: c0,
            filter: Filter::range(Some("11998".into()), None, false),
        }])
        .unwrap();
    let ordered = filtered
        .sort(&[ColumnSort {
            column: c0,
            descending: true,
        }])
        .unwrap();
    let find = ordered.find("odd", &[c1]).unwrap();
    drop(filtered);
    drop(ds);
    assert_eq!(ordered.row_count(), 2);
    assert_eq!(
        ordered
            .source_rows(crate::ViewRow(0), 2)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [11999, 11998]
    );
    assert_eq!(find.step(None, 1).unwrap().unwrap().hit.display_row.0, 0);
}

#[test]
fn column_info_carries_accurate_id_and_analysis_capabilities() {
    let ds = dataset();
    let columns = ds.column_infos();
    assert_eq!(columns.len(), 2);
    assert_eq!(columns[0].id, ColumnId::new(0));
    assert_eq!(columns[0].name, "number");
    assert!(columns[0].analysis.statistics);
    assert!(columns[0].analysis.distribution);
    assert!(columns[0].analysis.values);
    assert!(!columns[0].analysis.lengths);
    assert!(!columns[0].analysis.structure);

    assert_eq!(columns[1].id, ColumnId::new(1));
    assert_eq!(columns[1].name, "label");
    assert!(!columns[1].analysis.statistics);
    assert!(!columns[1].analysis.distribution);
    assert!(columns[1].analysis.values);
    assert!(columns[1].analysis.lengths);
    assert!(!columns[1].analysis.structure);
}
