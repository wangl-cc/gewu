use gpui_kit::{Modifiers, test::TestWindowExt};

use super::copy_tsv;
use crate::table::{
    TableView,
    ui_fixture::{workflow, workflow_dataset},
};

#[test]
fn copy_uses_core_tsv_export() {
    let session =
        gewu_app::TableSession::new(gewu_app::AppliedView::new(workflow_dataset().into()));
    let data = session.snapshot();
    let text = copy_tsv(
        &Default::default(),
        data.applied().view(),
        std::slice::from_ref(&(1..3)),
        &data.columns().ids()[..2],
        true,
    )
    .unwrap();
    assert_eq!(text.lines().collect::<Vec<_>>(), [
        "group\tscore",
        "drop\t99",
        "keep\t5"
    ]);
}

#[test]
fn a_copy_failure_survives_query_changes_and_clears_after_a_successful_copy() {
    let mut w = workflow();
    w.app.update(|cx| {
        w.table.update(cx, |table, cx| {
            let limit = gewu_core::ExportError::SizeLimit { limit: 1 << 20 };
            table.copy_finished(Some(super::CopyFailure::Encode(limit.into())), cx);
        })
    });
    w.click(w.header(1), Modifiers::default());
    assert_eq!(w.source_rows(), [0, 2, 4, 3, 1]);
    assert!(w.ui.update(|window, _| window.try_find("operation-notice").is_some()));
    w.click(w.cell(0, 0), Modifiers::default());
    w.keys("secondary-c");
    assert!(w.clipboard().is_some());
    assert!(w.ui.update(|window, _| window.try_find("operation-notice").is_none()));
}

#[test]
fn copy_captures_the_displayed_rows_and_columns_during_a_query() {
    let mut w = workflow();
    w.click(w.cell(1, 0), Modifiers::default());
    w.ui.update(|window, cx| {
        w.table.update(cx, |t, cx| {
            t.cycle_sort(crate::table::columns::fixture::col(1), false, cx);
            assert!(t.session.is_running());
            assert!(t.export_source().is_none());
            t.copy(window, cx);
            assert!(t.edit_columns(gewu_app::ColumnEdit::Move { from: 2, to: 0 }, cx));
        });
    });
    w.settle();
    assert_eq!(w.source_rows(), [0, 2, 4, 3, 1]);
    assert!(w.selection().is_none());
    assert_eq!(
        w.clipboard().as_deref(),
        Some("drop\t99\tmarker-hidden\r\n")
    );
}

#[test]
fn copy_honors_the_header_preference() {
    let mut w = workflow();
    w.app.update(|cx| {
        crate::preferences::Preferences::update(cx, |p| p.copy_includes_headers = true)
    });
    w.click(w.cell(1, 1), Modifiers::default());
    w.keys("secondary-c");
    assert_eq!(
        w.clipboard().as_deref(),
        Some("group\tscore\tnote\r\ndrop\t99\tmarker-hidden\r\n")
    );
}

#[test]
fn copying_a_cell_supersedes_an_unfinished_row_copy() {
    let mut w = workflow();
    w.click(w.cell(1, 2), Modifiers::default());
    w.ui.update(|window, cx| {
        window.press("secondary-c", cx);
        w.table.update(cx, |t, cx| {
            assert!(t.copy_task.is_some());
            let cell = t.grid.selection().unwrap().head;
            let text = t.cell(cell).unwrap().into_text().unwrap();
            t.copy_cell_text(text.to_string(), cx);
        });
    });
    w.settle();
    assert_eq!(w.clipboard().as_deref(), Some("marker-hidden"));
}

#[test]
fn copy_and_cut_in_the_find_field_supersede_pending_row_copies() {
    let mut w = workflow();
    w.click(w.cell(1, 2), Modifiers::default());
    w.keys("secondary-f");
    w.type_in_find("marker");
    // A real copy can leave the clipboard contents unchanged. A platform
    // without a native change counter must still give it priority.
    for (command, previous) in [
        ("secondary-c", "previous"),
        ("secondary-c", "marker"),
        ("secondary-x", "marker"),
    ] {
        w.keys("secondary-a");
        w.ui.update(|window, cx| {
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(previous.into()));
            w.table.update(cx, |table, cx| table.copy(window, cx));
            window.press(command, cx);
            assert_eq!(
                cx.read_from_clipboard().unwrap().text().as_deref(),
                Some("marker")
            );
        });
        w.settle();
        assert_eq!(w.clipboard().as_deref(), Some("marker"));
    }
    // Cut left no text selected. Neither command should cancel the row copy.
    w.ui.update(|window, cx| {
        w.table.update(cx, |table, cx| table.copy(window, cx));
        window.press("secondary-c", cx);
        window.press("secondary-x", cx);
    });
    w.settle();
    assert_eq!(
        w.clipboard().as_deref(),
        Some("drop\t99\tmarker-hidden\r\n")
    );
}

#[test]
fn the_newest_copy_wins_across_document_windows() {
    use gpui_kit::AppContext;

    let mut w = workflow();
    w.click(w.cell(1, 2), Modifiers::default());
    let (_, other) = crate::ui_fixture::open_window(&w.app, |cx| {
        let data = workflow_dataset();
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| TableView::new(data, window, cx))
        })
    });
    w.ui.update(|window, cx| {
        window.press("secondary-c", cx);
        assert!(w.table.read(cx).copy_task.is_some());
        other.update(cx, |t, cx| {
            t.copy_cell_text("newer cell".to_string(), cx);
        });
    });
    w.settle();
    assert_eq!(w.clipboard().as_deref(), Some("newer cell"));
    w.keys("secondary-c");
    assert_eq!(
        w.clipboard().as_deref(),
        Some("drop\t99\tmarker-hidden\r\n")
    );
}
