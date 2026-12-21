use std::sync::Arc;

use gewu_app::ColumnEdit;
use gpui_kit::{ElementId, Modifiers, base::actions::Cancel, test::TestWindowExt};

use super::{TableWindow, action, click, move_column, window};
use crate::{
    actions::{EditFilter, ManageColumns},
    table::columns::fixture::col,
    ui_fixture::tab_to,
};

#[test]
fn columns_backdrop_blocks_scrolling_the_grid() {
    use gpui_kit::{ScrollDelta, ScrollEvent, TouchPhase, point, px, size};

    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), format!("id\n{}", "1\n".repeat(150))).unwrap();
    let mut w = TableWindow::open(file.path());
    w.ui.simulate_resize(size(px(1000.), px(760.)));
    w.settle();
    let first_row = |w: &TableWindow| w.read(|t| t.layouts.drawn().vertical.visible_rows().start);
    let scroll = |w: &mut TableWindow| {
        w.ui.simulate_event(ScrollEvent {
            position: point(px(90.), px(385.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-250.))),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        w.settle();
    };
    action(&mut w, ManageColumns);
    scroll(&mut w);
    assert_eq!(first_row(&w), 0);
    w.keys("escape");
    scroll(&mut w);
    assert!(first_row(&w) > 0);
}

#[test]
fn a_backdrop_press_dismisses_one_dialog_without_opening_find_underneath() {
    let mut w = window();
    w.filter_by_cell(0, 0);
    let group = w.read(|t| t.columns()[col(0)].id.into_raw() as usize);
    action(&mut w, ManageColumns);
    click(&mut w, ("toggle-column", group));
    let at = w.ui.update(|window, _| {
        assert!(window.find("confirm-hide").visible());
        window.find("table-search").bounds().center()
    });
    for columns_open in [true, false] {
        w.click(at, Modifiers::default());
        w.ui.update(|window, cx| {
            assert_eq!(window.try_find("close-dialog").is_some(), columns_open);
            assert!(!w.table.read(cx).find_bar().read(cx).is_open());
        });
    }
    w.click(at, Modifiers::default());
    assert!(
        w.app
            .read(|cx| w.table.read(cx).find_bar().read(cx).is_open())
    );
}

#[test]
fn columns_dialog_suspends_document_commands_until_dismissed() {
    let mut w = window();
    action(&mut w, ManageColumns);
    w.keys("secondary-f");
    w.ui.update(|window, cx| window.input("marker", cx));
    w.settle();
    w.ui.update(|window, cx| {
        assert!(window.try_find("close-find").is_none());
        assert_eq!(window.find("dialog-title").label(), Some("Visible columns"));
        assert!(!window.is_action_available(&EditFilter, cx));
    });
    action(&mut w, EditFilter);
    w.ui.update(|window, _| assert!(window.try_find("filter-editor").is_none()));
    w.keys("escape");
    w.keys("secondary-f");
    w.type_in_find("marker");
    w.ui.update(|window, cx| {
        assert!(window.find("close-find").visible());
        assert!(window.is_action_available(&EditFilter, cx));
    });
}

#[test]
fn a_failed_pending_filter_keeps_its_conditioned_column_visible() {
    use gpui_kit::{px, size};

    let mut w = window();
    w.ui.simulate_resize(size(px(960.), px(840.)));
    w.settle();
    let group = w.read(|t| t.columns()[col(0)].id);
    w.filter_by_cell(0, 0);
    assert_eq!(w.source_rows(), [0, 2, 4]);
    w.click(w.cell(0, 1), Modifiers::default());
    w.keys("secondary-alt-f");
    click(&mut w, "Range");
    w.ui.update(|window, cx| {
        window.click("Minimum", cx);
        window.input("not-a-number", cx);
        window.click("apply-filter", cx);
    });
    // Confirm before the in-flight query has returned its error.
    w.ui.update(|window, cx| window.dispatch_action(Box::new(ManageColumns), cx));
    w.ui.update(|window, cx| window.click(("toggle-column", group.into_raw() as usize), cx));
    w.ui.update(|window, cx| window.click("confirm-hide", cx));
    assert!(w.read(|t| t.session.is_running() && t.columns().position(group).is_some()));
    w.settle();
    assert!(w.read(|t| t.session.error().is_some()));
    assert!(w.read(|t| t.columns().position(group).is_some()));
    assert_eq!(w.source_rows(), [0, 2, 4]);
    click(&mut w, "close-dialog");
    click(&mut w, "filter-count");
    w.ui.update(|window, _| {
        assert!(
            window
                .find(("edit-filter", group.into_raw() as usize))
                .visible()
        );
    });
}

#[test]
fn a_deferred_hide_uses_the_selection_and_widths_at_completion() {
    use crate::table::{
        columns::{ColumnWidth, fixture::cell},
        selection::Selection,
    };
    let mut w = window();
    w.click_header_before_settling(0, 1);
    w.app.update(|cx| {
        w.table.update(cx, |t, cx| {
            let group = t.columns()[col(0)].id;
            t.edit_columns(ColumnEdit::Hide([group].into()), cx);
            assert!(t.session.is_running());
            t.edit_columns(ColumnEdit::Move { from: 2, to: 1 }, cx);
            t.set_width(col(2), ColumnWidth::Manual(197.));
            t.grid
                .select(Some(Selection::single(cell(0, 1)).extended(cell(2, 2))));
        })
    });
    w.settle();
    assert_eq!(
        w.selection(),
        Some(Selection::single(cell(0, 0)).extended(cell(2, 1)))
    );
    w.read(|t| {
        assert_eq!(t.columns()[col(1)].name, "score");
        assert_eq!(t.columns().width(col(1)), 197.);
    });
}

#[test]
fn installing_rows_and_hides_together_clears_the_selection() {
    let mut w = window();
    w.click_header_before_settling(0, 1);
    w.settle();
    w.click(w.cell(0, 2), Modifiers::default());
    w.app.update(|cx| {
        w.table.update(cx, |t, cx| {
            let group = t.columns()[col(0)].id;
            t.edit_columns(ColumnEdit::Hide([group].into()), cx);
            assert!(t.grid.selection().is_some());
        })
    });
    w.settle();
    assert!(w.selection().is_none());
    assert_eq!(w.source_rows(), [0, 1, 2, 3, 4]);
    assert_eq!(w.read(|t| t.columns().len()), 2);
}

#[test]
fn finishing_a_hide_closes_the_filter_editor_anchored_to_that_column() {
    for sort_already_displayed in [false, true] {
        let mut w = window();
        let group = w.read(|t| t.columns()[col(0)].id);
        w.click_header_before_settling(0, 1);
        if sort_already_displayed {
            w.settle();
        }
        assert_eq!(
            w.read(|t| !t.applied_query().sorts().is_empty()),
            sort_already_displayed
        );
        w.ui.update(|window, cx| window.dispatch_action(Box::new(ManageColumns), cx));
        w.ui.update(|window, cx| window.click(("toggle-column", group.into_raw() as usize), cx));
        w.ui.update(|window, cx| window.click("confirm-hide", cx));
        w.ui.update(|window, cx| window.click("close-dialog", cx));
        w.ui.update(|window, cx| window.dispatch_action(Box::new(EditFilter), cx));
        assert!(w.read(|t| t.session.is_running() && t.filter_panel_column() == Some(group)));
        w.settle();
        assert!(w.read(|t| t.columns().position(group).is_none()));
        assert_eq!(w.read(|t| t.filter_panel_column()), None);
        w.keys("down");
        assert!(w.selection().is_some());
    }
}

#[test]
fn confirmed_hide_clears_conditions_and_reorders_without_replacing_rows() {
    let mut w = window();
    let ids = w.read(|t| t.snapshot().columns().ids()[..3].to_vec());
    let group = ids[0].into_raw() as usize;
    w.filter_by_cell(0, 0);
    assert_eq!(w.source_rows(), [0, 2, 4]);
    action(&mut w, ManageColumns);
    click(&mut w, ("toggle-column", group));
    w.ui.update(|window, _| {
        assert_eq!(window.find("dialog-title").label(), Some("Hide “group”?"));
        assert_eq!(
            window.find("hide-explanation").label(),
            Some("This removes filtering on this column.")
        )
    });
    w.keys("escape");
    assert_eq!(w.source_rows(), [0, 2, 4]);
    click(&mut w, ("toggle-column", group));
    w.keys("enter");
    assert_eq!(w.source_rows(), [0, 1, 2, 3, 4]);
    let view = w.read(|t| t.view().clone());
    move_column(&mut w, ids[1], "Move Down");
    w.ui.update(|window, _| {
        assert_eq!(window.find("all-columns").indeterminate(), Some(true));
    });
    click(&mut w, "all-columns");
    assert!(w.read(|t| Arc::ptr_eq(&view, t.view())));
    assert_eq!(w.read(|t| t.snapshot().columns().ids()[..3].to_vec()), [
        ids[2], ids[1], ids[0]
    ]);
    click(&mut w, "close-dialog");
    w.click(w.cell(0, 0), Modifiers::default());
    w.keys("secondary-c");
    assert_eq!(
        w.clipboard().unwrap().lines().next().unwrap(),
        "plain\t2\tkeep"
    );
}

#[test]
fn dismissing_a_hide_confirmation_keeps_the_columns_dialog() {
    let mut w = window();
    w.filter_by_cell(0, 0);
    action(&mut w, ManageColumns);
    click(&mut w, "all-columns");
    w.ui.update(|window, cx| {
        assert!(window.find("confirm-hide").visible());
        assert!(!window.is_action_available(&EditFilter, cx));
    });
    action(&mut w, Cancel);
    w.ui.update(|window, _| {
        assert_eq!(window.find("dialog-title").label(), Some("Visible columns"));
        assert_eq!(window.find("all-columns").checked(), Some(true));
    });
    assert_eq!(w.source_rows(), [0, 2, 4]);
}

#[test]
fn batch_hide_counts_all_columns_but_names_only_those_losing_conditions() {
    let mut w = window();
    w.filter_by_cell(0, 0);
    w.click(w.header(1), Modifiers::default());
    action(&mut w, ManageColumns);
    click(&mut w, "all-columns");
    w.ui.update(|window, _| {
        assert_eq!(window.find("dialog-title").label(), Some("Hide 3 columns?"));
        assert_eq!(
            window.find("hide-explanation").label(),
            Some("This removes filtering on “group” and sorting on “score”.")
        );
    });
    click(&mut w, "confirm-hide");
    w.ui.update(|window, _| {
        assert_eq!(window.find("dialog-title").label(), Some("Visible columns"));
        assert_eq!(window.find("all-columns").checked(), Some(false));
    });
}

#[test]
fn column_checkboxes_align_and_only_visible_columns_have_grips() {
    use gpui_kit::{Role, test::TestQueryExt};
    let mut w = window();
    let ids = w.read(|t| t.snapshot().columns().ids()[..3].to_vec());
    let group = ids[0].into_raw() as usize;
    let score = ids[1].into_raw() as usize;
    let note = ids[2].into_raw() as usize;
    action(&mut w, ManageColumns);
    w.ui.update(|window, _| {
        assert_eq!(
            window.find_by_label("Find column").role(),
            Some(Role::SearchInput)
        );
        let all = window.find("all-columns");
        assert_eq!(all.label(), Some("All Columns"));
        assert_eq!(all.checked(), Some(true));
        let bounds = window.find(("toggle-column", score)).bounds();
        for id in [
            "all-columns".into(),
            ElementId::from(("toggle-column", group)),
        ] {
            let other = window.find(id).bounds();
            assert_eq!(
                (other.left(), other.right()),
                (bounds.left(), bounds.right())
            );
        }
        assert_eq!(window.find(("column-grip", group)).value(), Some("1 of 3"));
        assert_eq!(window.find(("column-grip", note)).value(), Some("3 of 3"));
    });
    click(&mut w, ("toggle-column", note));
    w.ui.update(|window, _| {
        assert_eq!(
            window.find(("toggle-column", note)).bounds().left(),
            window.find(("toggle-column", score)).bounds().left(),
        );
        assert!(window.try_find(("column-grip", note)).is_none());
        assert_eq!(window.find("all-columns").indeterminate(), Some(true));
    });
}

#[test]
fn restoring_column_order_preserves_the_query_selection_widths_and_visibility() {
    use gpui_kit::{point, px};

    let mut w = window();
    let ids = w.read(|t| t.snapshot().columns().ids()[..3].to_vec());
    let note = ids[2].into_raw() as usize;
    w.filter_by_cell(0, 0);
    w.click(w.header(1), Modifiers::default());
    let score_divider = w.divider(1);
    w.ui.update(|window, cx| {
        window.drag(score_divider, score_divider + point(px(80.), px(0.)), cx)
    });
    w.settle();
    w.click(w.cell(0, 1), Modifiers::default());
    let view = w.read(|t| t.view().clone());
    let width = w.read(|t| t.columns().width(col(1)));
    assert!(w.read(|t| {
        matches!(
            t.columns().entry(col(1)).width,
            crate::table::columns::ColumnWidth::Manual(_)
        )
    }));

    action(&mut w, ManageColumns);
    click(&mut w, ("toggle-column", note));
    move_column(&mut w, ids[1], "Move Up");
    assert_eq!(w.read(|t| t.snapshot().columns().ids()[..2].to_vec()), [
        ids[1], ids[0]
    ]);
    click(&mut w, "restore-column-order");
    assert_eq!(
        w.read(|t| t.snapshot().columns().ids()[..2].to_vec()),
        ids[..2]
    );
    w.ui.update(|window, _| {
        assert_eq!(window.find("restore-column-order").disabled(), Some(true));
    });
    assert!(w.read(|t| {
        Arc::ptr_eq(&view, t.view())
            && t.columns().len() == 2
            && t.columns().width(col(1)) == width
            && t.grid
                .selection()
                .is_some_and(|s| s.head.column == col(1) && s.head.row.0 == 0)
    }));
}

#[test]
fn dragging_the_last_of_28_columns_to_the_top_scrolls_and_reorders_it() {
    use gpui_kit::{
        MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollDelta, point, px, size,
    };

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wide.csv");
    let names = (0..28)
        .map(|i| format!("measurement_column_{i:02}"))
        .collect::<Vec<_>>();
    std::fs::write(
        &path,
        format!("{}\n{}\n", names.join(","), vec!["12"; 28].join(",")),
    )
    .unwrap();
    let mut w = TableWindow::open(&path);
    w.ui.simulate_resize(size(px(320.), px(300.)));
    action(&mut w, ManageColumns);
    let ids = w.read(|table| table.snapshot().columns().ids()[..28].to_vec());
    w.ui.update(|window, cx| {
        window.scroll(
            "column-list",
            ScrollDelta::Pixels(point(px(0.), px(-1000.))),
            cx,
        )
    });
    w.settle();
    let (from, to) = w.ui.update(|window, _| {
        let list = window.find("column-list").bounds();
        let panel = window.find("table-dialog").bounds();
        assert!(panel.left() >= px(0.) && panel.right() <= window.viewport_size().width);
        assert!(panel.top() >= px(0.) && panel.bottom() <= window.viewport_size().height);
        let from = window
            .find(("column-grip", ids[27].into_raw() as usize))
            .bounds()
            .center();
        assert!(list.contains(&from), "grip {from:?} outside {list:?}");
        (from, point(from.x, list.top() + px(3.)))
    });
    let modifiers = Modifiers::default();
    w.ui.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: from,
        modifiers,
        click_count: 1,
        first_mouse: false,
    });
    for at in [point(from.x, from.y - px(8.)), to] {
        w.ui.simulate_event(MouseMoveEvent {
            position: at,
            pressed_button: Some(MouseButton::Left),
            modifiers,
        });
        w.settle();
    }
    for _ in 0..60 {
        w.app
            .executor()
            .advance_clock(std::time::Duration::from_millis(16));
        w.settle();
    }
    w.ui.update(|window, _| {
        assert!(
            window
                .find(("column-grip", ids[0].into_raw() as usize))
                .visible()
        )
    });
    w.ui.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: to,
        modifiers,
        click_count: 1,
    });
    w.settle();
    assert_eq!(
        w.read(|table| table.snapshot().columns().ids()[..2].to_vec()),
        [ids[27], ids[0]]
    );
}

#[test]
fn keyboard_reordering_keeps_the_focused_column_visible_among_search_matches() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wide.csv");
    let names = (0..12)
        .map(|i| format!("other_{i}"))
        .chain((0..24).map(|i| format!("metric_ς_{i}")))
        .collect::<Vec<_>>();
    std::fs::write(
        &path,
        format!(
            "{}\n{}\n",
            names.join(","),
            vec!["12"; names.len()].join(",")
        ),
    )
    .unwrap();
    let mut w = TableWindow::open(&path);
    let id = w.read(|t| t.snapshot().columns().ids()[12]);
    let checkbox = ("toggle-column", id.into_raw() as usize);
    action(&mut w, ManageColumns);
    click(&mut w, "find-column");
    w.ui.update(|window, cx| window.input("METRIC_Σ", cx));
    w.settle();
    tab_to(&mut w.ui, checkbox);
    for (key, position) in [("alt-down", 24), ("alt-up", 12)] {
        for _ in 0..12 {
            w.keys(key);
        }
        assert_eq!(w.read(|t| t.snapshot().columns().ids()[position]), id);
        w.ui.update(|window, _| {
            let list = window.find("column-list").bounds();
            let row = window.find(checkbox);
            assert_eq!(row.focused(), Some(true));
            assert!(
                list.contains(&row.bounds().center()),
                "{:?} outside {list:?}",
                row.bounds()
            );
        });
    }
}

#[test]
fn column_rows_reorder_from_the_keyboard_and_their_menu() {
    let mut w = window();
    let ids = w.read(|t| t.snapshot().columns().ids()[..3].to_vec());
    let order = |w: &TableWindow| w.read(|t| t.snapshot().columns().ids()[..3].to_vec());
    let group = ("toggle-column", ids[0].into_raw() as usize);
    action(&mut w, ManageColumns);
    tab_to(&mut w.ui, group);
    // The row keeps keyboard focus as it moves.
    w.keys("alt-down alt-down");
    assert_eq!(order(&w), [ids[1], ids[2], ids[0]]);
    w.keys("alt-up");
    assert_eq!(order(&w), [ids[1], ids[0], ids[2]]);
    w.ui.update(|window, _| assert_eq!(window.find(group).focused(), Some(true)));
    move_column(&mut w, ids[2], "Move to Top");
    assert_eq!(order(&w), [ids[2], ids[1], ids[0]]);
    // Moving the first row up is unavailable.
    move_column(&mut w, ids[2], "Move Up");
    assert_eq!(order(&w), [ids[2], ids[1], ids[0]]);
    move_column(&mut w, ids[2], "Move to Bottom");
    assert_eq!(order(&w), [ids[1], ids[0], ids[2]]);
}

#[test]
fn all_matching_columns_toggles_only_the_search_results() {
    let mut w = window();
    let ids = w.read(|t| t.snapshot().columns().ids()[..3].to_vec());
    action(&mut w, ManageColumns);
    click(&mut w, "find-column");
    w.ui.update(|window, cx| window.input("sc", cx));
    w.settle();
    w.ui.update(|window, _| {
        let all = window.find("all-columns");
        assert_eq!(all.label(), Some("All Matching"));
        assert_eq!(all.checked(), Some(true));
    });
    click(&mut w, "all-columns");
    assert_eq!(w.read(|t| t.snapshot().columns().ids().to_vec()), [
        ids[0], ids[2]
    ]);
    w.ui.update(|window, _| assert_eq!(window.find("all-columns").checked(), Some(false)));
}
