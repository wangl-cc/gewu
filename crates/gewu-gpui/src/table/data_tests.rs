use gewu_app::SortEdit;

use super::*;
use crate::table::{
    columns::fixture::{cell, col},
    ui_fixture::workflow_data as sample,
};

#[test]
fn cached_blocks_are_replaced_with_the_sorted_view() {
    let mut data = sample();
    data.prefetch([col(0)], 0..3);
    assert_eq!(data.cell(cell(1, 0)), Some(CellValue::Text("drop".into())));
    assert!(data.cell(cell(200, 0)).is_none());
    assert_eq!(
        data.cell_preview(cell(1, 0)),
        Some(CellValue::Text("drop".into()))
    );
    data.prefetch([col(0)], 1..2);
    let sort = gewu_core::ColumnSort {
        column: data.columns[col(1)].id,
        descending: true,
    };
    let job = data
        .edit_query(|q| q.edit_sort(SortEdit::SetDirection(sort)))
        .unwrap();

    assert!(matches!(
        data.finish_query(job.run(), None),
        TableUpdate::Rows(None)
    ));
    assert_eq!(data.applied_query().sorts(), [sort]);
    assert!(data.cell(cell(1, 0)).is_none());
    data.prefetch([col(0)], 1..2);
    assert_eq!(data.cell(cell(0, 0)), Some(CellValue::Text("drop".into())));
}

#[test]
fn hidden_and_reordered_columns_keep_their_identity_and_manual_width() {
    use crate::table::columns::{ColumnEdit, ColumnWidth};

    let mut table = sample();
    let first = table.columns[col(0)].id;
    let second = table.columns[col(1)].id;
    table.columns.set_width(col(0), ColumnWidth::Manual(179.));
    table.columns.set_width(col(1), ColumnWidth::Measured(84.));
    assert!(
        table
            .columns
            .edit(
                ColumnEdit::Move {
                    from: col(0),
                    to: col(1)
                },
                None
            )
            .is_some()
    );
    let row = gewu_core::ViewRow(0);
    assert_eq!(table.display_cell(row, first).unwrap().column, col(1));
    assert!(
        table
            .display_cell(gewu_core::ViewRow(u64::MAX), first)
            .is_none()
    );
    assert!(
        table
            .columns
            .edit(ColumnEdit::Hide([first, second].into()), None)
            .is_some()
    );
    assert!(table.display_cell(row, first).is_none());
    table.columns.invalidate_measurements();
    assert!(
        table
            .columns
            .edit(ColumnEdit::Show([first, second].into()), None)
            .is_some()
    );
    let manual = table.columns.position(first).unwrap();
    let automatic = table.columns.position(second).unwrap();
    assert_eq!(table.columns.width(manual), 179.);
    assert!(matches!(
        table.columns.entry(automatic).width,
        ColumnWidth::Unmeasured
    ));
}

#[test]
fn a_reverted_query_still_hides_the_column_and_remaps_both_selection_endpoints() {
    let mut data = sample();
    let first = data.columns[col(0)].id;
    let sort = gewu_core::ColumnSort {
        column: first,
        descending: false,
    };
    let job = data
        .edit_query(|q| q.edit_sort(SortEdit::SetDirection(sort)))
        .unwrap();
    let selection = Selection::single(cell(0, 1)).extended(cell(2, 2));
    assert!(matches!(
        data.edit_columns(ColumnEdit::Hide([first].into()), Some(&selection)),
        ColumnOutcome::Waiting(None)
    ));
    assert!(data.columns.position(first).is_some());
    let TableUpdate::Columns(update) = data.finish_query(job.run(), Some(&selection)) else {
        panic!()
    };
    assert_eq!(data.columns.position(first), None);
    assert_eq!(
        update.selection,
        Some(Selection::single(cell(0, 0)).extended(cell(2, 1)))
    );
}

#[test]
fn a_superseded_query_leaves_the_hide_for_the_next_result() {
    let mut data = sample();
    let ids = data.columns.ids();
    let sort = |column| gewu_core::ColumnSort {
        column,
        descending: false,
    };
    let completed = data
        .edit_query(|q| {
            q.edit_sort(SortEdit::SetDirection(sort(ids[0])));
            q.edit_sort(SortEdit::SetDirection(sort(ids[1])));
        })
        .unwrap()
        .run();
    assert!(matches!(
        data.edit_columns(ColumnEdit::Hide([ids[0]].into()), None),
        ColumnOutcome::Waiting(None)
    ));

    let TableUpdate::Run(next) = data.finish_query(completed, None) else {
        panic!("the remaining sort should run before any column disappears");
    };
    assert_eq!(data.columns.ids(), ids);
    assert!(data.applied_query().sorts().is_empty());
    assert_eq!(data.requested_query().sorts(), [sort(ids[1])]);

    assert!(matches!(
        data.finish_query(next.run(), None),
        TableUpdate::Rows(Some(_))
    ));
    assert_eq!(data.columns.ids(), ids[1..]);
    assert_eq!(data.applied_query().sorts(), [sort(ids[1])]);
}

#[test]
fn a_later_show_or_restored_sort_withdraws_only_its_own_pending_hide() {
    let mut data = sample();
    let ids = data.columns.ids();
    let sort = gewu_core::ColumnSort {
        column: ids[0],
        descending: false,
    };
    let job = data
        .edit_query(|q| q.edit_sort(SortEdit::SetDirection(sort)))
        .unwrap();
    assert!(matches!(
        data.edit_columns(ColumnEdit::Hide(ids.iter().copied().collect()), None),
        ColumnOutcome::Waiting(None)
    ));
    // Explicitly showing an already visible column cancels its pending hide.
    assert!(matches!(
        data.edit_columns(ColumnEdit::Show([ids[1]].into()), None),
        ColumnOutcome::Unchanged
    ));
    assert!(
        data.edit_query(|q| q.edit_sort(SortEdit::SetDirection(sort)))
            .is_none()
    );
    let TableUpdate::Rows(Some(update)) =
        data.finish_query(job.run(), Some(&Selection::single(cell(0, 2))))
    else {
        panic!()
    };
    assert_eq!(update.selection, None);
    assert_eq!(data.columns.ids(), ids[..2]);
}

#[test]
fn cached_null_is_distinct_from_unavailable_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing.csv");
    std::fs::write(&path, "name,score\nfirst,\nsecond,5\n").unwrap();
    let mut data = TableData::from_dataset(Arc::new(Dataset::open(path).unwrap()));
    let missing = cell(0, 1);
    assert_eq!(data.cell_preview(missing), None);
    data.prefetch([col(1)], 0..2);
    assert_eq!(data.cell_preview(missing), Some(CellValue::Null));
    assert_eq!(data.cell(missing), Some(CellValue::Null));
    assert_eq!(data.cached_cell_text(missing), None);
    assert_eq!(data.cell(cell(2, 1)), None);
}
