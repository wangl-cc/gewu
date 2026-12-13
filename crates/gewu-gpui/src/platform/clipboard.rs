//! Copying table text. A copy is current only while no newer copy started, in any window, and
//! nothing else wrote the pasteboard meanwhile: toolkit text fields write it without going
//! through here. Only the current request can publish its result.
use std::sync::{Arc, OnceLock, Weak};

use gewu_core::Export;
use gpui_kit::{App, ClipboardItem, Global};

#[cfg(target_os = "macos")]
pub(crate) use super::macos::pasteboard::PasteboardError;

/// Why the clipboard did not take the copied text.
#[cfg(not(target_os = "macos"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PasteboardError {}

/// While waiting for the row mapping, the slot is empty. Either the worker registers
/// its writer first, or cancellation prevents registration. Only the worker owns the writer.
#[derive(Default)]
pub(crate) struct CopyEncoder {
    registration: OnceLock<Registration>,
}

enum Registration {
    Cancelled,
    Registered(Weak<Export>),
}

impl CopyEncoder {
    pub(crate) fn prepare(
        &self,
        build: impl FnOnce() -> gewu_core::Result<Export>,
    ) -> gewu_core::Result<Arc<Export>> {
        // A superseded worker may still be queued. Skip materializing its row indices.
        if self.registration.get().is_some() {
            return Err(gewu_core::Error::Cancelled);
        }
        let job = Arc::new(build()?);
        // Cancellation could also have arrived while the worker prepared the rows.
        self.registration
            .set(Registration::Registered(Arc::downgrade(&job)))
            .map_err(|_| gewu_core::Error::Cancelled)?;
        Ok(job)
    }

    fn cancel(&self) {
        if let Registration::Registered(writer) =
            self.registration.get_or_init(|| Registration::Cancelled)
            && let Some(writer) = writer.upgrade()
        {
            writer.cancel();
        }
    }
}

#[derive(Default)]
struct CurrentCopy(Weak<CopyEncoder>);

impl Global for CurrentCopy {}

impl CurrentCopy {
    fn replace(&mut self, next: Weak<CopyEncoder>) {
        if let Some(previous) = self.0.upgrade() {
            previous.cancel();
        }
        self.0 = next;
    }
}

/// Toolkit text fields write the native pasteboard without going through `write_text`.
pub(crate) struct CopyRequest {
    pub(crate) encoder: Arc<CopyEncoder>,
    clipboard: ClipboardState,
}

impl CopyRequest {
    pub fn begin(cx: &mut App) -> Self {
        let encoder = Arc::new(CopyEncoder::default());
        cx.default_global::<CurrentCopy>()
            .replace(Arc::downgrade(&encoder));
        Self {
            encoder,
            clipboard: ClipboardState::read(cx),
        }
    }

    pub fn is_current(&self, cx: &App) -> bool {
        cx.global::<CurrentCopy>()
            .0
            .ptr_eq(&Arc::downgrade(&self.encoder))
            && self.clipboard == ClipboardState::read(cx)
    }
}

impl Drop for CopyRequest {
    fn drop(&mut self) {
        // Closing the table drops the waiter even if the worker is inside a synchronous write.
        self.encoder.cancel();
    }
}

#[derive(Eq, PartialEq)]
enum ClipboardState {
    #[cfg(target_os = "macos")]
    ChangeCount(isize),
    #[cfg(test)]
    TestContents(Option<ClipboardItem>),
    #[cfg(not(target_os = "macos"))]
    Untracked,
}

impl ClipboardState {
    fn read(_cx: &App) -> Self {
        // The GPUI test platform only exposes the contents of its in-memory clipboard.
        #[cfg(test)]
        if _cx.is_test() {
            return Self::TestContents(_cx.read_from_clipboard());
        }
        #[cfg(target_os = "macos")]
        {
            Self::ChangeCount(super::macos::pasteboard::change_count())
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self::Untracked
        }
    }
}

pub(crate) fn write_text(value: String, cx: &mut App) {
    cx.default_global::<CurrentCopy>().replace(Weak::new());
    cx.write_to_clipboard(ClipboardItem::new_string(value));
}

pub(crate) fn write_tsv(value: String, cx: &mut App) -> Result<(), PasteboardError> {
    #[cfg(target_os = "macos")]
    if !cx.is_test() {
        return super::macos::pasteboard::write_tsv(&value);
    }
    cx.write_to_clipboard(ClipboardItem::new_string(value));
    Ok(())
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
