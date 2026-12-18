use gewu_app::ColumnEdit;

use super::*;
use crate::table::{
    cache::DisplayCache,
    columns::fixture::{cell, col},
    ui_fixture::{TableWindow, workflow, workflow_dataset},
};

#[test]
fn complete_reads_follow_the_current_order_even_before_paint() {
    let data = Arc::new(workflow_dataset());
    let rows = data.unfiltered();
    let group = data.column_id("group").unwrap();
    let cache = DisplayCache::default();
    let read = |view: &OrderedView, row| cache.complete(view, group, gewu_core::ViewRow(row));
    let original = rows.unsorted();
    assert_eq!(read(&original, 1).unwrap(), CellValue::Text("drop".into()));
    assert!(read(&original, 200).is_err());
    let sorted = rows
        .sort(&[gewu_core::ColumnSort {
            column: data.column_id("score").unwrap(),
            descending: true,
        }])
        .unwrap();
    assert_eq!(read(&sorted, 0).unwrap(), CellValue::Text("drop".into()));
}

#[test]
fn hidden_and_reordered_columns_keep_their_identity_and_manual_width() {
    let w = workflow();
    w.app.update(|cx| {
        w.table.update(cx, |table, cx| {
            let first = table.columns()[col(0)].id;
            let second = table.columns()[col(1)].id;
            table.set_width(col(0), ColumnWidth::Manual(179.));
            table.set_width(col(1), ColumnWidth::Measured(84.));
            assert!(table.edit_columns(ColumnEdit::Move { from: 0, to: 1 }, cx));
            let row = gewu_core::ViewRow(0);
            assert_eq!(table.display_cell(row, first).unwrap().column, col(1));
            assert!(
                table
                    .display_cell(gewu_core::ViewRow(u64::MAX), first)
                    .is_none()
            );
            assert!(table.edit_columns(ColumnEdit::Hide([first, second].into()), cx));
            assert!(table.display_cell(row, first).is_none());
            table.presentation.invalidate_measurements();
            assert!(table.edit_columns(ColumnEdit::Show([first, second].into()), cx));
            let manual = table.columns().position(first).unwrap();
            let automatic = table.columns().position(second).unwrap();
            assert_eq!(table.columns().width(manual), 179.);
            assert!(matches!(
                table.columns().entry(automatic).width,
                ColumnWidth::Unmeasured
            ));
        })
    });
}

#[test]
fn null_is_distinct_from_unavailable_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing.csv");
    std::fs::write(&path, "name,score\nfirst,\nsecond,5\n").unwrap();
    let w = TableWindow::open(&path);
    w.read(|table| {
        assert_eq!(table.cell(cell(0, 1)).unwrap(), CellValue::Null);
        assert!(table.cell(cell(2, 1)).is_err());
    });
}
