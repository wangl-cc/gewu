use std::{cell::Cell, fs, rc::Rc};

use gewu_app::import::Load;
use gpui_kit::{
    Entity, ExternalPaths, FileDropEvent, InputEvent, VisualTestContext, point, px,
    test::TestWindowExt,
};

use super::{Document, Session, displayed_rows, fixture};
use crate::shell::{Documents, ImportOptions, OpenFiles};

#[test]
fn linux_startup_error_stays_visible_until_dismissed() {
    let session = Session::on(gpui_kit::OperatingSystem::Linux);
    let quit = Rc::new(Cell::new(false));
    session.app.update(|cx| {
        let quit = quit.clone();
        cx.on_action(move |_: &crate::shell::Quit, _| quit.set(true));
        crate::shell::report_window_error("File chooser portal unavailable", cx);
    });
    session.app.run_until_parked();
    assert!(!quit.get());
    let handle = session.app.read(|cx| {
        assert_eq!(cx.windows().len(), 1);
        cx.windows()[0]
    });
    let mut ui = VisualTestContext::from_window(handle, &session.app);
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("open-error").label(),
            Some("File chooser portal unavailable")
        );
        w.click("dismiss-open-error", cx);
    });
    ui.run_until_parked();
    session.app.read(|cx| assert!(cx.windows().is_empty()));
}

#[test]
fn cancelling_open_quits_only_when_there_is_no_desktop_window_or_menu_bar() {
    use gpui_kit::OperatingSystem::{Linux, Mac, Windows};

    for (os, has_document, quits) in [
        (Windows, false, true),
        (Linux, false, true),
        (Mac, false, false),
        (Windows, true, false),
    ] {
        let session = Session::on(os);
        if has_document {
            session.open(vec![fixture("multi-sheet.xlsx")]);
        }
        let quit = Rc::new(Cell::new(false));
        session.app.update(|cx| {
            let quit = quit.clone();
            cx.on_action(move |_: &crate::shell::Quit, _| quit.set(true));
            cx.dispatch_action(&OpenFiles);
        });
        session.app.run_until_parked();
        session.app.simulate_path_prompt_response(|_| None);
        session.app.run_until_parked();
        assert_eq!(quit.get(), quits, "{os:?}, has_document={has_document}");
    }
}

#[test]
fn repeated_open_requests_share_the_pending_window_and_allow_reopening_after_close() {
    let session = Session::on(gpui_kit::OperatingSystem::Windows);
    let path = fixture("multi-sheet.xlsx");
    let quit = Rc::new(Cell::new(false));
    session.app.update(|cx| {
        let quit = quit.clone();
        cx.on_action(move |_: &crate::shell::Quit, _| quit.set(true));
        crate::shell::open_paths(vec![path.clone(), path.clone()], cx);
        crate::shell::open_paths(vec![path.clone()], cx);
        assert!(cx.global::<Documents>().has_open_window(cx));
        crate::shell::quit_if_windowless(cx);
    });
    session.app.run_until_parked();
    assert!(!quit.get());
    assert_eq!(session.app.windows().len(), 1);
    let (_, mut first) = session.viewer(0);
    first.update(|window, _| window.remove_window());
    session.app.run_until_parked();
    assert!(session.app.windows().is_empty());
    session.open(vec![path]);
    assert_eq!(session.app.windows().len(), 1);
}

#[test]
fn control_shortcuts_reach_the_open_and_export_prompts() {
    use gpui_kit::OperatingSystem;
    for os in [OperatingSystem::Linux, OperatingSystem::Windows] {
        let session = Session::on(os);
        session.open(vec![fixture("multi-sheet.xlsx")]);
        let (_, mut ui) = session.viewer(0);
        ui.update(|w, cx| {
            w.render_frame(cx);
            w.press("ctrl-o", cx);
        });
        ui.run_until_parked();
        assert!(session.app.did_prompt_for_paths());
        session.app.simulate_path_prompt_response(|_| None);
        ui.run_until_parked();
        ui.update(|w, cx| w.press("ctrl-shift-e", cx));
        ui.run_until_parked();
        assert!(session.app.did_prompt_for_new_path());
    }
}

#[test]
fn opening_another_file_keeps_an_outstanding_system_prompt_connected() {
    let session = Session::on(gpui_kit::OperatingSystem::Linux);
    session.app.update(|cx| cx.dispatch_action(&OpenFiles));
    session.app.run_until_parked();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    session
        .app
        .simulate_path_prompt_response(|_| Some(vec![fixture("unicode-sheets.xlsx")]));
    session.app.run_until_parked();
    session.app.read(|cx| assert_eq!(cx.windows().len(), 2));
}

#[test]
fn picker_finder_and_file_drop_share_window_identity() {
    let session = Session::new();
    let file = fixture("multi-sheet.xlsx");
    session.app.update(|cx| cx.dispatch_action(&OpenFiles));
    session.app.run_until_parked();
    assert!(session.app.did_prompt_for_paths());
    session.app.simulate_path_prompt_response(|options| {
        assert!(options.files && options.multiple && !options.directories);
        Some(vec![file.clone()])
    });
    session.app.run_until_parked();
    #[cfg(unix)]
    let folder = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    let alias = folder.path().join("alias.xlsx");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&file, &alias).unwrap();
    #[cfg(not(unix))]
    let alias = fixture("./multi-sheet.xlsx");
    session.open(vec![alias]);
    session.app.read(|cx| assert_eq!(cx.windows().len(), 1));
    let (_, mut window) = session.viewer(0);
    let dir = tempfile::tempdir().unwrap();
    let second = dir.path().join("测量 数据.xlsx");
    fs::copy(fixture("unicode-sheets.xlsx"), &second).unwrap();
    window.update(|window, cx| {
        window.render_frame(cx);
        let position = point(px(50.), px(70.));
        window.dispatch_event(
            FileDropEvent::Entered {
                position,
                paths: ExternalPaths([second.clone()].into_iter().collect()),
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(FileDropEvent::Submit { position }.to_platform_input(), cx);
    });
    session.app.run_until_parked();
    session.app.read(|cx| {
        assert_eq!(cx.windows().len(), 2);
        assert_eq!(cx.global::<Documents>().recent.paths(), [
            second.canonicalize().unwrap(),
            file.canonicalize().unwrap()
        ]);
    });
}

#[test]
fn picker_header_choice_applies_to_eligible_files_and_parquet_offers_recovery() {
    let folder = tempfile::tempdir().unwrap();
    let csv = folder.path().join("sample.CSV");
    let tsv = folder.path().join("sample.tsv");
    let parquet = folder.path().join("damaged.parquet");
    fs::write(&csv, "first,second\n1,2\n").unwrap();
    fs::write(&tsv, "first\tsecond\n1\t2\n").unwrap();
    fs::write(&parquet, b"PAR1broken footer").unwrap();
    let session = Session::on(gpui_kit::OperatingSystem::Mac);
    session.app.update(|cx| {
        crate::shell::open_with_header(
            vec![csv, tsv, fixture("multi-sheet.xlsx"), parquet],
            false,
            cx,
        );
    });
    session.app.run_until_parked();
    for index in 0..3 {
        let (doc, _) = session.viewer(index);
        doc.read_with(&session.app, |doc, cx| {
            assert!(doc.header_available && !doc.import.displayed().unwrap().has_header);
            if index < 2 {
                assert_eq!(displayed_rows(doc, cx), 2);
            }
        });
    }
    let (doc, mut ui) = session.viewer(3);
    doc.read_with(&session.app, |doc, _| assert!(!doc.header_available));
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.is_action_available(&ImportOptions, cx));
        assert!(w.try_find("header-mode").is_none());
        assert!(w.try_find("open-error-text").is_none());
        assert_eq!(w.find("reveal-failed-file").label(), Some("Show in Finder"));
        w.click("open-error-details", cx);
        w.render_frame(cx);
        let details = w.find("open-error-text");
        assert_eq!(
            details.label().unwrap().matches("Parquet error:").count(),
            1
        );
        w.click("open-another-file", cx);
    });
    session.app.run_until_parked();
    assert!(session.app.did_prompt_for_paths());
}

#[test]
fn finder_import_options_warn_before_removing_conditions_and_allow_cancel() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("samples.csv");
    fs::write(&file, "group\nx\ny\nx\n").unwrap();
    let session = Session::new();
    session.open(vec![file]);
    let (doc, mut ui) = session.viewer(0);
    ui.update(|w, cx| {
        w.press("home", cx);
        w.dispatch_action(Box::new(crate::actions::FilterSelection), cx);
    });
    ui.run_until_parked();
    ui.dispatch_action(ImportOptions);
    ui.run_until_parked();
    let (_, detail) = session.app.pending_prompt().unwrap();
    assert!(detail.contains("clear Find, filters and sorting"));
    session.app.simulate_prompt_answer("Cancel");
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, cx| {
        assert!(doc.import.displayed().unwrap().has_header);
        assert_eq!(displayed_rows(doc, cx), 2);
    });
    ui.dispatch_action(ImportOptions);
    ui.run_until_parked();
    session.app.simulate_prompt_answer("Read as Data");
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, cx| {
        assert!(!doc.import.displayed().unwrap().has_header);
        assert_eq!(displayed_rows(doc, cx), 4);
    });
}

#[test]
fn import_menu_follows_the_active_file_format() {
    use gewu_core::{ColumnId, Dataset, FileType};

    let folder = tempfile::tempdir().unwrap();
    let csv = folder.path().join("source.csv");
    let parquet = folder.path().join("typed.parquet");
    fs::write(&csv, "score\n1\n2\n").unwrap();
    std::sync::Arc::new(Dataset::open(&csv).unwrap())
        .unfiltered()
        .unsorted()
        .export(&[ColumnId::from_raw(0)])
        .unwrap()
        .write(&parquet, FileType::Parquet, Default::default())
        .unwrap();
    let session = Session::new();
    session.open(vec![csv.clone(), parquet.clone()]);
    for (path, available) in [(csv.clone(), true), (parquet, false), (csv, true)] {
        session.open(vec![path]);
        session
            .app
            .update(|cx| assert_eq!(cx.is_action_available(&ImportOptions), available));
    }
}

#[test]
fn reopening_a_document_preserves_its_query_and_other_windows_queries() {
    let folder = tempfile::tempdir().unwrap();
    let first = folder.path().join("first.csv");
    let second = folder.path().join("second.csv");
    fs::write(&first, "group\na\nb\na\n").unwrap();
    fs::write(&second, "group\nx\ny\nz\ny\n").unwrap();
    let session = Session::new();
    session.open(vec![first.clone(), second]);
    let (first_doc, mut first_window) = session.viewer(0);
    let (second_doc, mut second_window) = session.viewer(1);
    let rows = |doc: &Entity<Document>| doc.read_with(&session.app, displayed_rows);
    let filter_first_row = |window: &mut VisualTestContext| {
        window.update(|w, cx| {
            w.render_frame(cx);
            w.press("home", cx);
            w.dispatch_action(Box::new(crate::actions::FilterSelection), cx);
        });
        window.run_until_parked();
    };
    filter_first_row(&mut first_window);
    assert_eq!((rows(&first_doc), rows(&second_doc)), (2, 4));
    filter_first_row(&mut second_window);
    assert_eq!((rows(&first_doc), rows(&second_doc)), (2, 1));
    session.open(vec![first]);
    assert_eq!(session.viewer(0).0, first_doc);
    assert_eq!((rows(&first_doc), rows(&second_doc)), (2, 1));
    first_window.dispatch_action(crate::actions::ClearFilters);
    first_window.run_until_parked();
    assert_eq!((rows(&first_doc), rows(&second_doc)), (3, 1));
}

#[test]
fn failed_header_reload_retries_the_requested_options() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("values.csv");
    let csv = "first,second\n1,2\n";
    fs::write(&file, csv).unwrap();
    let session = Session::new();
    session.open(vec![file.clone()]);
    let (doc, mut ui) = session.viewer(0);
    let original = doc.read_with(&session.app, |doc, _| doc.table.clone().unwrap());
    let moved = dir.path().join("held.csv");
    fs::rename(&file, &moved).unwrap();
    ui.dispatch_action(ImportOptions);
    ui.run_until_parked();
    session.app.simulate_prompt_answer("Read as Data");
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, _| {
        assert!(matches!(doc.import.load(), Load::Failed(_, _)));
        assert!(doc.import.displayed().unwrap().has_header);
        assert_eq!(doc.table.as_ref(), Some(&original));
    });
    fs::rename(moved, file).unwrap();
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("open-another-file").is_none());
        assert!(w.find("table-search").visible());
        w.click("retry-open", cx);
    });
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, cx| {
        assert!(matches!(doc.import.load(), Load::Ready));
        assert!(!doc.import.displayed().unwrap().has_header);
        assert_eq!(displayed_rows(doc, cx), 2);
    });
}
