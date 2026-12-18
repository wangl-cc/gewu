use gpui_kit::TestAppContext;

use super::*;

#[test]
fn failed_recent_changes_keep_the_saved_menu_available_for_retry() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");
    let saved = dir.path().join("saved.csv");
    storage::update_state_at(&path, |state| state.recent_files.push(saved.clone())).unwrap();
    let mut recent = persisted_at(&path);
    // A regular file cannot serve as the parent directory for an atomic write.
    recent.state_path = Some(path.join("state.json"));
    assert!(recent.clear().is_err());
    assert_eq!(recent.paths(), std::slice::from_ref(&saved));
    let app = TestAppContext::single();
    assert!(
        app.update(|cx| recent.record(&dir.path().join("another.csv"), cx))
            .is_err()
    );
    assert_eq!(recent.paths(), [saved]);
    recent.state_path = Some(path.clone());
    recent.clear().unwrap();
    assert!(persisted_at(&path).paths().is_empty());
}

fn persisted_at(state_path: &Path) -> RecentDocuments {
    let mut paths = storage::AppState::load_from(state_path).recent_files;
    paths.truncate(MAX_RECENT);
    RecentDocuments {
        paths,
        state_path: Some(state_path.to_owned()),
        #[cfg(target_os = "macos")]
        macos: None,
    }
}

#[test]
fn separate_sessions_merge_new_files_without_restoring_cleared_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");
    let app = TestAppContext::single();
    let mut first = persisted_at(&path);
    let old = dir.path().join("old.csv");
    let new = dir.path().join("new.csv");
    let last = dir.path().join("last.csv");
    app.update(|cx| {
        first.record(&old, cx).unwrap();
        let mut second = persisted_at(&path);
        first.clear().unwrap();
        second.record(&new, cx).unwrap();
        assert_eq!(second.paths(), std::slice::from_ref(&new));
        first.record(&last, cx).unwrap();
        assert_eq!(first.paths(), [last, new]);
        assert_eq!(persisted_at(&path).paths(), first.paths());
    });
}

#[test]
fn persisted_recent_documents_deduplicate_cap_reload_and_preserve_other_state() {
    let dir = tempfile::tempdir().unwrap();
    let state_path = dir.path().join("state.json");
    storage::update_state_at(&state_path, |state| state.last_update_check = 42.0).unwrap();

    let app = TestAppContext::single();
    let mut recent = persisted_at(&state_path);
    app.update(|cx| {
        for i in 0..12 {
            recent
                .record(&dir.path().join(format!("file-{i}.parquet")), cx)
                .unwrap();
        }
        recent
            .record(&dir.path().join("file-5.parquet"), cx)
            .unwrap();
    });

    let paths = recent.paths();
    assert_eq!(paths.len(), MAX_RECENT);
    assert_eq!(paths[0], dir.path().join("file-5.parquet"));
    assert_eq!(paths[1], dir.path().join("file-11.parquet"));
    assert!(!paths.contains(&dir.path().join("file-0.parquet")));
    assert!(!paths.contains(&dir.path().join("file-1.parquet")));

    let reloaded = persisted_at(&state_path);
    assert_eq!(reloaded.paths(), paths);
    assert_eq!(
        storage::AppState::load_from(&state_path).last_update_check,
        42.0
    );

    recent.clear().unwrap();
    assert!(recent.paths().is_empty());
    let after_clear = storage::AppState::load_from(&state_path);
    assert!(after_clear.recent_files.is_empty());
    assert_eq!(after_clear.last_update_check, 42.0);
}
