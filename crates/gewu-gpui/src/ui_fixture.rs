//! Interaction helpers shared by document and table tests.
use gpui_kit::{
    AnyWindowHandle, App, ElementId, Entity, MouseButton, Render, Task, TestAppContext,
    VisualTestContext,
    test::{TestEventExt, TestWindowExt},
};

/// Drive the foreground queue only after releasing the test app's mutable borrow.
pub(crate) fn open_window<V: Render>(
    app: &TestAppContext,
    open: impl FnOnce(&mut App) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<V>)>>,
) -> (AnyWindowHandle, Entity<V>) {
    let opening = app.update(open);
    app.foreground_executor.block_test(opening).unwrap()
}

pub(crate) fn click_open_item(ui: &mut VisualTestContext, item: &str) {
    ui.update(|w, cx| {
        w.render_frame(cx);
        let target = w
            .within("popup-menu")
            .find_all("menu-content")
            .into_iter()
            .find(|entry| entry.value() == Some(item))
            .unwrap_or_else(|| panic!("missing menu item {item:?}"));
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
