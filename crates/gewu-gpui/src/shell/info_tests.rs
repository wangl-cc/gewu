use gewu_core::Dataset;
use gpui_kit::{TestAppContext, VisualTestContext, px, test::TestWindowExt};

use super::{format_file_size, open};

#[test]
fn metadata_sizes_keep_exact_bytes_and_use_decimal_units() {
    assert_eq!(format_file_size(0), "0 bytes");
    assert_eq!(format_file_size(1), "1 byte");
    assert_eq!(format_file_size(999), "999 bytes");
    assert_eq!(format_file_size(6_186), "6.2 KB (6,186 bytes)");
    assert_eq!(format_file_size(24_000_321), "24.0 MB (24,000,321 bytes)");
}

#[test]
fn copy_path_uses_the_complete_location_in_a_compact_info_window() {
    let mut app = TestAppContext::single();
    app.set_platform_info(gpui_kit::PlatformInfo {
        os: gpui_kit::OperatingSystem::Windows,
        target: gpui_kit::PlatformTarget::Native,
    });
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("long-directory/".repeat(12));
    std::fs::create_dir_all(&nested).unwrap();
    let path = nested.join("report.csv");
    std::fs::write(&path, "value\n1\n").unwrap();
    let data = Dataset::open(&path).unwrap();
    let path = dunce::canonicalize(path).unwrap().display().to_string();
    app.update(|cx| {
        gpui_kit::init(cx);
        open(&data, cx);
    });
    app.run_until_parked();
    let window = app.windows()[0];
    let mut ui = VisualTestContext::from_window(window, &app);
    ui.run_until_parked();
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("info-location").label(), Some(path.as_str()));
        assert_eq!(w.find("reveal-file").label(), Some("Show in File Manager"));
        let reveal = w.find("reveal-file").bounds();
        assert!(reveal.size.width < w.viewport_size().width / 2.);
        assert!(reveal.bottom() <= w.viewport_size().height);
        assert!(w.viewport_size().height - reveal.bottom() < px(60.));
        w.click("copy-path", cx);
    });
    assert_eq!(
        app.read_from_clipboard().unwrap().text().as_deref(),
        Some(path.as_str())
    );
    app.quit();
}
