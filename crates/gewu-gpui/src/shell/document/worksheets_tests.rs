use std::fs;

use gewu_app::import::Load;
use gpui_kit::{px, test::TestWindowExt};

use super::{Document, Session, fixture};
use crate::shell::{Documents, ImportOptions};

fn sheet_index(doc: &Document, name: &str) -> usize {
    doc.import.sheets().iter().position(|s| s == name).unwrap()
}

fn shown_sheet(doc: &Document) -> &str {
    doc.import.displayed().unwrap().sheet.as_deref().unwrap()
}

#[test]
fn single_value_distribution_centers_one_tick_under_the_bar() {
    let session = Session::new();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (_, mut ui) = session.viewer(0);
    ui.update(|w, cx| {
        w.render_frame(cx);
        let bar = w.find(("inspector-histogram-bin", 0usize)).bounds();
        let ticks: Vec<_> = gpui_kit::base::test_support::texts(w)
            .into_iter()
            .filter(|text| {
                text.text() == "0"
                    && text.bounds().top() >= bar.bottom()
                    && text.bounds().left() >= bar.left()
            })
            .collect();
        assert_eq!(ticks.len(), 1);
        assert!((ticks[0].bounds().center().x - bar.center().x).abs() <= px(1.));
    });
}

#[test]
fn sheet_switches_keep_the_shown_table_on_failure_or_cancellation() {
    let session = Session::new();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (doc, mut ui) = session.viewer(0);
    let original = doc.read_with(&session.app, |doc, _| {
        assert_eq!(shown_sheet(doc), "First");
        doc.table.clone().unwrap()
    });
    let index = |sheet| doc.read_with(&session.app, |doc, _| sheet_index(doc, sheet));
    let (bad, last, first) = (index("Bad"), index("Last"), index("First"));
    ui.update(|w, cx| w.click(("sheet", bad), cx));
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, _| {
        assert!(
            matches!(doc.import.load(), Load::Failed(_, error) if error.to_string().contains("#DIV/0!"))
        );
        assert_eq!(doc.table.as_ref(), Some(&original));
    });
    ui.update(|w, cx| {
        w.click(("sheet", last), cx);
        w.click(("sheet", first), cx);
    });
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, _| {
        assert!(matches!(doc.import.load(), Load::Ready));
        assert_eq!(doc.table.as_ref(), Some(&original));
    });
    ui.update(|w, cx| w.click(("sheet", last), cx));
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, _| {
        assert_eq!(shown_sheet(doc), "Last");
        assert_ne!(doc.table.as_ref(), Some(&original));
    });

    // A retained old table may still emit after the document has installed its successor.
    ui.update(|_, cx| {
        original.update(cx, |_, cx| {
            cx.emit(crate::table::TableEvent::ContextChanged)
        })
    });
    ui.run_until_parked();
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("Inspect column").value(), Some("column_3"));
    });
}

#[test]
fn a_narrow_workbook_shares_one_footer_between_worksheets_and_status() {
    let session = Session::new();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (doc, mut ui) = session.viewer(0);
    ui.simulate_resize(gpui_kit::size(px(340.), px(440.)));
    let last = doc.read_with(&session.app, |doc, _| sheet_index(doc, "Last"));
    ui.update(|w, cx| {
        w.render_frame(cx);
        let footer = w.find("document-footer").bounds();
        let tabs = w
            .within("document-footer")
            .find("worksheet-options")
            .bounds();
        let status = w.within("document-footer").find("footer-status").bounds();
        assert_eq!(tabs.center().y, status.center().y);
        assert!(footer.contains(&tabs.center()) && footer.contains(&status.center()));
        assert!(tabs.right() <= status.left() && status.right() < w.viewport_size().width);
        assert!(w.find(("sheet", last)).visible());
        w.click(("sheet", last), cx);
    });
    ui.run_until_parked();
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find(("sheet", last)).selected(), Some(true));
    });
    doc.read_with(&session.app, |doc, _| assert_eq!(shown_sheet(doc), "Last"));
}

#[test]
fn worksheet_and_header_edits_compose_before_the_reader_finishes() {
    let session = Session::new();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (doc, mut ui) = session.viewer(0);
    let (first, last) = doc.read_with(&session.app, |doc, _| {
        (sheet_index(doc, "First"), sheet_index(doc, "Last"))
    });

    ui.update(|w, cx| {
        w.click(("sheet", last), cx);
        w.render_frame(cx);
        assert!(w.try_find("header-mode").is_none());
        w.dispatch_action(Box::new(ImportOptions), cx);
    });
    ui.run_until_parked();
    session.app.simulate_prompt_answer("Read as Data");
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, _| {
        assert_eq!(shown_sheet(doc), "Last");
        assert!(!doc.import.displayed().unwrap().has_header);
    });

    ui.dispatch_action(ImportOptions);
    ui.run_until_parked();
    session.app.simulate_prompt_answer("Use as Column Names");
    ui.update(|w, cx| w.click(("sheet", first), cx));
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, _| {
        assert_eq!(shown_sheet(doc), "First");
        assert!(doc.import.displayed().unwrap().has_header);
    });
}

#[test]
fn unreadable_first_sheet_leaves_the_workbook_catalog_available() {
    let session = Session::new();
    session.open(vec![fixture("unreadable-first.xlsx")]);
    let (doc, mut ui) = session.viewer(0);
    ui.update(|w, cx| {
        w.render_frame(cx);
        if cx.platform_info().os == gpui_kit::OperatingSystem::Mac {
            assert!(w.find("document-title").bounds().size.width > px(84.));
        } else {
            assert!(w.find("File").visible());
        }
        assert!(w.try_find("table-search").is_none());
        assert!(w.is_action_available(&ImportOptions, cx));
    });
    let first = doc.read_with(&session.app, |doc, cx| {
        assert!(doc.table.is_none());
        assert!(
            matches!(doc.import.load(), Load::Failed(_, error) if error.to_string().contains("#DIV/0!"))
        );
        assert!(cx.global::<Documents>().recent.paths().is_empty());
        assert_eq!(doc.import.sheets()[0], "Bad");
        sheet_index(doc, "First")
    });
    ui.update(|w, cx| w.click(("sheet", first), cx));
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, cx| {
        assert!(matches!(doc.import.load(), Load::Ready));
        assert_eq!(shown_sheet(doc), "First");
        assert_eq!(
            cx.global::<Documents>().recent.paths(),
            std::slice::from_ref(&doc.path)
        );
    });
}

#[test]
fn reload_keeps_the_table_but_offers_sheets_from_the_replacement_workbook() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.xlsx");
    fs::copy(fixture("unicode-sheets.xlsx"), &path).unwrap();
    let session = Session::new();
    session.open(vec![path.clone()]);
    let (doc, mut ui) = session.viewer(0);
    let old = doc.read_with(&session.app, |doc, _| doc.table.clone().unwrap());

    fs::rename(&path, dir.path().join("old.xlsx")).unwrap();
    fs::copy(fixture("unreadable-first.xlsx"), &path).unwrap();
    ui.dispatch_action(crate::shell::Reload);
    ui.run_until_parked();
    let (first, last) = doc.read_with(&session.app, |doc, _| {
        assert!(matches!(doc.import.load(), Load::Failed(..)));
        assert_eq!(doc.table.as_ref(), Some(&old));
        assert_eq!(doc.import.sheets()[0], "Bad");
        (sheet_index(doc, "First"), sheet_index(doc, "Last"))
    });
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find(("sheet", first)).selected(), Some(false));
        w.click(("sheet", last), cx);
    });
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, _| assert_eq!(shown_sheet(doc), "Last"));
}

#[test]
fn chart_page_and_point_limit_survive_replacing_the_worksheet() {
    let session = Session::new();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (doc, mut ui) = session.viewer(0);
    let last = doc.read_with(&session.app, |d, _| sheet_index(d, "Last"));
    ui.update(|w, cx| w.click("Chart", cx));
    ui.run_until_parked();
    ui.update(|w, cx| w.click("scatter-limits", cx));
    ui.run_until_parked();
    ui.update(|w, cx| w.click(("points", 512usize), cx));
    ui.run_until_parked();
    ui.update(|w, cx| w.click("Column", cx));
    ui.run_until_parked();
    ui.update(|w, cx| w.click("Chart", cx));
    ui.run_until_parked();
    ui.update(|w, cx| {
        assert_eq!(w.find("scatter-limits").value(), Some("512"));
        w.click(("sheet", last), cx);
    });
    ui.run_until_parked();
    doc.read_with(&session.app, |d, _| assert_eq!(shown_sheet(d), "Last"));
    ui.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("Chart").selected(), Some(true));
        assert_eq!(w.find("scatter-limits").value(), Some("512"));
    });
}

#[test]
fn successive_unicode_sheet_requests_preserve_exact_names() {
    let session = Session::new();
    session.open(vec![fixture("unicode-sheets.xlsx")]);
    let (doc, mut ui) = session.viewer(0);
    let (composed, decomposed) = doc.read_with(&session.app, |doc, _| {
        (
            sheet_index(doc, "Caf\u{e9}"),
            sheet_index(doc, "Cafe\u{301}"),
        )
    });
    ui.update(|w, cx| {
        w.click(("sheet", composed), cx);
        w.click(("sheet", decomposed), cx);
    });
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, cx| {
        assert_eq!(shown_sheet(doc), "Cafe\u{301}");
        assert_eq!(
            doc.table
                .as_ref()
                .unwrap()
                .read(cx)
                .snapshot()
                .columns()
                .len(),
            1
        );
    });
}

#[test]
fn export_keeps_the_original_worksheet_when_the_save_panel_outlives_a_switch() {
    let session = Session::new();
    session.open(vec![fixture("multi-sheet.xlsx")]);
    let (doc, mut ui) = session.viewer(0);
    ui.dispatch_action(crate::actions::ExportTable);
    ui.run_until_parked();
    assert!(session.app.did_prompt_for_new_path());
    let last = doc.read_with(&session.app, |doc, _| sheet_index(doc, "Last"));
    ui.update(|w, cx| w.click(("sheet", last), cx));
    ui.run_until_parked();
    doc.read_with(&session.app, |doc, _| assert_eq!(shown_sheet(doc), "Last"));
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("first.csv");
    session
        .app
        .simulate_new_path_selection(|_| Some(dest.clone()));
    ui.run_until_parked();
    assert_eq!(
        fs::read_to_string(dest)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        ["column_0", "0.0"]
    );
}
