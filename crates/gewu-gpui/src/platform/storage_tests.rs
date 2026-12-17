use super::*;

#[cfg(unix)]
#[test]
fn state_read_errors_prevent_replacing_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");
    // A symlink loop fails to read even as root, while a rename could still replace it.
    std::os::unix::fs::symlink(&path, &path).unwrap();
    assert!(matches!(
        update_state_at(&path, |state| state.last_update_check = 1234.5),
        Err(StorageError::Io { path: failed, .. }) if failed == path
    ));
    assert!(path.is_symlink());
}

#[test]
fn a_busy_state_file_can_be_retried_without_losing_another_writers_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");
    let lock = StateLock::acquire(&path).unwrap();
    // A concurrently spawning process can still hold a duplicate of the descriptor.
    #[cfg(unix)]
    let _inherited = lock.0.try_clone().unwrap();
    assert!(matches!(
        update_state_at(&path, |state| state.last_update_check = 1234.5),
        Err(StorageError::Busy)
    ));
    let saved = dir.path().join("saved.csv");
    let state = AppState {
        recent_files: vec![saved.clone()],
        ..AppState::default()
    };
    write_json(&path, &state).unwrap();
    drop(lock);
    update_state_at(&path, |state| state.last_update_check = 1234.5).unwrap();
    assert_eq!(AppState::load_from(&path).recent_files, [saved]);
}

#[test]
fn atomic_json_writes_cleanly_and_state_updates_preserve_sibling_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested/state.json");

    assert_eq!(AppState::load_from(&path), AppState::default());

    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"{not valid json").unwrap();
    assert_eq!(AppState::load_from(&path), AppState::default());

    update_state_at(&path, |state| {
        state.last_update_check = 1234.5;
    })
    .unwrap();
    update_state_at(&path, |state| {
        state.recent_files = vec![PathBuf::from("/tmp/a.parquet")];
    })
    .unwrap();

    let loaded = AppState::load_from(&path);
    assert_eq!(loaded.last_update_check, 1234.5);
    assert_eq!(loaded.recent_files, vec![PathBuf::from("/tmp/a.parquet")]);

    let mut entries: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    entries.sort();
    assert_eq!(entries, ["state.json", "state.json.lock"]);

    fs::write(
        &path,
        br#"{"recent_files":["/tmp/b.csv"],"last_update_check":-5.0,"unknown":true}"#,
    )
    .unwrap();
    let sanitized = AppState::load_from(&path);
    assert_eq!(sanitized.recent_files, vec![PathBuf::from("/tmp/b.csv")]);
    assert_eq!(sanitized.last_update_check, 0.);
}

#[test]
fn state_edits_preserve_fields_written_by_newer_versions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");
    let future = serde_json::json!({"workspaces":[{"tabs":[42,null],"active":true}]});
    let initial = serde_json::json!({
        "recent_files":["/tmp/a.csv"],
        "last_update_check": 10.0,
        "future":future
    });
    fs::write(&path, serde_json::to_vec(&initial).unwrap()).unwrap();
    update_state_at(&path, |state| state.recent_files.clear()).unwrap();
    let read = || serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(read()["future"], future);
    update_state_at(&path, |state| state.last_update_check = 11.0).unwrap();
    assert_eq!(
        read(),
        serde_json::json!({
            "recent_files":[], "last_update_check":11.0,"future":future
        })
    );
}
