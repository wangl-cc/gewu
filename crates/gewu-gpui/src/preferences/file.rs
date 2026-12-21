//! The settings file: preferences under stable names; missing or unknown values fall back to
//! the defaults.
use std::path::Path;

use gewu_core::{FileType, ParquetCompression};
use gpui_kit::base::ThemeAppearance;
use serde::{Deserialize, Serialize};

use super::{
    HighContrast, MAX_FONT_SIZE, MAX_STATISTICS_DIGITS, MIN_FONT_SIZE, MIN_STATISTICS_DIGITS,
    ROW_HEIGHTS, Theme,
};
use crate::platform::storage::{StorageError, read_json, update_json_at};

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

fn themes(choices: &[&'static Theme]) -> impl Iterator<Item = (&'static str, &'static Theme)> {
    choices.iter().map(|&theme| (theme.id, theme))
}

// Declare each preference once. Named choices persist their stable IDs.
// Edit only changed fields so unrelated unknown or out-of-range values survive.
macro_rules! preferences {
    (
        values { $($field:ident: $ty:ty = $default:expr,)* }
        choices { $($choice:ident: $kind:ty = $fallback:expr => $items:expr,)* }
    ) => {
        #[derive(Clone, Copy, PartialEq)]
        pub(crate) struct Preferences {
            $(pub $field: $ty,)*
            $(pub $choice: $kind,)*
        }

        impl Default for Preferences {
            fn default() -> Self {
                Self {
                    $($field: $default,)*
                    $($choice: $fallback,)*
                }
            }
        }

        #[derive(Default, Serialize, Deserialize)]
        #[serde(default)]
        struct SettingsFile {
            $($field: Option<$ty>,)*
            $($choice: Option<String>,)*
            #[serde(flatten)]
            extra: serde_json::Map<String, serde_json::Value>,
        }

        impl SettingsFile {
            fn decode(&self) -> Preferences {
                let defaults = Preferences::default();
                Preferences {
                    $($field: self.$field.unwrap_or(defaults.$field),)*
                    $($choice: $items
                        .find(|(id, _)| Some(*id) == self.$choice.as_deref())
                        .map_or(defaults.$choice, |(_, value)| value),)*
                }.validated()
            }

            fn apply_changes(&mut self, before: Preferences, after: Preferences) {
                $(if before.$field != after.$field {
                    self.$field = Some(after.$field);
                })*
                $(if before.$choice != after.$choice {
                    self.$choice = $items
                        .find(|(_, value)| *value == after.$choice)
                        .map(|(id, _)| id.to_owned());
                })*
            }
        }
    };
}

preferences! {
    values {
        font_size: f32 = crate::theme::metrics::TEXT_BODY.as_f32(),
        row_height: f32 = 28.,
        show_row_numbers: bool = true,
        row_number_base: u64 = 1,
        copy_includes_headers: bool = true,
        statistics_digits: usize = 5,
        remember_export_format: bool = true,
        // New documents start with this value, then track visibility independently.
        show_inspector: bool = true,
        skip_hide_warning: bool = false,
        automatic_update_checks: bool = false,
        automatic_update_download: bool = false,
    }
    choices {
        light_theme: &'static Theme = Theme::default_for(ThemeAppearance::Light) => themes(Theme::LIGHT),
        dark_theme: &'static Theme = Theme::default_for(ThemeAppearance::Dark) => themes(Theme::DARK),
        high_contrast: HighContrast = HighContrast::System => CONTRAST.iter().copied(),
        last_export_format: FileType = FileType::Parquet => FORMATS.iter().copied(),
        parquet_compression: ParquetCompression = ParquetCompression::Zstd => CODECS.iter().copied(),
    }
}

impl Preferences {
    fn validated(mut self) -> Self {
        self.font_size = if self.font_size.is_finite() {
            self.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
        } else {
            Self::default().font_size
        };
        if !ROW_HEIGHTS.contains(&self.row_height) {
            self.row_height = Self::default().row_height;
        }
        self.row_number_base = self.row_number_base.min(1);
        self.statistics_digits = self
            .statistics_digits
            .clamp(MIN_STATISTICS_DIGITS, MAX_STATISTICS_DIGITS);
        self
    }
}

pub(super) fn load_from(path: &Path) -> Preferences {
    read_json::<SettingsFile>(path)
        .ok()
        .flatten()
        .unwrap_or_default()
        .decode()
}

pub(super) fn update_at(
    path: &Path,
    edit: impl FnOnce(&mut Preferences),
) -> Result<Preferences, StorageError> {
    let file = update_json_at(path, |path| {
        let mut file: SettingsFile = read_json(path)?.unwrap_or_default();
        let before = file.decode();
        let mut after = before;
        edit(&mut after);
        file.apply_changes(before, after);
        Ok((file, before != after))
    })?;
    Ok(file.decode())
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
