use gpui_kit::{
    OperatingSystem, PlatformInfo, PlatformTarget, TestAppContext, VisualTestContext, px,
    test::TestWindowExt,
};

fn open_settings(app: &TestAppContext) -> VisualTestContext {
    app.update(|cx| {
        gpui_kit::init(cx);
        crate::keymap::init(cx);
        super::open(cx);
    });
    app.run_until_parked();
    let handle = app.read(|cx| cx.windows()[0]);
    VisualTestContext::from_window(handle, app)
}

#[test]
fn settings_reuses_a_pending_window_and_reopens_after_close() {
    let app = TestAppContext::single();
    app.update(|cx| {
        gpui_kit::init(cx);
        super::open(cx);
        super::open(cx);
    });
    app.run_until_parked();
    let [handle] = app.windows()[..] else {
        panic!("expected a single settings window")
    };
    let mut settings = VisualTestContext::from_window(handle, &app);
    settings.update(|_, cx| super::open(cx));
    app.run_until_parked();
    assert_eq!(app.windows(), [handle]);
    settings.update(|window, _| window.remove_window());
    app.run_until_parked();
    assert!(app.windows().is_empty());
    app.update(super::open);
    app.run_until_parked();
    assert_eq!(app.windows().len(), 1);
}

#[test]
fn settings_starts_below_the_system_buttons_in_its_own_title_bar_on_macos() {
    let [mac, windows, linux] = [
        OperatingSystem::Mac,
        OperatingSystem::Windows,
        OperatingSystem::Linux,
    ]
    .map(|os| {
        let mut app = TestAppContext::single();
        app.set_platform_info(PlatformInfo {
            os,
            target: PlatformTarget::Native,
        });
        open_settings(&app).update(|w, _| w.find(("minus", 0usize)).bounds().top())
    });
    assert!(mac > windows);
    assert_eq!(windows, linux);
}

#[test]
fn controls_beside_a_label_share_both_edges() {
    let app = TestAppContext::single();
    let mut settings = open_settings(&app);
    settings.update(|w, cx| {
        w.render_frame(cx);
        let stepper = (
            w.find(("minus", 0usize)).bounds().left(),
            w.find(("plus", 0usize)).bounds().right(),
        );
        for (first, last) in [
            (("minus", 1usize), ("plus", 1usize)),
            (("row-height", 24), ("row-height", 32)),
            (("high-contrast", 0), ("high-contrast", 2)),
        ] {
            let left = w.find(first).bounds().left() - stepper.0;
            let right = stepper.1 - w.find(last).bounds().right();
            assert_eq!(left, right, "{first:?}");
            // Segments sit inside their track.
            assert!(left >= px(0.) && left <= px(2.), "{first:?}: {left}");
        }
    });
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
fn tab_moves_after_the_focused_control_becomes_disabled() {
    let app = TestAppContext::single();
    let mut settings = open_settings(&app);
    settings.update(|w, cx| {
        // Statistics precision starts at 5 and stops at 3, which disables its Decrease button.
        for _ in 0..2 {
            w.click(("minus", 1usize), cx);
        }
        assert_eq!(w.find(("minus", 1usize)).disabled(), Some(true));
        w.press("tab", cx);
        assert_eq!(w.find(("plus", 1usize)).focused(), Some(true));
    });
}

#[test]
fn checkbox_applies_the_choice_shown_in_the_window_to_newer_settings() {
    let app = TestAppContext::single();
    let mut settings = open_settings(&app);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    std::fs::write(&path, br#"{"show_row_numbers":false,"font_size":17}"#).unwrap();
    settings.update(|w, cx| {
        cx.set_global(crate::preferences::SettingsPath(path.clone()));
        w.render_frame(cx);
        assert_eq!(w.find(("pref", 0usize)).checked(), Some(true));
        w.click(("pref", 0usize), cx);
        let prefs = super::Preferences::get(cx);
        assert!(!prefs.show_row_numbers);
        assert_eq!(prefs.font_size, 17.);
        assert!(super::file::load_from(&path) == prefs);
    });
}
