//! Interaction helpers shared by document and table tests.
use gpui_kit::{
    ElementId, MouseButton, VisualTestContext,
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

/// Follow the real tab order, bounding the search so a focus trap fails the test.
pub(crate) fn tab_to(ui: &mut VisualTestContext, id: impl Into<ElementId>) {
    const MAX_TABS: usize = 40;
    let id = id.into();
    for pressed in 0..=MAX_TABS {
        let reached = ui.update(|w, cx| {
            w.render_frame(cx);
            w.find(id.clone()).focused() == Some(true)
        });
        if reached {
            return;
        }
        assert!(
            pressed < MAX_TABS,
            "Tab never reached {id:?} after {pressed} presses"
        );
        ui.update(|w, cx| w.press("tab", cx));
        ui.run_until_parked();
    }
}
