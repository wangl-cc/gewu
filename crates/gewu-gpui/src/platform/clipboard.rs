//! A pending table copy loses priority to any newer Gewu copy. On macOS and Windows
//! also check for writes by other apps before publishing the result.
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};

use gpui_kit::{App, ClipboardItem, Global};

#[cfg(target_os = "macos")]
pub(crate) use super::macos::pasteboard::PasteboardError;

/// Why the clipboard did not take the copied text.
#[cfg(not(target_os = "macos"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PasteboardError {}

/// Only the active request and its encoder need to keep the flag alive.
#[derive(Default)]
struct CurrentCopy(Weak<AtomicBool>);

impl Global for CurrentCopy {}

impl CurrentCopy {
    fn replace(&mut self, next: Weak<AtomicBool>) {
        if let Some(previous) = self.0.upgrade() {
            previous.store(true, Ordering::Relaxed);
        }
        self.0 = next;
    }
}

pub(crate) fn has_pending_copy(cx: &App) -> bool {
    cx.try_global::<CurrentCopy>()
        .and_then(|current| current.0.upgrade())
        .is_some_and(|cancelled| !cancelled.load(Ordering::Relaxed))
}

/// Toolkit text fields write directly to the pasteboard. Join their actions
/// to the same ordering as copies initiated by the table and other windows.
pub(crate) fn supersede(cx: &mut App) {
    cx.default_global::<CurrentCopy>().replace(Weak::new());
}

pub(crate) struct CopyRequest {
    pub(crate) cancelled: Arc<AtomicBool>,
    clipboard: ClipboardState,
}

impl CopyRequest {
    pub fn begin(cx: &mut App) -> Self {
        let cancelled = Arc::new(AtomicBool::new(false));
        cx.default_global::<CurrentCopy>()
            .replace(Arc::downgrade(&cancelled));
        Self {
            cancelled,
            clipboard: ClipboardState::read(cx),
        }
    }

    pub fn is_current(&self, cx: &App) -> bool {
        !self.cancelled.load(Ordering::Relaxed) && self.clipboard == ClipboardState::read(cx)
    }
}

impl Drop for CopyRequest {
    fn drop(&mut self) {
        // Closing the table drops the waiter even if the worker is inside a synchronous write.
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

#[derive(Eq, PartialEq)]
enum ClipboardState {
    #[cfg(target_os = "macos")]
    ChangeCount(isize),
    #[cfg(windows)]
    Sequence(u32),
    /// GPUI's portable clipboard exposes only its contents.
    Portable(Option<ClipboardItem>),
    #[cfg(not(any(target_os = "macos", windows)))]
    Untracked,
}

impl ClipboardState {
    fn read(cx: &App) -> Self {
        if super::Services::get(cx) == super::Services::Portable {
            return Self::Portable(cx.read_from_clipboard());
        }
        #[cfg(target_os = "macos")]
        {
            Self::ChangeCount(super::macos::pasteboard::change_count())
        }
        #[cfg(windows)]
        {
            // Two zero readings give no evidence of an external change.
            // In-app copies still participate in CurrentCopy ordering.
            Self::Sequence(super::windows::clipboard_sequence())
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            Self::Untracked
        }
    }
}

pub(crate) fn write_text(value: String, cx: &mut App) {
    supersede(cx);
    cx.write_to_clipboard(ClipboardItem::new_string(value));
}

pub(crate) fn write_tsv(value: String, cx: &mut App) -> Result<(), PasteboardError> {
    #[cfg(target_os = "macos")]
    if super::Services::get(cx) == super::Services::System {
        return super::macos::pasteboard::write_tsv(&value);
    }
    cx.write_to_clipboard(ClipboardItem::new_string(value));
    Ok(())
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
