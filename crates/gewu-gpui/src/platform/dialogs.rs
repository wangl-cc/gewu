//! Start prompts on the UI thread. Keep the open panel separately so a second
//! Open action can activate it while the document controller awaits the result.
use std::{
    path::{Path, PathBuf},
    pin::Pin,
};

use gewu_core::{FileType, ParquetCompression};
use gpui_kit::{App, PathPromptOptions, Window};

#[cfg(target_os = "macos")]
pub(crate) use super::macos::panels::PanelError;
#[cfg(target_os = "macos")]
use super::{Services, macos::panels};
type Choice<T, E> = Pin<Box<dyn Future<Output = Result<Option<T>, E>>>>;
type PromptError = Box<dyn std::error::Error + Send + Sync>;

/// The files chosen in a completed open panel.
pub(crate) struct OpenedFiles {
    pub paths: Vec<PathBuf>,
    /// Whether eligible files read their first row as column names.
    pub has_header: bool,
}

/// What the person chose in a completed panel.
pub(crate) struct ExportChoice {
    pub path: PathBuf,
    pub format: FileType,
    pub compression: ParquetCompression,
}

pub(crate) enum PickerError {
    #[cfg(target_os = "macos")]
    Native(panels::PanelError),
    Prompt(PromptError),
}

pub(crate) struct OpenPanel {
    #[cfg(target_os = "macos")]
    native: Option<panels::OpenPanel>,
}

impl OpenPanel {
    pub fn activate(&self) {
        #[cfg(target_os = "macos")]
        if let Some(panel) = &self.native {
            panel.activate();
        }
    }

    /// Portable prompts have no cancellation handle. In both cases the shell
    /// keeps waiting for the actual result before allowing a second picker.
    pub fn request_cancel(&self) {
        #[cfg(target_os = "macos")]
        if let Some(panel) = &self.native {
            panel.cancel();
        }
    }
}

pub(crate) fn open_files(
    supports_header: fn(&Path) -> bool,
    cx: &mut App,
) -> Result<(OpenPanel, Choice<OpenedFiles, PickerError>), PickerError> {
    #[cfg(target_os = "macos")]
    if Services::get(cx) == Services::System {
        let (panel, chosen) = panels::open_files(supports_header).map_err(PickerError::Native)?;
        return Ok((
            OpenPanel {
                native: Some(panel),
            },
            Box::pin(async move { Ok(chosen.receive().await) }),
        ));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = supports_header;
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: Some("Open".into()),
    });
    let panel = OpenPanel {
        #[cfg(target_os = "macos")]
        native: None,
    };
    Ok((
        panel,
        Box::pin(async move {
            paths
                .await
                .unwrap_or(Ok(None))
                .map(|paths| {
                    paths.map(|paths| OpenedFiles {
                        paths,
                        has_header: true,
                    })
                })
                .map_err(|error| PickerError::Prompt(error.into()))
        }),
    ))
}

pub(crate) enum SaveError {
    #[cfg(target_os = "macos")]
    Native(panels::PanelError),
    Prompt(PromptError),
    UnsupportedExtension,
}

pub(crate) struct ExportPrompt<'a> {
    pub directory: &'a Path,
    pub stem: &'a str,
    pub format: FileType,
    pub compression: ParquetCompression,
}

/// The system sheet offers a format menu. The portable prompt takes the
/// format from the chosen extension and keeps the proposed compression.
pub(crate) fn choose_export(
    prompt: ExportPrompt,
    message: &str,
    format_label: fn(FileType) -> String,
    window: &Window,
    cx: &mut App,
) -> Choice<ExportChoice, SaveError> {
    let ExportPrompt {
        directory,
        stem,
        format,
        compression,
    } = prompt;
    #[cfg(target_os = "macos")]
    if Services::get(cx) == Services::System {
        /// The formats offered, in menu order.
        const FORMATS: [FileType; 4] = [
            FileType::Parquet,
            FileType::Csv,
            FileType::Tsv,
            FileType::Xlsx,
        ];

        /// Parquet compressions offered, in menu order, with their names.
        const COMPRESSIONS: [(ParquetCompression, &str); 6] = [
            (ParquetCompression::Zstd, "Zstd"),
            (ParquetCompression::Snappy, "Snappy"),
            (ParquetCompression::Gzip, "Gzip"),
            (ParquetCompression::Brotli, "Brotli"),
            (ParquetCompression::Lz4, "LZ4"),
            (ParquetCompression::Uncompressed, "Uncompressed"),
        ];

        let formats: Vec<_> = FORMATS
            .iter()
            .map(|&format| (format, format_label(format)))
            .collect();

        let options = panels::ExportPanelOptions {
            title: "Export",
            message,
            directory,
            stem,
            formats: &formats,
            format,
            compression_label: "Compression:",
            compressions: &COMPRESSIONS,
            compression,
        };
        let chosen = panels::choose_export(window, &options);
        return Box::pin(async move { Ok(chosen.map_err(SaveError::Native)?.receive().await) });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (message, format_label, window);
    let receiver = cx.prompt_for_new_path(
        dunce::simplified(directory),
        Some(&format!("{stem}.{}", format.extension())),
    );
    Box::pin(async move {
        match receiver.await {
            Ok(Ok(Some(path))) => Ok(Some(ExportChoice {
                format: FileType::from_path(&path).ok_or(SaveError::UnsupportedExtension)?,
                path,
                compression,
            })),
            Ok(Ok(None)) | Err(_) => Ok(None),
            Ok(Err(error)) => Err(SaveError::Prompt(error.into())),
        }
    })
}
