//! The system file panels: opening documents and exporting a table. Each panel shows Gewu's
//! options in an accessory view and delivers the choice once, through a channel, when it
//! closes.
use gewu_core::FileType;
use objc2::{MainThreadMarker, Message, rc::Retained};
use objc2_app_kit::{NSSavePanel, NSStackView, NSUserInterfaceLayoutOrientation, NSView};
use objc2_foundation::{NSArray, NSString};
use objc2_uniform_type_identifiers::UTType;

use crate::platform::dialogs::{ExportChoice, OpenedFiles};
mod open;
mod save;
pub(crate) use open::OpenPanel;
use open::open_files_on;
pub(crate) use save::ExportPanelOptions;
use save::choose_export_on;

/// Why a system panel was not shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PanelError {
    /// AppKit panels can only be created on the main thread.
    NotMainThread,
    /// AppKit did not create the panel.
    Unavailable,
}

/// Show the open panel for documents. `supports_header` decides whether the header option
/// applies to the current selection.
pub(crate) fn open_files(
    supports_header: fn(&std::path::Path) -> bool,
) -> Result<(OpenPanel, Choice<OpenedFiles>), PanelError> {
    let main = MainThreadMarker::new().ok_or(PanelError::NotMainThread)?;
    open_files_on(main, supports_header).ok_or(PanelError::Unavailable)
}

/// Show the export panel as a sheet on `window`'s AppKit window.
pub(crate) fn choose_export(
    window: &gpui_kit::Window,
    options: &ExportPanelOptions,
) -> Result<Choice<ExportChoice>, PanelError> {
    let main = MainThreadMarker::new().ok_or(PanelError::NotMainThread)?;
    let sheet = super::ns_window(main, window);
    choose_export_on(main, sheet.as_deref(), options).ok_or(PanelError::Unavailable)
}

/// AppKit owns the completion block. The waiting task owns cancellation,
/// including for a save panel presented without a parent window.
pub(crate) struct Choice<T> {
    panel: Retained<NSSavePanel>,
    result: async_channel::Receiver<Option<T>>,
}

impl<T> Choice<T> {
    pub(crate) async fn receive(self) -> Option<T> {
        self.result.recv().await.ok().flatten()
    }
}

impl<T> Drop for Choice<T> {
    fn drop(&mut self) {
        if self.result.close() {
            cancel(&self.panel);
        }
    }
}

#[expect(
    unsafe_code,
    reason = "AppKit accepts a nil sender for the cancel action"
)]
fn cancel(panel: &NSSavePanel) {
    // SAFETY: NSSavePanel is main-thread-only and cancel: accepts a nil sender.
    unsafe { panel.cancel(None) }
}

fn choice<T: 'static>(panel: &NSSavePanel) -> (impl Fn(Option<T>) + 'static, Choice<T>) {
    let (sender, result) = async_channel::bounded(1);
    let on_finish = move |choice| {
        let _ = sender.try_send(choice);
        // Disarm cancellation even if the task has yet to consume the result.
        sender.close();
    };
    (on_finish, Choice {
        panel: panel.retain(),
        result,
    })
}

/// The type the system knows each format by. Parquet is declared by the app bundle.
fn content_type(format: FileType) -> Retained<UTType> {
    let identifier = match format {
        FileType::Parquet => "org.apache.parquet",
        FileType::Csv => "public.comma-separated-values-text",
        FileType::Tsv => "public.tab-separated-values-text",
        FileType::Xlsx => "org.openxmlformats.spreadsheetml.sheet",
    };
    UTType::importedTypeWithIdentifier(&NSString::from_str(identifier))
}

/// An accessory view: `views` side by side, sized to fit them.
fn accessory(main: MainThreadMarker, views: &[&NSView]) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), main);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    stack.setSpacing(8.);
    stack.setFrameSize(stack.fittingSize());
    stack
}
