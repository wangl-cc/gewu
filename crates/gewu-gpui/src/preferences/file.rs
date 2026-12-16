//! The settings file: preferences under stable names; missing or unknown values fall back to
//! the defaults.
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::*;
use crate::platform::storage::{read_json, settings_path, update_json_at};

const FORMATS: &[(&str, FileType)] = &[
    ("parquet", FileType::Parquet),
    ("csv", FileType::Csv),
    ("tsv", FileType::Tsv),
    ("xlsx", FileType::Xlsx),
];
const CONTRAST: &[(&str, HighContrast)] = &[
    ("system", HighContrast::System),
    ("off", HighContrast::Off),
    ("on", HighContrast::On),
];
const CODECS: &[(&str, ParquetCompression)] = &[
    ("zstd", ParquetCompression::Zstd),
    ("snappy", ParquetCompression::Snappy),
    ("gzip", ParquetCompression::Gzip),
    ("brotli", ParquetCompression::Brotli),
    ("lz4", ParquetCompression::Lz4),
    ("uncompressed", ParquetCompression::Uncompressed),
];

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SettingsFile {
    light_theme: Option<String>,
    dark_theme: Option<String>,
    high_contrast: Option<String>,
    font_size: Option<f32>,
    row_height: Option<f32>,
    show_row_numbers: Option<bool>,
    row_number_base: Option<u64>,
    copy_includes_headers: Option<bool>,
    statistics_digits: Option<usize>,
    remember_export_format: Option<bool>,
    last_export_format: Option<String>,
    parquet_compression: Option<String>,
    show_inspector: Option<bool>,
    skip_hide_warning: Option<bool>,
    automatic_update_checks: Option<bool>,
    automatic_update_install: Option<bool>,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

fn decode_choice<T: Copy>(value: Option<&str>, items: &[(&str, T)], fallback: T) -> T {
    value
        .and_then(|name| items.iter().find(|(label, _)| *label == name))
        .map_or(fallback, |(_, item)| *item)
}

fn encode_choice<T: PartialEq>(value: T, items: &[(&str, T)]) -> Option<String> {
    items
        .iter()
        .find(|(_, item)| *item == value)
        .map(|(label, _)| (*label).to_owned())
}

fn decode_theme(
    value: Option<&str>,
    choices: &[&'static Theme],
    fallback: &'static Theme,
) -> &'static Theme {
    value
        .and_then(|id| choices.iter().copied().find(|theme| theme.id == id))
        .unwrap_or(fallback)
}

pub(super) fn load() -> Preferences {
    settings_path()
        .as_deref()
        .map(load_from)
        .unwrap_or_default()
}

fn load_from(path: &Path) -> Preferences {
    decode(read_json(path).ok().flatten().unwrap_or_default())
}

fn decode(file: SettingsFile) -> Preferences {
    let d = Preferences::default();
    Preferences {
        light_theme: decode_theme(file.light_theme.as_deref(), Theme::LIGHT, d.light_theme),
        dark_theme: decode_theme(file.dark_theme.as_deref(), Theme::DARK, d.dark_theme),
        high_contrast: decode_choice(file.high_contrast.as_deref(), CONTRAST, d.high_contrast),
        font_size: file
            .font_size
            .filter(|v| v.is_finite())
            .map_or(d.font_size, |v| v.clamp(10., 20.)),
        row_height: file
            .row_height
            .filter(|v| ROW_HEIGHTS.contains(v))
            .unwrap_or(d.row_height),
        show_row_numbers: file.show_row_numbers.unwrap_or(d.show_row_numbers),
        row_number_base: file.row_number_base.map_or(d.row_number_base, |v| v.min(1)),
        copy_includes_headers: file
            .copy_includes_headers
            .unwrap_or(d.copy_includes_headers),
        statistics_digits: file
            .statistics_digits
            .map_or(d.statistics_digits, |v| v.clamp(3, 15)),
        remember_export_format: file
            .remember_export_format
            .unwrap_or(d.remember_export_format),
        last_export_format: decode_choice(
            file.last_export_format.as_deref(),
            FORMATS,
            d.last_export_format,
        ),
        parquet_compression: decode_choice(
            file.parquet_compression.as_deref(),
            CODECS,
            d.parquet_compression,
        ),
        show_inspector: file.show_inspector.unwrap_or(d.show_inspector),
        skip_hide_warning: file.skip_hide_warning.unwrap_or(d.skip_hide_warning),
        automatic_update_checks: file
            .automatic_update_checks
            .unwrap_or(d.automatic_update_checks),
        automatic_update_install: file
            .automatic_update_install
            .unwrap_or(d.automatic_update_install),
    }
}

pub(super) fn save(before: &Preferences, prefs: &Preferences) -> Result<Preferences, String> {
    let Some(path) = settings_path() else {
        return Ok(*prefs);
    };
    save_to(&path, before, prefs)
}

fn save_to(path: &Path, before: &Preferences, after: &Preferences) -> Result<Preferences, String> {
    // Toggle actions have already run against the values shown to this user.
    // Replay only their effects so a stale window cannot undo another writer's edits.
    let file = update_json_at(path, |path| {
        let mut file: SettingsFile = read_json(path)?.unwrap_or_default();
        if before.light_theme != after.light_theme {
            file.light_theme = Some(after.light_theme.id.to_owned());
        }
        if before.dark_theme != after.dark_theme {
            file.dark_theme = Some(after.dark_theme.id.to_owned());
        }
        if before.high_contrast != after.high_contrast {
            file.high_contrast = encode_choice(after.high_contrast, CONTRAST);
        }
        if before.font_size != after.font_size {
            file.font_size = Some(after.font_size);
        }
        if before.row_height != after.row_height {
            file.row_height = Some(after.row_height);
        }
        if before.show_row_numbers != after.show_row_numbers {
            file.show_row_numbers = Some(after.show_row_numbers);
        }
        if before.row_number_base != after.row_number_base {
            file.row_number_base = Some(after.row_number_base);
        }
        if before.copy_includes_headers != after.copy_includes_headers {
            file.copy_includes_headers = Some(after.copy_includes_headers);
        }
        if before.statistics_digits != after.statistics_digits {
            file.statistics_digits = Some(after.statistics_digits);
        }
        if before.remember_export_format != after.remember_export_format {
            file.remember_export_format = Some(after.remember_export_format);
        }
        if before.last_export_format != after.last_export_format {
            file.last_export_format = encode_choice(after.last_export_format, FORMATS);
        }
        if before.parquet_compression != after.parquet_compression {
            file.parquet_compression = encode_choice(after.parquet_compression, CODECS);
        }
        if before.show_inspector != after.show_inspector {
            file.show_inspector = Some(after.show_inspector);
        }
        if before.skip_hide_warning != after.skip_hide_warning {
            file.skip_hide_warning = Some(after.skip_hide_warning);
        }
        if before.automatic_update_checks != after.automatic_update_checks {
            file.automatic_update_checks = Some(after.automatic_update_checks);
        }
        if before.automatic_update_install != after.automatic_update_install {
            file.automatic_update_install = Some(after.automatic_update_install);
        }
        Ok(file)
    })?;
    Ok(decode(file))
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
