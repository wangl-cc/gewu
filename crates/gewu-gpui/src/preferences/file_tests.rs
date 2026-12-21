use std::fs;

use super::{FileType, HighContrast, ParquetCompression, Preferences, load_from, update_at};
use crate::theme::palettes::{catppuccin, default};

#[test]
fn settings_json_round_trips_all_preferences_including_enums_and_fractions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");

    assert!(load_from(&path) == Preferences::default());

    let custom = Preferences {
        light_theme: &catppuccin::LATTE,
        dark_theme: &catppuccin::MOCHA,
        high_contrast: HighContrast::On,
        font_size: 15.75,
        row_height: 32.,
        show_row_numbers: false,
        row_number_base: 0,
        copy_includes_headers: false,
        statistics_digits: 9,
        remember_export_format: false,
        last_export_format: FileType::Xlsx,
        parquet_compression: ParquetCompression::Lz4,
        show_inspector: false,
        skip_hide_warning: true,
        automatic_update_checks: true,
        automatic_update_download: true,
    };
    update_at(&path, |p| *p = custom).unwrap();
    assert!(load_from(&path) == custom);

    for mode in [HighContrast::System, HighContrast::Off, HighContrast::On] {
        let updated = Preferences {
            high_contrast: mode,
            ..custom
        };
        update_at(&path, |p| *p = updated).unwrap();
        assert_eq!(load_from(&path).high_contrast, mode);
    }
    assert!(!HighContrast::Off.enabled(true));
    assert!(HighContrast::On.enabled(false));
    assert!(!HighContrast::System.enabled(false));
    assert!(HighContrast::System.enabled(true));
}

#[test]
fn partial_corrupt_or_out_of_range_settings_json_falls_back_per_field() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");

    fs::write(&path, b"{invalid json").unwrap();
    assert!(load_from(&path) == Preferences::default());

    fs::write(
        &path,
        br#"{
            "light_theme": "catppuccin-mocha",
            "dark_theme": "unknown-theme",
            "font_size": 99.0,
            "row_height": 10.0,
            "row_number_base": 5,
            "statistics_digits": 1,
            "last_export_format": "unknown-format",
            "parquet_compression": "brotli",
            "automatic_update_checks": true,
            "extra_future_key": 123
        }"#,
    )
    .unwrap();
    let loaded = load_from(&path);
    assert_eq!(loaded.light_theme, &default::LIGHT);
    assert_eq!(loaded.dark_theme, &default::DARK);
    assert_eq!(loaded.font_size, 20.);
    assert_eq!(loaded.row_height, Preferences::default().row_height);
    assert_eq!(loaded.row_number_base, 1);
    assert_eq!(loaded.statistics_digits, 3);
    assert_eq!(loaded.last_export_format, FileType::Parquet);
    assert_eq!(loaded.parquet_compression, ParquetCompression::Brotli);
    assert!(loaded.automatic_update_checks);
    assert_eq!(loaded.show_inspector, Preferences::default().show_inspector);
}

#[test]
fn row_height_must_be_one_of_the_settings_choices() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, br#"{"row_height":31.25,"show_row_numbers":false}"#).unwrap();
    let prefs = load_from(&path);
    assert_eq!(prefs.row_height, Preferences::default().row_height);
    assert!(!prefs.show_row_numbers);
}

#[test]
fn export_updates_preserve_unrelated_and_unknown_settings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(
        &path,
        br#"{"unknown":42,"dark_theme":"future","row_height":31}"#,
    )
    .unwrap();
    update_at(&path, |p| p.font_size = 16.).unwrap();
    let committed = update_at(&path, |p| p.last_export_format = FileType::Csv).unwrap();
    assert_eq!(committed.font_size, 16.);
    assert_eq!(committed.last_export_format, FileType::Csv);
    assert!(load_from(&path) == committed);
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["unknown"], 42);
    assert_eq!(saved["dark_theme"], "future");
    assert_eq!(saved["row_height"], 31.);
}

#[test]
fn edits_leave_malformed_unchanged_or_locked_settings_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let save = || update_at(&path, |p| p.show_inspector = false);
    fs::write(&path, b"{broken").unwrap();
    assert!(save().is_err());
    assert_eq!(fs::read(&path).unwrap(), b"{broken");

    fs::write(&path, b"{}").unwrap();
    update_at(&path, |p| p.show_inspector = true).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"{}");
    let lock = fs::File::create(path.with_added_extension("lock")).unwrap();
    lock.try_lock().unwrap();
    assert!(save().is_err());
    assert_eq!(fs::read(&path).unwrap(), b"{}");
}

#[test]
fn failed_save_keeps_the_last_good_session_settings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let app = gpui_kit::TestAppContext::single();
    app.update(|cx| {
        let before = Preferences {
            font_size: 17.,
            ..Preferences::default()
        };
        cx.set_global(before);
        cx.set_global(crate::preferences::SettingsPath(path.clone()));
        fs::write(&path, b"{broken").unwrap();
        Preferences::update(cx, |p| p.last_export_format = FileType::Xlsx);
        assert_eq!(Preferences::get(cx).font_size, before.font_size);
        assert!(Preferences::get(cx) == before);
        assert_eq!(fs::read(&path).unwrap(), b"{broken");
    });
    app.quit();
}

#[test]
fn repeating_a_local_choice_updates_a_newer_file_without_reverting_other_edits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let app = gpui_kit::TestAppContext::single();
    app.update(|cx| {
        cx.set_global(Preferences::default());
        cx.set_global(crate::preferences::SettingsPath(path.clone()));
        // Another instance changed both settings after this one opened.
        fs::write(&path, br#"{"font_size":17,"last_export_format":"csv"}"#).unwrap();
        assert_eq!(Preferences::get(cx).last_export_format, FileType::Parquet);
        Preferences::update(cx, |p| p.last_export_format = FileType::Parquet);
        let stored = load_from(&path);
        assert_eq!(stored.last_export_format, FileType::Parquet);
        assert_eq!(stored.font_size, 17.);
        assert!(stored == Preferences::get(cx));
    });
    app.quit();
}
