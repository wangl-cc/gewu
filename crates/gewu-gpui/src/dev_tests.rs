use gpui_kit::{Bounds, Point, TestAppContext, VisualTestContext, px, size};

use super::DocumentSession;

#[test]
fn reopening_a_benchmark_document_uses_its_existing_window() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("sample.csv");
    std::fs::write(&path, "name\none\n").unwrap();
    let app = TestAppContext::single();
    let size = size(px(960.), px(600.));
    let (handle, _) = crate::ui_fixture::open_window(&app, |cx| {
        let bounds = Bounds::new(Point::default(), size);
        DocumentSession::open_hosted(path.clone(), Some(bounds), cx, |document, _, _| {
            document.document
        })
    });
    app.run_until_parked();
    let mut ui = VisualTestContext::from_window(handle, &app);
    assert_eq!(ui.window_title().as_deref(), Some("sample.csv"));
    ui.update(|window, _| assert_eq!(window.viewport_size(), size));
    app.update(|cx| crate::shell::open_paths(vec![path], cx));
    app.run_until_parked();
    assert_eq!(app.windows(), [handle]);
    app.quit();
}
