use gpui_kit::{Modifiers, test::TestWindowExt};

use super::window;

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
                .panel_focus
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
