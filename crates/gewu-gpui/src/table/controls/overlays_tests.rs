use gpui_kit::{Modifiers, test::TestWindowExt};

use super::{click, window};

#[test]
fn opening_the_inspector_from_a_filter_keeps_document_shortcuts_available() {
    let mut w = window();
    w.click(w.cell(0, 0), Modifiers::default());
    w.keys("secondary-alt-f");
    w.ui.update(|window, _| assert!(window.find("filter-editor").visible()));
    w.keys("secondary-alt-i");
    w.ui.update(|window, _| assert!(window.try_find("filter-editor").is_none()));
    w.keys("secondary-f");
    assert!(
        w.app
            .read(|cx| w.table.read(cx).find_bar().read(cx).is_open())
    );
}

#[test]
fn removing_the_last_filter_from_the_summary_restores_grid_navigation() {
    let mut w = window();
    w.filter_by_cell(0, 0);
    click(&mut w, "filter-count");
    w.ui.update(|window, _| assert!(window.find("filter-summary").visible()));
    w.keys("secondary-shift-l");
    w.ui.update(|window, _| assert!(window.try_find("filter-summary").is_none()));
    assert_eq!(w.selection(), None);
    w.keys("down");
    assert!(w.selection().is_some());
}

#[test]
fn opening_the_filter_takes_keyboard_input_from_the_grid() {
    let mut w = window();
    w.click(w.cell(0, 0), Modifiers::default());
    let selection = w.selection();
    w.keys("secondary-alt-f");
    w.keys("down");
    assert_eq!(w.selection(), selection);
    w.ui.update(|window, cx| {
        assert!(window.find("filter-editor").visible());
        assert!(
            w.table
                .read(cx)
                .controls
                .active_panel()
                .unwrap()
                .focus
                .contains_focused(window, cx)
        );
    });
    w.keys("escape");
    w.keys("down");
    assert_ne!(w.selection(), selection);
}

#[test]
fn opening_the_filter_takes_keyboard_input_from_find() {
    let mut w = window();
    w.keys("secondary-f");
    w.type_in_find("keep");
    w.keys("secondary-alt-f");
    w.type_in_find("drop");
    w.ui.update(|window, cx| {
        assert!(window.find("filter-editor").visible());
        assert_eq!(
            w.table.read(cx).find_bar().read(cx).text(cx).as_ref(),
            "keep"
        );
    });
}
