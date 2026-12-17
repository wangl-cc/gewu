use super::*;

#[test]
fn parses_bundle_info_plist_and_reports_running_os_version() {
    let plist = br#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>cc.loongw.Gewu</string>
  <key>CFBundleShortVersionString</key><string>1.2.3</string>
  <key>CFBundleVersion</key><string>42</string>
  <key>LSMinimumSystemVersion</key><string>15.0</string>
</dict></plist>"#;
    let info = parse_info_plist(plist).unwrap();
    assert_eq!(info.identifier, "cc.loongw.Gewu");
    assert_eq!(info.version, Version::new(1, 2, 3));
    assert_eq!(info.build, 42);
    assert_eq!(info.minimum_macos, Version::new(15, 0, 0));

    let os = os_version().unwrap();
    assert!(os >= Version::new(14, 0, 0));
}

fn fixture(app: &Path, version: &str, build: u64) -> PathBuf {
    let helper = app.join("Contents/Helpers/gewu-update");
    fs::create_dir_all(helper.parent().unwrap()).unwrap();
    fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    fs::copy("/bin/echo", &helper).unwrap();
    fs::copy("/bin/echo", app.join("Contents/MacOS/Gewu")).unwrap();
    fs::write(
        app.join("Contents/Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{IDENTIFIER}</string>
<key>CFBundleExecutable</key><string>Gewu</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
<key>CFBundleVersion</key><string>{build}</string>
<key>LSMinimumSystemVersion</key><string>15.0</string>
</dict></plist>"#
        ),
    )
    .unwrap();
    helper
}

#[test]
fn the_lock_precedes_inspection_and_rechecking_avoids_a_second_download() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("Gewu.app");
    let helper = app.join("Contents/Helpers/gewu-update");
    let lock = File::open(dir.path()).unwrap();
    lock.try_lock().unwrap();
    // Neither plist nor executable exists yet. Contention must win over either error.
    let error = Installation::begin(&app, &helper).err().unwrap();
    assert!(matches!(error, Failure::Busy));
    fixture(&app, "2.0.0", 2);
    drop(lock);
    let release =
        Release::parse(br#"{"version":"2.0.0","build":2,"minimum_macos":"15.0.0"}"#).unwrap();
    let install = Installation::begin(&app, &helper).unwrap();
    assert!(
        !install
            .install(
                &release,
                &os_version().unwrap(),
                &release.version,
                |_| panic!("already installed")
            )
            .unwrap()
    );
}

#[test]
fn rejected_candidate_cleans_staging_and_preserves_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("Gewu.app");
    let helper = fixture(&app, "1.0.0", 1);
    let next = tempfile::tempdir().unwrap();
    let candidate = next.path().join("Gewu.app");
    fixture(&candidate, "2.0.0", 2);
    let release =
        Release::parse(br#"{"version":"2.0.0","build":2,"minimum_macos":"15.0.0"}"#).unwrap();
    let result = Installation::begin(&app, &helper).unwrap().install(
        &release,
        &os_version().unwrap(),
        &release.version,
        |archive| {
            let status = Command::new("/usr/bin/ditto")
                .args(["-c", "-k", "--keepParent"])
                .arg(&candidate)
                .arg(archive)
                .status()?;
            assert!(status.success());
            Ok(())
        },
    );
    assert!(matches!(result, Err(Failure::Rejected(_))));
    assert_eq!(read_info_plist(&app).unwrap().build, 1);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn exchange_either_preserves_the_installation_or_swaps_two_complete_bundles() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("Gewu.app");
    let candidate = dir.path().join("candidate.app");
    fixture(&app, "1.0.0", 1);
    assert!(exchange(&app, &candidate).is_err());
    assert_eq!(read_info_plist(&app).unwrap().build, 1);
    fixture(&candidate, "2.0.0", 2);
    exchange(&app, &candidate).unwrap();
    assert_eq!(read_info_plist(&app).unwrap().build, 2);
    assert_eq!(read_info_plist(&candidate).unwrap().build, 1);
}

#[test]
fn exit_codes_match_the_documented_application_protocol() {
    for (failure, expected) in [
        (Failure::Other("detail".into()), 1),
        (Failure::Busy, 2),
        (Failure::Transfer("detail".into()), 3),
        (Failure::Offer("detail".into()), 4),
        (Failure::Rejected("detail".into()), 5),
        (Failure::Install("detail".into()), 6),
    ] {
        let (code, detail) = failure.report();
        assert_eq!(code, expected);
        assert!(!detail.is_empty());
    }
}
