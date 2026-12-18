use gpui_kit::{Modifiers, base::actions::Cancel, test::TestWindowExt};

use super::{TableWindow, action, click, window};
use crate::actions::EditSort;

#[test]
fn leaving_the_window_closes_the_sort_picker_without_changing_its_draft() {
    let mut w = window();
    w.ui.update(|window, _| window.activate_window());
    w.settle();
    w.ui.update(|window, _| assert!(window.is_window_active()));
    action(&mut w, EditSort);
    click(&mut w, "add-sort");
    w.ui.update(|window, cx| window.input("score", cx));
    w.settle();
    w.ui.update(|window, _| assert_eq!(window.find("add-sort").expanded(), Some(true)));
    w.ui.deactivate_window();
    w.settle();
    w.ui.update(|window, _| assert!(!window.is_window_active()));
    w.ui.update(|window, _| assert_eq!(window.find("add-sort").expanded(), Some(false)));
    assert!(w.read(|t| t.data.requested_query().sorts().is_empty()));
    w.ui.update(|window, _| window.activate_window());
    w.settle();
    click(&mut w, "add-sort");
    w.ui.update(|window, _| assert!(window.find("group").visible()));
}

#[test]
fn editing_sorts_without_any_shows_a_status_entry_only_while_the_summary_is_open() {
    let mut w = window();
    let grid = w.read(|t| t.focus.clone());
    w.ui.update(|window, _| assert!(window.try_find("sort-count").is_none()));
    action(&mut w, EditSort);
    w.ui.update(|window, cx| {
        let trigger = window.find("sort-count");
        assert_eq!(trigger.label(), Some("Not sorted"));
        assert_eq!(trigger.expanded(), Some(true));
        let summary = window.find("sort-summary").bounds();
        assert!(summary.bottom() <= trigger.bounds().top());
        assert!(summary.right() <= window.viewport_size().width);
        assert!(window.try_find("clear-sorts").is_none());
        let focus = w
            .table
            .read(cx)
            .controls
            .active_panel()
            .unwrap()
            .focus
            .clone();
        assert!(focus.contains_focused(window, cx));
    });
    w.keys("escape");
    w.ui.update(|window, _| {
        assert!(window.try_find("sort-summary").is_none());
        assert!(window.try_find("sort-count").is_none());
        assert!(grid.is_focused(window));
    });

    action(&mut w, EditSort);
    add_sort(&mut w, "score");
    w.ui.update(|window, _| {
        assert_eq!(window.find("sort-count").label(), Some("1 sort"));
        assert!(window.find("sort-summary").visible());
    });
    w.keys("escape");
    w.ui.update(|window, _| assert!(window.find("sort-count").visible()));
    action(&mut w, EditSort);
    click(&mut w, "clear-sorts");
    w.ui.update(|window, _| {
        assert!(window.try_find("sort-summary").is_none());
        assert!(window.try_find("sort-count").is_none());
    });
}

fn add_sort(w: &mut TableWindow, column: &'static str) {
    click(w, "add-sort");
    w.ui.update(|window, cx| window.input(column, cx));
    w.settle();
    w.ui.update(|window, _| assert_eq!(window.find(column).label(), Some(column)));
    w.keys("enter");
}

#[test]
fn dismissing_a_sort_menu_returns_key_input_to_the_summary() {
    let mut w = window();
    action(&mut w, EditSort);
    add_sort(&mut w, "group");
    w.ui.update(|window, cx| window.right_click(("sort-column", 0usize), cx));
    w.settle();
    w.ui.update(|window, _| assert!(window.find("popup-menu").visible()));
    action(&mut w, Cancel);
    w.ui.update(|window, cx| {
        assert!(window.try_find("popup-menu").is_none());
        assert!(window.find("sort-summary").visible());
        let focus = w
            .table
            .read(cx)
            .controls
            .active_panel()
            .unwrap()
            .focus
            .clone();
        assert!(focus.contains_focused(window, cx));
    });
    action(&mut w, Cancel);
    w.ui.update(|window, cx| {
        assert!(window.try_find("sort-summary").is_none());
        assert!(w.table.read(cx).focus.is_focused(window));
    });
}

#[test]
fn replacing_a_sort_after_a_menu_move_preserves_priority_direction_and_focus() {
    let mut w = window();
    let ids = w.read(|t| t.data.columns().ids()[..3].to_vec());
    action(&mut w, EditSort);
    add_sort(&mut w, "group");
    add_sort(&mut w, "score");
    w.ui.update(|window, cx| window.right_click(("sort-column", 1usize), cx));
    w.settle();
    w.ui.update(|window, _| {
        assert_eq!(
            window
                .within("popup-menu")
                .within(0usize)
                .find("menu-content")
                .value(),
            Some("Move Up")
        )
    });
    w.keys("escape");
    let focus = w.read(|table| table.controls.active_panel().unwrap().focus.clone());
    w.ui.update(|window, cx| assert!(focus.contains_focused(window, cx)));
    w.ui.update(|window, cx| window.right_click(("sort-column", 1usize), cx));
    w.settle();
    w.keys("down enter");
    w.ui.update(|window, cx| assert!(focus.contains_focused(window, cx)));
    click(&mut w, ("sort-direction", ids[1].into_raw() as usize));
    click(&mut w, ("sort-column", 0usize));
    click(&mut w, "note");
    w.ui.update(|window, cx| {
        assert!(
            focus.contains_focused(window, cx),
            "sort column replacement lost focus"
        )
    });
    let actual = w.read(|t| {
        t.data
            .applied_query()
            .sorts()
            .iter()
            .map(|s| (s.column, s.descending))
            .collect::<Vec<_>>()
    });
    assert_eq!(actual, [(ids[2], true), (ids[0], false)]);
}

#[test]
fn keyboard_reordering_keeps_focus_until_the_last_sort_is_removed() {
    let mut w = window();
    let ids = w.read(|t| t.data.columns().ids()[..3].to_vec());
    let grid = w.read(|t| t.focus.clone());
    action(&mut w, EditSort);
    add_sort(&mut w, "note");
    add_sort(&mut w, "group");
    click(&mut w, ("sort-direction", ids[2].into_raw() as usize));
    w.keys("escape");
    click(&mut w, "sort-count");
    let focus = w.read(|table| table.controls.active_panel().unwrap().focus.clone());
    w.ui.update(|window, _| {
        assert!(
            window.find("sort-summary").bounds().bottom()
                <= window.find("sort-count").bounds().top()
        );
        assert!(focus.is_focused(window));
        assert_eq!(
            window
                .find(("sort-handle", ids[2].into_raw() as usize))
                .value(),
            Some("1 of 2")
        );
    });
    // The rule keeps keyboard focus as it moves.
    w.keys("tab alt-down");
    let order = |w: &TableWindow| {
        w.read(|t| {
            t.data
                .applied_query()
                .sorts()
                .iter()
                .map(|s| s.column)
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(order(&w), [ids[0], ids[2]]);
    w.keys("alt-up");
    assert_eq!(order(&w), [ids[2], ids[0]]);
    click(&mut w, ("sort-direction", ids[2].into_raw() as usize));
    assert!(!w.read(|t| t.data.applied_query().sorts()[0].descending));
    click(&mut w, ("remove-sort", ids[2].into_raw() as usize));
    w.ui.update(|window, cx| {
        assert!(window.find("sort-summary").visible());
        assert!(focus.contains_focused(window, cx));
    });
    click(&mut w, ("remove-sort", ids[0].into_raw() as usize));
    w.ui.update(|window, _| {
        assert!(window.try_find("sort-summary").is_none());
        assert!(grid.is_focused(window));
    });
    assert_eq!(w.source_rows(), [0, 1, 2, 3, 4]);
}

#[test]
fn sort_editor_identifies_pending_rules_until_the_display_catches_up() {
    let mut w = window();
    w.click(w.header(1), Modifiers::default());
    action(&mut w, EditSort);
    let id = w.read(|t| t.data.columns().ids()[1].into_raw() as usize);
    w.ui.update(|win, cx| {
        assert!(win.try_find("pending-sorts").is_none());
        win.click(("sort-direction", id), cx);
        win.render_frame(cx);
        let t = w.table.read(cx);
        assert!(!t.data.applied_query().sorts()[0].descending);
        assert!(t.data.requested_query().sorts()[0].descending);
        assert_eq!(
            win.find("pending-sorts").label(),
            Some("Sort changes pending")
        );
        win.click(("sort-direction", id), cx);
        win.render_frame(cx);
        assert!(win.try_find("pending-sorts").is_none());
        win.click(("sort-direction", id), cx);
        win.render_frame(cx);
        assert!(win.try_find("pending-sorts").is_some());
    });
    w.settle();
    assert!(w.read(|t| t.data.applied_query().sorts()[0].descending));
    w.ui.update(|win, _| assert!(win.try_find("pending-sorts").is_none()));
}
