use super::{Import, ImportResult, ImportSession, Load};

fn options(has_header: bool) -> Import {
    Import {
        sheet: None,
        has_header,
    }
}

#[test]
fn a_superseded_read_cannot_publish_its_error_or_worksheet_list() {
    let mut imports = ImportSession::new(options(true));
    imports.request(options(false));
    let job = imports.pending().unwrap();
    assert_eq!(job.request.options, options(false));
    imports.request(options(true));
    let error = gewu_core::FileError::ErrorCell {
        sheet: "Bad".into(),
        row: 0,
        column: 0,
        error: "#DIV/0!".into(),
    };
    let result = ImportResult {
        request: job.request,
        dataset: Err((error.into(), Some(vec!["Bad".into(), "Good".into()]))),
    };
    assert!(imports.finish(result).is_none());
    assert!(imports.sheets().is_empty());
    assert_eq!(imports.pending().unwrap().request.options, options(true));
}

#[test]
fn a_failed_replacement_keeps_the_shown_table_selected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("table.csv");
    let mut imports = ImportSession::new(options(false));
    let read = |session: &mut ImportSession| session.finish(session.pending().unwrap().run(&path));
    assert!(read(&mut imports).is_none());
    assert_eq!(imports.selection(), &options(false));

    std::fs::write(&path, "score\n42\n").unwrap();
    imports.request(options(true));
    assert!(read(&mut imports).is_some());
    std::fs::rename(&path, dir.path().join("moved.csv")).unwrap();
    imports.request(options(false));
    assert!(read(&mut imports).is_none());
    assert!(matches!(imports.load(), Load::Failed(..)));
    assert_eq!(imports.selection(), &options(true));

    imports.request(options(false));
    assert!(imports.pending().is_some());
    imports.request(options(true));
    assert!(imports.pending().is_none());
    assert!(matches!(imports.load(), Load::Ready));
}
