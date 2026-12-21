use std::fs;

use gewu_app::ColumnEdit;
use gpui_kit::{Modifiers, px, test::TestWindowExt};

use crate::table::{
    columns::fixture::{cell, col},
    selection::Selection,
    ui_fixture::{TableWindow, highlights, workflow},
};

#[test]
fn clear_search_targets_find_even_with_a_filter_popover_open() {
    for key in ["space", "enter"] {
        let mut w = workflow();
        w.click(w.cell(0, 0), Modifiers::default());
        w.keys("secondary-f");
        w.type_in_find("a");
        w.keys("secondary-alt-f");
        crate::ui_fixture::tab_to(&mut w.ui, "close-find");
        w.ui.update(|window, cx| {
            assert!(window.find("filter-editor").visible());
            window.press(key, cx);
        });
        w.settle();
        w.ui.update(|window, cx| {
            let table = w.table.read(cx);
            let find = table.find_bar().read(cx);
            assert!(find.text(cx).is_empty());
            assert!(!find.is_open());
            assert!(window.try_find("filter-editor").is_none());
            assert!(table.focus.is_focused(window));
        });
    }
}

#[test]
fn find_loads_new_viewport_blocks_without_rescheduling_within_a_block() {
    use std::{cell::Cell as Counter, rc::Rc};

    use crate::table::layout::FindViewportChanged;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("matches.csv");
    fs::write(
        &path,
        format!(
            "label,hidden\n{}",
            "needle,\"prefix\nneedle\"\n".repeat(160)
        ),
    )
    .unwrap();
    let mut w = TableWindow::open(&path);
    w.keys("secondary-f");
    w.type_in_find("needle");
    // A match beyond the first line requires the completed background scan.
    let assert_hidden_hits = |frame: &crate::table::Frame| {
        assert!(!frame.rows.is_empty());
        for cell in &frame.columns[1].cells {
            assert_eq!(highlights(frame, cell), ["…"]);
        }
    };
    assert_hidden_hits(&w.frame());
    let changes = Rc::new(Counter::new(0));
    let _subscription = w.app.update(|cx| {
        let changes = Rc::clone(&changes);
        cx.subscribe(&w.table, move |_, _: &FindViewportChanged, _| {
            changes.set(changes.get() + 1)
        })
    });
    for (row, expected_changes) in [(1, 0), (128, 1), (130, 1)] {
        w.ui.update(|window, cx| {
            w.table.update(cx, |t, cx| {
                t.scroll_to_row(row);
                let geometry = t.prepare_grid_layout(t.layouts.drawn().bounds, window, cx);
                let frame = t.build_frame(geometry.layout, cx);
                assert!(
                    frame.columns[0].cells.iter().all(|c| !c.spans.is_empty()),
                    "visible text hits should be painted on the first frame at row {row}"
                );
                if row == 128 {
                    assert!(frame.columns[1].cells.iter().all(|c| c.spans.is_empty()));
                }
                cx.notify();
            })
        });
        w.settle();
        assert_eq!(changes.get(), expected_changes);
        assert_hidden_hits(&w.frame());
    }
}

#[test]
fn reversing_a_pending_sort_restores_find_on_the_original_view() {
    let mut w = workflow();
    w.keys("secondary-f");
    w.type_in_find("marker");
    w.keys("secondary-g");
    w.click(w.cell(0, 1), Modifiers::default());
    let original = w.read(|t| t.view().clone());
    w.click_header_before_settling(1, 3);
    w.settle();
    assert!(w.read(|t| std::sync::Arc::ptr_eq(&original, t.view())));
    assert_eq!(w.selection().unwrap().head, cell(0, 1));
    w.keys("secondary-g");
    assert_eq!(w.selection().unwrap().head, cell(4, 2));
}

#[test]
fn find_resumes_in_the_latest_column_order_after_a_pending_hide() {
    use std::{cell::Cell, rc::Rc};

    use crate::table::TableEvent;

    for fail in [false, true] {
        let mut w = workflow();
        w.click_header_before_settling(0, 1);
        w.settle();
        w.keys("secondary-f");
        w.type_in_find("marker");
        let find = w.read(|t| t.find_bar().clone());
        let starts = w.app.read(|cx| find.read(cx).navigation_starts);
        let changes = Rc::new(Cell::new(0));
        let _events = w.app.update(|cx| {
            let changes = changes.clone();
            cx.subscribe(&w.table, move |_, event: &TableEvent, _| {
                if matches!(event, TableEvent::ContextChanged) {
                    changes.set(changes.get() + 1);
                }
            })
        });
        w.app.update(|cx| {
            w.table.update(cx, |t, cx| {
                let ids = t.snapshot().columns().ids();
                let (group, score) = (ids[0], ids[1]);
                t.edit_columns(ColumnEdit::Hide([group].into()), cx);
                t.edit_columns(ColumnEdit::Move { from: 2, to: 0 }, cx);
                if fail {
                    let bad = gewu_core::Filter::range(Some("invalid".into()), None, false);
                    t.set_filter(score, Some(bad), cx);
                }
                assert_eq!(find.read(cx).navigation_starts, starts);
                assert!(!t.can_step_find(cx));
            });
        });
        assert_eq!(changes.get(), 1);
        w.settle();
        assert_eq!(changes.get(), if fail { 1 } else { 2 });
        assert_eq!(
            w.app.read(|cx| find.read(cx).navigation_starts),
            starts + usize::from(!fail)
        );
        let frame = w.frame();
        assert_eq!(frame.header.len(), if fail { 3 } else { 2 });
        assert_eq!(frame.header[0].name.as_ref(), "note");
        let first = &frame.columns[0].cells[if fail { 0 } else { 1 }];
        assert!(first.current_match);
        assert_eq!(highlights(&frame, first), ["marker"]);
        w.ui.update(|window, cx| {
            assert!(find.read(cx).message(cx).ends_with("· note"));
            assert_eq!(window.find("find-count").label(), Some("Match 1 of 3"));
        });
        w.keys("secondary-g");
        assert_eq!(
            w.selection().unwrap().head,
            cell(if fail { 3 } else { 2 }, 0)
        );
    }
}

#[test]
fn find_marks_the_preview_ellipsis_for_hits_after_a_newline_or_the_byte_limit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hidden.csv");
    let long = "α".repeat(crate::table::cache::GRID_PREVIEW_BYTES);
    std::fs::write(
        &path,
        format!("note\n{long}needle\n\"prefix\nneedle\"\nplain\n"),
    )
    .unwrap();
    let mut w = TableWindow::open(&path);
    w.keys("secondary-f");
    w.type_in_find("needle");
    let frame = w.frame();
    let cells = &frame.columns[0].cells;
    assert_eq!(cells.len(), 3);
    for cell in &cells[..2] {
        assert_eq!(highlights(&frame, cell), ["…"]);
    }
    assert!(cells[0].current_match);
    assert!(!cells[1].current_match);
    assert!(cells[2].spans.is_empty());
}

#[test]
fn selecting_during_find_keeps_the_chosen_row_for_copy() {
    let mut w = workflow();
    w.keys("secondary-f");
    w.ui.update(|window, cx| window.input("marker", cx));
    w.ui.run_until_parked();
    w.click(w.cell(0, 1), Modifiers::default());
    w.app.executor().advance_clock(super::TYPING_DELAY);
    w.settle();
    assert!(w.frame().current_match.is_some());
    w.keys("secondary-c");
    assert_eq!(w.clipboard().unwrap(), "keep\t2\tplain\r\n");
}

#[test]
fn find_outline_tracks_the_current_result_independently_of_the_grid_selection() {
    let mut w = workflow();
    w.keys("secondary-f");
    w.type_in_find("marker");
    let initial = w.frame();
    assert_eq!(initial.text_matches.len(), 3);
    let first = initial.current_match.unwrap();
    assert_eq!(initial.head, Some(first));

    w.click(w.cell(0, 0), Modifiers::default());
    let after_click = w.frame();
    assert_eq!(after_click.current_match, Some(first));
    assert_ne!(after_click.head, after_click.current_match);
    assert_eq!(after_click.text_matches, initial.text_matches);

    w.keys("secondary-g");
    let next = w.frame();
    let second_y = initial.columns[2].cells[2].y;
    assert_eq!(next.current_match.unwrap().origin.y, px(second_y));
    assert_eq!(next.head, next.current_match);
    w.keys("escape");
    let closed = w.frame();
    assert!(closed.current_match.is_none());
    assert!(closed.text_matches.is_empty());
}

#[test]
fn typing_replaces_a_pending_search_and_reordering_keeps_the_current_match() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("matches.csv");
    std::fs::write(
        &path,
        "a,b,note\n1,x,plain\n2,x,marker\n3,marker,marker marker\n",
    )
    .unwrap();
    let mut w = TableWindow::open(&path);
    w.keys("secondary-f");
    w.ui.update(|window, cx| window.input("mar", cx));
    w.ui.run_until_parked();
    assert_eq!(w.selection(), None);
    w.type_in_find("ker");
    assert_eq!(w.selection().unwrap().head.row.0, 1);
    w.keys("secondary-g secondary-g");
    assert_eq!(w.selection().unwrap().head.row.0, 2);
    w.ui.update(|window, _| assert_eq!(window.find("find-count").label(), Some("Match 3 of 3")));
    let note = w.read(|t| t.columns()[col(2)].id.index());
    w.ui.update(|window, cx| window.dispatch_action(Box::new(crate::actions::ManageColumns), cx));
    w.settle();
    w.ui.update(|window, cx| window.right_click(("column-rule", note), cx));
    w.settle();
    crate::ui_fixture::click_open_item(&mut w.ui, "Move Up");
    w.settle();
    let head = w.selection().unwrap().head;
    assert_eq!((head.row.0, head.column.index()), (2, 1));
    w.ui.update(|window, _| assert_eq!(window.find("find-count").label(), Some("Match 2 of 3")));
    w.ui.update(|window, cx| window.click("close-dialog", cx));
    w.keys("secondary-g");
    let head = w.selection().unwrap().head;
    assert_eq!((head.row.0, head.column.index()), (2, 2));
}

#[test]
fn hiding_columns_rebuilds_live_find_and_zero_columns_have_no_selection() {
    let mut w = workflow();
    w.keys("secondary-f");
    w.type_in_find("marker");
    let group = w.read(|t| t.columns()[col(0)].id.index());
    w.ui.update(|window, cx| window.dispatch_action(Box::new(crate::actions::ManageColumns), cx));
    w.settle();
    w.ui.update(|window, cx| window.click(("toggle-column", group), cx));
    w.settle();
    let frame = w.frame();
    assert_eq!(frame.header[1].name.as_ref(), "note");
    let first = &frame.columns[1].cells[1];
    assert!(first.current_match);
    assert_eq!(highlights(&frame, first), ["marker"]);
    // The first press shows the hidden column, as for any mixed selection; the second hides all.
    for _ in 0..2 {
        w.ui.update(|window, cx| window.click("all-columns", cx));
        w.settle();
    }
    assert_eq!(w.read(|t| t.columns().len()), 0);
    assert_eq!(w.selection(), None);
    w.ui.update(|window, cx| window.click("close-dialog", cx));
    w.keys("escape secondary-a down secondary-c");
    assert_eq!(w.selection(), None);
}

#[test]
fn find_reveals_the_entire_column_after_measuring_its_neighbors() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("wide.csv");
    let headers = (0..30).map(|i| format!("col{i}")).collect::<Vec<_>>();
    let mut values = vec!["W".repeat(80); headers.len()];
    values[29].push_str("needle");
    std::fs::write(
        &file,
        format!("{}\n{}\n", headers.join(","), values.join(",")),
    )
    .unwrap();

    let mut w = TableWindow::open(&file);
    w.keys("secondary-f");
    w.type_in_find("needle");
    assert_eq!(w.selection(), Some(Selection::single(cell(0, 29))));
    w.read(|t| {
        let layout = t.layouts.drawn();
        let column = layout
            .laid(col(29))
            .expect("the matching column must be painted");
        assert!(column.x >= layout.gutter);
        assert!(column.right() <= layout.body_right());
    });
}

#[test]
fn find_marks_only_the_visible_part_of_a_match_across_the_cached_prefix() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("crossing.csv");
    let prefix = "x".repeat(crate::table::cache::GRID_PREVIEW_BYTES - 3);
    std::fs::write(
        &path,
        format!(
            "note
{prefix}neeDLE
plain
"
        ),
    )
    .unwrap();
    let mut w = TableWindow::open(&path);
    w.keys("secondary-f");
    w.type_in_find("needle");
    let frame = w.frame();
    assert_eq!(highlights(&frame, &frame.columns[0].cells[0]), ["nee"]);
}

#[test]
fn typed_find_marks_the_formatted_value_even_when_its_spelling_differs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("typed.csv");
    std::fs::write(
        &path,
        "amount
1.5
2.5
",
    )
    .unwrap();
    let mut w = TableWindow::open(&path);
    w.keys("secondary-f");
    w.type_in_find("1.50");
    let frame = w.frame();
    assert_eq!(highlights(&frame, &frame.columns[0].cells[0]), ["1.5"]);
}
