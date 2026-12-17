//! Dispatch through GPUI's real Root and input bindings, including the document's menus.
use std::path::Path;

use gpui_kit::{
    ClipboardItem, Keystroke, TestAppContext, VisualTestContext, base::input, test::TestWindowExt,
};

use crate::{actions::EditSort, platform::RecentDocuments, preferences::Preferences, shell};

fn with_document(json: &str, run: impl FnOnce(&mut VisualTestContext, &TestAppContext)) {
    let app = TestAppContext::single();
    let (handle, _) = crate::ui_fixture::open_window(&app, |cx| {
        gpui_kit::init(cx);
        let problems = super::install(&serde_json::from_str(json).unwrap(), cx);
        assert!(problems.is_empty(), "{problems:?}");
        cx.set_global(Preferences {
            copy_includes_headers: false,
            ..Default::default()
        });
        let (_, events) = async_channel::unbounded();
        shell::install_file_actions(RecentDocuments::session(), events, cx);
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/workflow.csv");
        shell::open_document_with_size(path, None, cx)
    });
    let mut ui = VisualTestContext::from_window(handle, &app);
    ui.run_until_parked();
    ui.update(|w, cx| w.render_frame(cx));
    run(&mut ui, &app);
    app.quit();
}

fn press(ui: &mut VisualTestContext, keys: &str) -> bool {
    let handled = ui.update(|w, cx| {
        w.dispatch_keystroke(
            Keystroke::parse_with_os(keys, cx.platform_info().os).unwrap(),
            cx,
        )
    });
    ui.run_until_parked();
    ui.update(|w, cx| w.render_frame(cx));
    handled
}

#[test]
fn grid_copy_changes_leave_text_editing_and_menu_actions_intact() {
    for (json, remapped) in [
        (r#"{"input::Copy":[]}"#, false),
        (r#"{"input::Copy":["secondary-j"]}"#, true),
    ] {
        with_document(json, |ui, app| {
            press(ui, "secondary-a");
            app.write_to_clipboard(ClipboardItem::new_string("untouched".into()));
            let handled = press(ui, "secondary-c");
            assert_eq!(
                app.read_from_clipboard().unwrap().text().as_deref(),
                Some("untouched")
            );
            if app.read(|cx| cx.platform_info().os == gpui_kit::OperatingSystem::Mac) {
                assert!(handled, "AppKit must not retry Edit > Copy");
            }
            if remapped {
                press(ui, "secondary-j");
                assert!(
                    app.read_from_clipboard()
                        .unwrap()
                        .text()
                        .unwrap()
                        .starts_with("keep\t2\tplain")
                );
            }
            app.write_to_clipboard(ClipboardItem::new_string("untouched".into()));
            ui.update(|w, cx| w.dispatch_action(Box::new(input::Copy), cx));
            ui.run_until_parked();
            assert!(
                app.read_from_clipboard()
                    .unwrap()
                    .text()
                    .unwrap()
                    .starts_with("keep\t2\tplain")
            );
            press(ui, "secondary-f");
            ui.update(|w, cx| w.input("marker", cx));
            for command in ["secondary-c", "secondary-x"] {
                app.write_to_clipboard(ClipboardItem::new_string("untouched".into()));
                press(ui, "secondary-a");
                press(ui, command);
                assert_eq!(
                    app.read_from_clipboard().unwrap().text().as_deref(),
                    Some("marker")
                );
            }
            press(ui, "secondary-v");
            press(ui, "secondary-a");
            app.write_to_clipboard(ClipboardItem::new_string("untouched".into()));
            press(ui, "secondary-c");
            assert_eq!(
                app.read_from_clipboard().unwrap().text().as_deref(),
                Some("marker")
            );
        });
    }
}

#[test]
fn grid_select_all_can_move_to_the_old_copy_key() {
    with_document(
        r#"{"input::SelectAll":["secondary-c"],"input::Copy":["secondary-j"]}"#,
        |ui, app| {
            press(ui, "right");
            let handled = press(ui, "secondary-a");
            if app.read(|cx| cx.platform_info().os == gpui_kit::OperatingSystem::Mac) {
                assert!(handled, "AppKit must not retry Edit > Select All");
            }
            let rows = |ui: &mut VisualTestContext| {
                press(ui, "secondary-j");
                app.read_from_clipboard()
                    .unwrap()
                    .text()
                    .unwrap()
                    .lines()
                    .count()
            };
            assert_eq!(rows(ui), 1);
            press(ui, "secondary-c");
            assert_eq!(rows(ui), 5);
            press(ui, "right");
            assert_eq!(rows(ui), 1);
            ui.update(|w, cx| w.dispatch_action(Box::new(input::SelectAll), cx));
            ui.run_until_parked();
            assert_eq!(rows(ui), 5);

            press(ui, "secondary-f");
            ui.update(|w, cx| w.input("marker", cx));
            press(ui, "secondary-a");
            press(ui, "secondary-c");
            assert_eq!(
                app.read_from_clipboard().unwrap().text().as_deref(),
                Some("marker")
            );
        },
    );
}

#[test]
fn find_and_dismiss_use_document_shortcuts_even_with_the_field_focused() {
    for (dismiss, remapped) in [("[]", false), (r#"["secondary-j"]"#, true)] {
        let json =
            format!(r#"{{"input::Search":["secondary-k secondary-f"],"input::Escape":{dismiss}}}"#);
        with_document(&json, |ui, _| {
            let searching =
                |ui: &mut VisualTestContext| ui.update(|w, _| w.try_find("close-find").is_some());
            press(ui, "secondary-f");
            assert!(!searching(ui));
            press(ui, "secondary-k");
            press(ui, "secondary-f");
            ui.update(|w, cx| w.input("marker", cx));
            ui.run_until_parked();
            assert!(searching(ui));
            press(ui, "escape");
            assert!(searching(ui));
            if remapped {
                press(ui, "secondary-j");
            } else {
                ui.update(|w, cx| w.click("close-find", cx));
                ui.run_until_parked();
            }
            assert!(!searching(ui));
        });
    }
}

#[test]
fn remapped_dismiss_closes_range_settings_without_discarding_the_filter() {
    with_document(r#"{"input::Escape":["secondary-j"]}"#, |ui, app| {
        press(ui, "right");
        press(ui, "secondary-alt-f");
        ui.update(|w, cx| w.click("Range", cx));
        ui.run_until_parked();
        ui.update(|w, cx| w.click(("range-bin", 0usize), cx));
        ui.update(|w, cx| w.click("range-display-options", cx));
        ui.update(|w, cx| w.click("filter-log-counts", cx));
        ui.update(|w, _| assert_eq!(w.find("filter-log-counts").checked(), Some(true)));
        press(ui, "secondary-j");
        ui.update(|w, cx| {
            assert!(w.try_find("filter-log-counts").is_none());
            assert!(w.find("filter-editor").visible());
            w.click("apply-filter", cx);
        });
        ui.run_until_parked();
        press(ui, "secondary-a");
        press(ui, "secondary-c");
        let text = app.read_from_clipboard().unwrap().text().unwrap();
        assert_eq!(text.lines().collect::<Vec<_>>(), ["keep\t2\tplain"]);
    });
}

#[test]
fn remapped_dismiss_closes_the_column_picker_before_the_sort_summary() {
    with_document(r#"{"input::Escape":["secondary-j"]}"#, |ui, _| {
        ui.update(|w, cx| w.dispatch_action(Box::new(EditSort), cx));
        ui.run_until_parked();
        ui.update(|w, cx| w.click("add-sort", cx));
        ui.update(|w, cx| w.input("score", cx));
        ui.run_until_parked();
        ui.update(|w, _| assert_eq!(w.find("add-sort").expanded(), Some(true)));
        press(ui, "secondary-j");
        ui.update(|w, _| {
            assert_eq!(w.find("add-sort").expanded(), Some(false));
            assert!(w.find("sort-summary").visible());
        });
        press(ui, "secondary-j");
        ui.update(|w, _| assert!(w.try_find("sort-summary").is_none()));
    });
}
