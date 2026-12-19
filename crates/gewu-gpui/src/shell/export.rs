//! A document's export job: choosing the destination and format, writing the captured view
//! and reporting progress. The job outlives the table it was captured from, so replacing the
//! displayed worksheet or import options does not interrupt it.
//!
//! On macOS the system save panel offers the formats in its format menu and Parquet's
//! compression below it. Elsewhere, and in tests, the toolkit's save prompt is used: the
//! chosen file name's extension selects the format, and Parquet uses the remembered
//! compression.
use std::{path::Path, sync::Arc, time::Duration};

use gewu_core::{Export, ExportOptions, FileType};
use gpui_kit::*;

use crate::{
    platform::dialogs::{self, ExportChoice, ExportPrompt, SaveError},
    preferences::Preferences,
    table::ExportSource,
};

#[derive(Default)]
pub(super) enum ExportController {
    #[default]
    Idle,
    Choosing {
        _task: Task<()>,
    },
    Writing(WorkingExport),
    /// The name of the file written.
    Exported(String),
    Cancelled,
    Failed(ExportFailure),
}

pub(super) enum ExportFailure {
    Destination(SaveError),
    Write(gewu_core::Error),
}

impl ExportFailure {
    fn message(&self) -> String {
        match self {
            Self::Destination(error) => crate::ui::errors::destination_message(error),
            Self::Write(error) => crate::ui::errors::message(error),
        }
    }
}

pub(super) struct WorkingExport {
    job: Arc<Export>,
    _write: Task<()>,
    _progress: Task<()>,
}

// A closed document must stop its writer even when the blocking encoder has already started.
impl Drop for WorkingExport {
    fn drop(&mut self) {
        self.job.cancel();
    }
}

impl ExportController {
    /// A document runs one export at a time, from choosing its destination until it finishes.
    pub(super) fn is_busy(&self) -> bool {
        matches!(self, Self::Choosing { .. } | Self::Writing(_))
    }

    /// Ask where and as what to export `source`, starting from the remembered format.
    pub(super) fn choose(&mut self, source: ExportSource, window: &Window, cx: &mut Context<Self>) {
        // Commands already dispatched can arrive before the menu sees the busy state.
        if self.is_busy() {
            return;
        }
        let prefs = Preferences::get(cx);
        let format = if prefs.remember_export_format {
            prefs.last_export_format
        } else {
            FileType::Parquet
        };
        let compression = prefs.parquet_compression;
        let directory = source.path.parent().unwrap_or(Path::new("."));
        let stem = format!(
            "{}-export",
            source
                .path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
        );
        let message = format!(
            "Export {} · visible columns in display order",
            crate::counted(source.view.row_count(), "row")
        );
        let chosen = dialogs::choose_export(
            ExportPrompt {
                directory,
                stem: &stem,
                format,
                compression,
            },
            &message,
            crate::ui::messages::format_choice_label,
            window,
            cx,
        );
        *self = ExportController::Choosing {
            _task: cx.spawn(async move |this, cx| {
                let destination = chosen.await;
                let _ = this.update(cx, |model, cx| {
                    *model = match destination {
                        Ok(Some(destination)) => Self::write_export(source, destination, cx),
                        Ok(None) => Self::Idle,
                        Err(error) => Self::Failed(ExportFailure::Destination(error)),
                    };
                    cx.notify();
                });
            }),
        };
        cx.notify();
    }

    fn write_export(
        source: ExportSource,
        destination: ExportChoice,
        cx: &mut Context<Self>,
    ) -> Self {
        let ExportChoice {
            path,
            format,
            compression,
        } = destination;
        let job = match source.view.export(&source.columns, format) {
            Ok(job) => Arc::new(job),
            Err(error) => return Self::Failed(ExportFailure::Write(error)),
        };
        let writer = job.clone();
        let options = ExportOptions {
            nested_as_text: true,
            parquet_compression: compression,
            ..Default::default()
        };
        let title = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let write = cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    writer
                        .write_with_options(&path, &options)
                        .map(|()| super::canonical(path))
                })
                .await;
            let _ = this.update(cx, |model, cx| {
                *model = match result {
                    Ok(path) => {
                        super::Documents::file_replaced(&path, cx);
                        Preferences::update(cx, |p| {
                            p.last_export_format = format;
                            if format == FileType::Parquet {
                                p.parquet_compression = compression;
                            }
                        });
                        ExportController::Exported(title)
                    }
                    Err(gewu_core::Error::Export(gewu_core::ExportError::Cancelled)) => {
                        ExportController::Cancelled
                    }
                    Err(error) => ExportController::Failed(ExportFailure::Write(error)),
                };
                cx.notify();
            });
        });
        let progress = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self::Writing(WorkingExport {
            job,
            _write: write,
            _progress: progress,
        })
    }
}

impl Render for ExportController {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = div().min_w_0().flex().items_center().gap_1();
        let status = |text: SharedString| div().min_w_0().truncate().child(text);
        match self {
            ExportController::Idle => bar,
            ExportController::Choosing { .. } => {
                bar.child(status("Choosing export destination…".into()))
            }
            ExportController::Exported(name) => {
                bar.child(status(format!("Exported {name}").into()))
            }
            ExportController::Cancelled => bar.child(status("Export cancelled".into())),
            ExportController::Failed(failure) => {
                let message: SharedString = failure.message().into();
                bar.text_color(crate::theme::GewuPalette::get(cx).danger_text)
                    .child(crate::ui::errors::warning_icon())
                    .child(
                        status(message.clone())
                            .id("export-failure")
                            .role(Role::Alert)
                            .aria_label(message)
                            .test_support(),
                    )
            }
            ExportController::Writing(active) => {
                let progress = active.job.progress();
                bar.child(status(
                    format!(
                        "Exporting {} / {}",
                        crate::ui::messages::format_count(progress.rows_written),
                        crate::counted(progress.total_rows, "row")
                    )
                    .into(),
                ))
                .child(
                    crate::ui::status_button("cancel-export", "Cancel export", cx).on_click(
                        cx.listener(|t, _, _, _| {
                            if let ExportController::Writing(active) = t {
                                active.job.cancel();
                            }
                        }),
                    ),
                )
            }
        }
    }
}
