use std::path::PathBuf;

use gpui_kit::{Action, App, OwnedMenuItem, VisualTestContext, px, test::TestWindowExt};

use super::{Session, displayed_rows, fixture};
use crate::{
    preferences::Preferences,
    shell::{ClearRecent, Documents, GetInfo, ImportOptions},
    ui_fixture::{click_open_item, menu_hints, tab_to},
};

fn menu_item(cx: &App, menu: &str, title: &str) -> (Box<dyn Action>, bool) {
    let menu = cx
        .get_menus()
        .unwrap()
        .into_iter()
        .find(|m| m.name == menu)
        .unwrap();
    menu.items
        .into_iter()
        .find_map(|item| match item {
            OwnedMenuItem::Action {
                name,
                action,
                checked,
                ..
            } if name == title => Some((action, checked)),
            _ => None,
        })
        .unwrap()
}

#[test]
fn document_menu_reads_file_info_and_changes_import_options() {
    let session = Session::new();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (doc, mut ui) = session.viewer(0);
    ui.dispatch_action(GetInfo);
    session.app.run_until_parked();
    session.app.read(|cx| {
        assert_eq!(cx.windows().len(), 2);
        assert_eq!(cx.global::<Documents>().windows.len(), 1);
    });
    ui.dispatch_action(ImportOptions);
    session.app.run_until_parked();
    session.app.simulate_prompt_answer("Read as Data");
    session.app.run_until_parked();
    doc.read_with(&session.app, |doc, _| {
        assert!(!doc.import.displayed().unwrap().has_header)
    });
    ui.dispatch_action(ClearRecent);
    session.app.run_until_parked();
    session
        .app
        .read(|cx| assert!(cx.global::<Documents>().recent.paths().is_empty()));
}

#[test]
fn view_menu_and_shortcuts_change_the_inspector_and_row_numbers() {
    let session = Session::new();
    session.open(vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/workflow.csv"),
    ]);
    let (_, mut ui) = session.viewer(0);
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (_, mut other) = session.viewer(1);
    other.dispatch_action(crate::actions::ShowInspector);
    other.run_until_parked();
    ui.update(|w, cx| {
        assert!(!Preferences::get(cx).show_inspector);
        w.render_frame(cx);
        let (chart, _) = menu_item(cx, "View", "Show Chart Inspector");
        w.dispatch_action(chart, cx);
    });
    ui.run_until_parked();
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("Chart").selected(), Some(true));
        w.press("home", cx);
        w.press("right", cx);
        w.render_frame(cx);
        w.press("secondary-alt-i", cx);
    });
    ui.run_until_parked();
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("Column").selected(), Some(true));
        assert_eq!(w.find("Inspect column").value(), Some("score"));
        assert!(!Preferences::get(cx).show_inspector);
        assert!(menu_item(cx, "View", "Show Row Numbers").1);
        w.press("secondary-alt-r", cx);
    });
    ui.run_until_parked();
    ui.update(|_, cx| {
        assert!(!menu_item(cx, "View", "Show Row Numbers").1);
    });
}

#[test]
fn filter_menu_applies_the_selected_value_then_restores_all_rows() {
    let session = Session::new();
    session.open(vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/workflow.csv"),
    ]);
    let (doc, mut ui) = session.viewer(0);
    ui.update(|w, cx| {
        w.render_frame(cx);
        w.press("home", cx);
        w.press("right", cx);
        w.render_frame(cx);
        w.press("secondary-alt-f", cx);
    });
    ui.run_until_parked();
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.find("apply-filter").visible());
        w.press("escape", cx);
        w.render_frame(cx);
        w.press("left", cx);
        w.render_frame(cx);
        let (filter, _) = menu_item(cx, "Filter", "Filter by Selected Value");
        w.dispatch_action(filter, cx);
    });
    ui.run_until_parked();
    assert_eq!(doc.read_with(&session.app, displayed_rows), 3);
    ui.update(|w, cx| {
        w.render_frame(cx);
        let (clear, _) = menu_item(cx, "Filter", "Clear All Filters");
        w.dispatch_action(clear, cx);
    });
    ui.run_until_parked();
    assert_eq!(doc.read_with(&session.app, displayed_rows), 5);
}

#[test]
fn settings_menu_updates_the_open_documents_display_preferences() {
    use crate::preferences::Preferences;
    let session = Session::new();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (_, mut document) = session.viewer(0);
    document.dispatch_action(crate::shell::Preferences);
    session.app.run_until_parked();
    let (handle, before) = session.app.read(|cx| {
        let viewer = cx.global::<Documents>().windows[0].window;
        let handle = cx.windows().into_iter().find(|w| *w != viewer).unwrap();
        (handle, Preferences::get(cx))
    });
    let mut settings = VisualTestContext::from_window(handle, &session.app);
    settings.update(|w, cx| {
        w.render_frame(cx);
        let bottom = w.find(("pref", 4usize)).bounds().bottom();
        assert!(bottom <= w.viewport_size().height);
        assert!(w.viewport_size().height - bottom < px(60.));
        assert_eq!(
            w.find(("minus", 0usize)).bounds().left(),
            w.find(("minus", 1usize)).bounds().left()
        );
        assert!(
            w.find(("pref", 1usize)).bounds().left() > w.find(("pref", 0usize)).bounds().left()
        );
        assert_ne!(w.find(("pref", 1usize)).disabled(), Some(true));
        w.click(("row-height", 32usize), cx);
        w.click(("pref", 0usize), cx);
    });
    session.app.run_until_parked();
    settings.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find(("pref", 1usize)).disabled(), Some(true));
    });
    session.app.read(|cx| {
        let after = Preferences::get(cx);
        assert_eq!(after.row_height, 32.);
        assert_ne!(after.show_row_numbers, before.show_row_numbers);
    });
}

#[test]
fn desktop_menu_opens_the_sort_editor_and_collapses_in_narrow_windows() {
    use gpui_kit::{OperatingSystem, size};
    for os in [OperatingSystem::Windows, OperatingSystem::Linux] {
        let session = Session::on(os);
        session.open(vec![fixture("multi-sheet.xlsx")]);
        let (_, mut ui) = session.viewer(0);
        ui.simulate_resize(size(px(1024.), px(640.)));
        ui.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("document-title").is_none());
            assert!(w.find("desktop-menu").visible());
            assert!(!cx.get_menus().unwrap().iter().any(|m| m.name == "Gewu"));
            w.click("View", cx);
        });
        ui.run_until_parked();
        ui.update(|w, cx| {
            w.render_frame(cx);
            let mut menu = w.within("popup-menu");
            assert_eq!(
                menu.find(0usize).bounds().size.height,
                crate::theme::metrics::MENU_ROW_HEIGHT
            );
            assert_eq!(
                menu.within(0usize).find("menu-content").value(),
                Some("Columns…")
            );
            w.press("down", cx);
            w.press("down", cx);
            w.press("enter", cx);
        });
        ui.run_until_parked();
        ui.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.find("add-sort").visible());
            w.press("escape", cx);
        });
        ui.simulate_resize(size(px(380.), px(300.)));
        ui.update(|w, cx| {
            w.render_frame(cx);
            let button = w.find("Menu").bounds();
            assert!(button.right() <= w.find("table-search").bounds().left());
            w.click("Menu", cx);
        });
        ui.run_until_parked();
        ui.update(|w, cx| {
            w.render_frame(cx);
            w.press("down", cx);
            w.press("right", cx);
            w.press("enter", cx);
        });
        ui.run_until_parked();
        assert!(session.app.did_prompt_for_paths(), "{os:?}");
    }
}

#[test]
fn desktop_menu_commands_show_their_shortcut_once() {
    use gpui_kit::{Keystroke, OperatingSystem, component::kbd::Kbd};
    for os in [OperatingSystem::Windows, OperatingSystem::Linux] {
        let session = Session::on(os);
        session.open(vec![fixture("multi-sheet.xlsx")]);
        let (_, mut ui) = session.viewer(0);
        ui.update(|w, cx| {
            w.render_frame(cx);
            w.click("File", cx);
        });
        ui.run_until_parked();
        ui.update(|w, cx| {
            w.render_frame(cx);
            for (command, keys) in [("Open…", "ctrl-o"), ("Export…", "ctrl-shift-e")] {
                let keys = Kbd::format(&Keystroke::parse_with_os(keys, os).unwrap());
                assert_eq!(menu_hints(w, command), [keys], "{os:?} {command}");
            }
        });
    }
}

fn click_menu_item(ui: &mut VisualTestContext, title: &'static str, item: &str) {
    ui.update(|w, cx| {
        w.render_frame(cx);
        w.click(title, cx);
    });
    ui.run_until_parked();
    click_open_item(ui, item);
}

#[test]
fn desktop_menu_mouse_dismissal_does_not_retarget_keyboard_copy() {
    use gpui_kit::OperatingSystem;

    for os in [OperatingSystem::Windows, OperatingSystem::Linux] {
        let session = Session::on(os);
        session.open(vec![fixture("multi-sheet.xlsx")]);
        let (_, mut ui) = session.viewer(0);
        ui.update(|w, cx| {
            w.render_frame(cx);
            w.click("table-search", cx);
            w.input("two", cx);
        });
        ui.run_until_parked();
        for open in [true, false] {
            ui.update(|w, cx| {
                w.render_frame(cx);
                w.click("Edit", cx);
            });
            ui.run_until_parked();
            ui.update(|w, cx| {
                w.render_frame(cx);
                assert_eq!(w.try_find("popup-menu").is_some(), open);
            });
        }
        // Return to the table, select its rows, then open Edit via the tab order.
        for key in ["escape", "ctrl-a"] {
            ui.update(|w, cx| w.press(key, cx));
            ui.run_until_parked();
        }
        tab_to(&mut ui, "Edit");
        ui.update(|w, cx| w.press("enter", cx));
        ui.run_until_parked();
        click_open_item(&mut ui, "Copy");
        assert_eq!(
            session
                .app
                .read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some("column_0\r\n0.0\r\n"),
            "{os:?}"
        );
    }
}

#[test]
fn desktop_menu_targets_the_focused_field_and_offers_import_options() {
    use gpui_kit::OperatingSystem;
    let session = Session::on(OperatingSystem::Windows);
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (doc, mut ui) = session.viewer(0);
    ui.update(|w, cx| {
        w.render_frame(cx);
        w.click("table-search", cx);
        w.input("selected text", cx);
    });
    ui.run_until_parked();
    click_menu_item(&mut ui, "Edit", "Select All");
    click_menu_item(&mut ui, "Edit", "Copy");
    assert_eq!(
        session.app.read_from_clipboard().unwrap().text().as_deref(),
        Some("selected text")
    );
    click_menu_item(&mut ui, "File", "Import Options…");
    session.app.simulate_prompt_answer("Read as Data");
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, _| {
        assert!(!doc.import.displayed().unwrap().has_header)
    });
}
