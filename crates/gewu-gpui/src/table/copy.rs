//! Copy a cell directly or encode a snapshot of the selected rows in the background.
//! The table owns the task. The clipboard decides which request may still publish.
use gpui_kit::{AppContext, Context, Window};

use super::{Notice, TableView};
use crate::platform::clipboard::{self, CopyRequest, PasteboardError};

/// Limit the encoded TSV before handing it to the pasteboard.
const COPY_BYTE_LIMIT: usize = 64 * 1024 * 1024;

pub(super) enum CopyFailure {
    Encode(gewu_core::Error),
    Pasteboard(PasteboardError),
}

impl CopyFailure {
    pub(super) fn message(&self) -> String {
        match self {
            Self::Encode(error) => crate::ui::errors::clipboard_message(error),
            Self::Pasteboard(error) => crate::ui::errors::pasteboard_message(*error).into(),
        }
    }
}

impl TableView {
    pub(super) fn copy_cell_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.copy_task = None;
        clipboard::write_text(text, cx);
        self.copy_finished(None, cx);
    }

    pub(super) fn copy(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(selection) = self.grid.selection() else {
            return;
        };
        let snapshot = self.snapshot();
        let data = snapshot
            .applied()
            .view()
            .select_rows(&selection.row_ranges(), &snapshot.columns().ids());
        let header = self.prefs.copy_includes_headers;
        let request = CopyRequest::begin(cx);
        self.copy_task = Some(cx.spawn(async move |this, cx| {
            let cancelled = request.cancelled.clone();
            let result = cx
                .background_spawn(async move { data?.to_tsv(header, COPY_BYTE_LIMIT, &cancelled) })
                .await;
            let _ = this.update(cx, |table, cx| {
                if !request.is_current(cx) {
                    return;
                }
                let failure = match result {
                    Ok(text) => clipboard::write_tsv(text, cx)
                        .err()
                        .map(CopyFailure::Pasteboard),
                    Err(error) => Some(CopyFailure::Encode(error)),
                };
                table.copy_finished(failure, cx);
            });
        }));
    }

    pub(super) fn copy_finished(&mut self, failure: Option<CopyFailure>, cx: &mut Context<Self>) {
        if let Some(failure) = failure {
            self.notice = Some(Notice::CopyFailed(failure));
            cx.notify();
        } else if matches!(self.notice, Some(Notice::CopyFailed(_))) {
            self.notice = None;
            cx.notify();
        }
    }
}

#[cfg(test)]
#[path = "copy_tests.rs"]
mod tests;
