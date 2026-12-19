//! Document window fixtures and title-bar interactions.
use std::{fs, path::PathBuf};

use gpui_kit::{
    App, Entity, OperatingSystem, PlatformInfo, PlatformTarget, TestAppContext, VisualTestContext,
    base::Root, point, px, test::TestWindowExt,
};

use super::Document;
use crate::shell::{Documents, install_file_actions};

#[path = "menus_tests.rs"]
mod menus;
#[path = "opening_tests.rs"]
mod opening;
#[path = "worksheets_tests.rs"]
mod worksheets;

fn displayed_rows(doc: &Document, cx: &App) -> u64 {
    doc.table
        .as_ref()
        .unwrap()
        .read(cx)
        .snapshot()
        .applied()
        .view()
        .row_count()
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

struct Session {
    app: TestAppContext,
    finder: async_channel::Sender<Vec<PathBuf>>,
}

impl Session {
    fn new() -> Self {
        Self::with_app(TestAppContext::single())
    }

    fn on(os: OperatingSystem) -> Self {
        let mut app = TestAppContext::single();
        app.set_platform_info(PlatformInfo {
            os,
            target: PlatformTarget::Native,
        });
        Self::with_app(app)
    }

    fn with_app(app: TestAppContext) -> Self {
        let (finder, receive) = async_channel::unbounded();
        app.update(|cx| {
            gpui_kit::init(cx);
            crate::keymap::init(cx);
            install_file_actions(crate::platform::RecentDocuments::session(), receive, cx);
        });
        Self { app, finder }
    }

    fn open(&self, paths: Vec<PathBuf>) {
        self.finder.try_send(paths).unwrap();
        self.app.run_until_parked();
    }

    fn viewer(&self, index: usize) -> (Entity<Document>, VisualTestContext) {
        let handle = self
            .app
            .read(|cx| cx.global::<Documents>().windows[index].window);
        let doc = handle
            .read(&self.app, |root: Entity<Root>, cx| {
                root.read(cx)
                    .view()
                    .clone()
                    .downcast::<Document>()
                    .ok()
                    .unwrap()
            })
            .unwrap();
        (doc, VisualTestContext::from_window(handle, &self.app))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.app.quit();
    }
}

#[test]
fn exporting_to_an_open_path_offers_reload_without_replacing_the_view() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("left.csv");
    let b = dir.path().join("right.csv");
    fs::write(&a, "v\n10\n20\n30\n").unwrap();
    fs::write(&b, "v\n1\n").unwrap();
    let session = Session::new();
    session.open(vec![a]);
    session.open(vec![b.clone()]);
    let (_, mut source) = session.viewer(0);
    let (doc, mut target) = session.viewer(1);
    source.dispatch_action(crate::actions::ExportTable);
    source.run_until_parked();
    session.app.simulate_new_path_selection(|_| Some(b.clone()));
    session.open(vec![b]);
    target.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(displayed_rows(doc.read(cx), cx), 1);
        w.click("reload-file", cx);
    });
    target.run_until_parked();
    session
        .app
        .read(|cx| assert_eq!(displayed_rows(doc.read(cx), cx), 3));
}

#[test]
fn queued_export_commands_share_one_destination_prompt() {
    let session = Session::new();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (_, mut ui) = session.viewer(0);
    ui.update(|w, cx| {
        w.dispatch_action(Box::new(crate::actions::ExportTable), cx);
        w.dispatch_action(Box::new(crate::actions::ExportTable), cx);
    });
    ui.run_until_parked();
    session.app.simulate_new_path_selection(|_| None);
    ui.run_until_parked();
    assert!(!session.app.did_prompt_for_new_path());
}

#[test]
fn export_rejects_missing_or_unknown_extensions_and_allows_retry() {
    let session = Session::new();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (_, mut ui) = session.viewer(0);
    let dir = tempfile::tempdir().unwrap();
    let existing = dir.path().join("report.txt");
    fs::write(&existing, "keep me").unwrap();
    let export = |ui: &mut VisualTestContext, name: &str| {
        ui.dispatch_action(crate::actions::ExportTable);
        ui.run_until_parked();
        session
            .app
            .simulate_new_path_selection(|_| Some(dir.path().join(name)));
        ui.run_until_parked();
    };

    for name in ["report", "report.txt"] {
        export(&mut ui, name);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        assert_eq!(fs::read_to_string(&existing).unwrap(), "keep me");
        ui.update(|w, _| {
            let failure = w.find("export-failure");
            let message = failure.label().unwrap();
            for extension in [".parquet", ".csv", ".tsv", ".xlsx"] {
                assert!(message.contains(extension), "{message}");
            }
        });
    }

    export(&mut ui, "report.CSV");
    assert_eq!(
        fs::read_to_string(dir.path().join("report.CSV")).unwrap(),
        "column_0\r\n0.0\r\n"
    );
}

#[test]
fn document_title_search_and_inspector_share_the_top_row_in_narrow_windows() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a-long-document-name-with-rows.csv");
    fs::write(&path, "name\none\ntwo\n").unwrap();
    let session = Session::new();
    session.open(vec![path]);
    let (doc, mut ui) = session.viewer(0);
    ui.simulate_resize(gpui_kit::size(px(380.), px(300.)));
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("worksheet-options").is_none());
        assert!(w.try_find("header-mode").is_none());
        let title = w
            .find(if cx.platform_info().os == OperatingSystem::Mac {
                "document-title"
            } else {
                "Menu"
            })
            .bounds();
        let field = w.find("table-search").bounds();
        let inspector = w.find("show-inspector").bounds();
        assert!(title.right() <= field.left());
        assert!(field.right() < inspector.left());
        assert!(title.contains(&point(title.center().x, inspector.center().y)));
        assert!(field.contains(&point(field.center().x, inspector.center().y)));
        let expanded = w.find("show-inspector").expanded();
        w.click("show-inspector", cx);
        assert_eq!(w.find("show-inspector").expanded(), expanded.map(|v| !v));
        w.click("table-search", cx);
    });
    ui.run_until_parked();
    ui.update(|w, cx| {
        w.input("two", cx);
    });
    ui.run_until_parked();
    ui.update(|w, cx| {
        w.render_frame(cx);
        let field = w.find("table-search").bounds();
        let table = doc.read(cx).table.as_ref().unwrap().read(cx);
        assert_eq!(table.find_bar().read(cx).text(cx).as_ref(), "two");
        assert!(field.size.width >= px(70.));
        let center = w.find("show-inspector").bounds().center().y;
        for id in ["table-search", "close-find"] {
            assert!(
                (w.find(id).bounds().center().y - center).abs() <= px(1.),
                "{id} should be vertically centered in the title bar"
            );
        }
        assert!(w.find("close-find").bounds().right() < w.find("show-inspector").bounds().left());
        assert!(
            field.contains(&w.find("close-find").bounds().center()),
            "clear button should live inside the search field"
        );
        w.click("close-find", cx);
    });
    ui.run_until_parked();
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("close-find").is_none());
        assert!(
            doc.read(cx)
                .table
                .as_ref()
                .unwrap()
                .read(cx)
                .focus
                .is_focused(w)
        );
        w.click("table-search", cx);
    });
    ui.run_until_parked();
    ui.update(|w, cx| w.input("two", cx));
    ui.run_until_parked();
    ui.update(|w, cx| {
        w.press("escape", cx);
        assert!(
            doc.read(cx)
                .table
                .as_ref()
                .unwrap()
                .read(cx)
                .focus
                .is_focused(w)
        );
    });
}

#[test]
fn windows_activation_refreshes_contrast_without_a_light_dark_transition() {
    use crate::theme::VisualCues;
    let session = Session::on(OperatingSystem::Windows);
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (_, mut ui) = session.viewer(0);
    ui.deactivate_window();
    let expected = ui.update(|w, cx| {
        // Simulate stale styling while away, independent of the host's contrast setting.
        let expected = VisualCues::get(cx);
        cx.set_global(VisualCues::for_enhancement(
            expected == VisualCues::for_enhancement(false),
        ));
        assert_ne!(VisualCues::get(cx), expected);
        w.activate_window();
        expected
    });
    ui.run_until_parked();
    session
        .app
        .read(|cx| assert_eq!(VisualCues::get(cx), expected));
}
