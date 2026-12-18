use gewu_app::{AppliedView, ColumnEdit, SortEdit, TableSession, TableTransition};

use super::*;
use crate::table::{
    cache::DisplayCache,
    columns::fixture::{cell, col},
    ui_fixture::{TableWindow, workflow, workflow_dataset},
};

#[test]
fn complete_reads_follow_the_current_order_even_before_paint() {
    let mut session = TableSession::new(AppliedView::new(Arc::new(workflow_dataset())));
    let ids = session.snapshot().columns().ids();
    let cache = DisplayCache::default();
    let read = |s: &TableSession, row| {
        cache.complete(
            s.snapshot().applied().view(),
            ids[0],
            gewu_core::ViewRow(row),
        )
    };
    assert_eq!(read(&session, 1).unwrap(), CellValue::Text("drop".into()));
    assert!(read(&session, 200).is_err());
    let sort = gewu_core::ColumnSort {
        column: ids[1],
        descending: true,
    };
    let TableTransition::Start(job) = session.edit_sort(SortEdit::SetDirection(sort)) else {
        panic!()
    };
    assert!(matches!(
        session.finish(job.run()),
        TableTransition::Publish(_)
    ));
    assert_eq!(session.snapshot().applied().query().sorts(), [sort]);
    assert_eq!(read(&session, 0).unwrap(), CellValue::Text("drop".into()));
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
