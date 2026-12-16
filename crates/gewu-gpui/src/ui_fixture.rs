//! Interaction helpers shared by document and table tests.
use gpui_kit::{
    MouseButton, VisualTestContext,
    test::{TestEventExt, TestWindowExt},
};

pub(crate) fn click_open_item(ui: &mut VisualTestContext, item: &str) {
    ui.update(|w, cx| {
        w.render_frame(cx);
        // Desktop actions expose a label. Custom table rows expose their caption as a value.
        let menu = w.within("popup-menu");
        let target = menu.try_find_by_label(item).unwrap_or_else(|| {
            menu.find_all("menu-content")
                .into_iter()
                .find(|entry| entry.value() == Some(item))
                .unwrap_or_else(|| panic!("missing menu item {item:?}"))
        });
        assert!(target.visible(), "menu item {item:?} is not visible");
        let pos = target.bounds().center();
        w.pointer_move(pos, None, cx);
        w.pointer_down(pos, MouseButton::Left, cx);
        w.pointer_up(pos, MouseButton::Left, cx);
    });
    ui.run_until_parked();
}
