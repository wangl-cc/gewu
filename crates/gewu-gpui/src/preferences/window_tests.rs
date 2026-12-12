use gpui_kit::{TestAppContext, VisualTestContext, test::TestWindowExt};

fn open_settings(app: &TestAppContext) -> VisualTestContext {
    app.update(|cx| {
        gpui_kit::init(cx);
        crate::actions::init(cx);
        super::open(cx);
    });
    app.run_until_parked();
    let handle = app.read(|cx| cx.windows()[0]);
    VisualTestContext::from_window(handle, app)
}

#[test]
fn tab_reaches_the_first_control_as_soon_as_settings_opens() {
    let app = TestAppContext::single();
    let mut settings = open_settings(&app);
    settings.update(|w, cx| {
        w.press("tab", cx);
        assert_eq!(w.find(("minus", 0usize)).focused(), Some(true));
    });
}

#[test]
fn tab_still_moves_after_the_focused_control_goes_away() {
    let app = TestAppContext::single();
    let mut settings = open_settings(&app);
    settings.update(|w, cx| {
        // Statistics precision starts at 5 and stops at 3, which disables its Decrease button.
        for _ in 0..2 {
            w.click(("minus", 1usize), cx);
        }
        eprintln!(
            "minus1 focused={:?} disabled={:?}",
            w.find(("minus", 1usize)).focused(),
            w.find(("minus", 1usize)).disabled()
        );
        w.press("tab", cx);
        eprintln!("plus1 focused={:?}", w.find(("plus", 1usize)).focused());
        assert_eq!(w.find(("plus", 1usize)).focused(), Some(true));
    });
}
