//! Keep a single file picker alive until it reports a selection or is dismissed.
use gpui_kit::{App, Task};

use super::{Documents, open_with_header, report_window_error};
use crate::platform::dialogs::{self, OpenPanel, PickerError};

pub(super) struct FilePicker {
    pub panel: OpenPanel,
    _selection: Task<()>,
}

impl FilePicker {
    pub fn show(cx: &mut App) -> Result<Self, PickerError> {
        let (panel, selection) = dialogs::open_files(super::supports_header, cx)?;
        let task = cx.spawn(async move |cx| {
            let result = selection.await;
            cx.update(|cx| {
                cx.global_mut::<Documents>().picker = None;
                match result {
                    Ok(Some(files)) => open_with_header(files.paths, files.has_header, cx),
                    Err(error) => {
                        report_window_error(&crate::ui::errors::picker_message(&error), cx)
                    }
                    Ok(None) => {}
                }
                super::quit_if_windowless(cx);
            });
        });
        Ok(Self {
            panel,
            _selection: task,
        })
    }
}
