//! Gewu's native interface on gpui.
//!
//! Code map:
//! - `shell`: the application, document windows and their import, export and update jobs.
//! - `table`: the grid of one displayed view — interaction model, layout, frames, painting, Find
//!   and the table's panels.
//! - `panels`: the Inspector and the filter editor.
//! - `preferences`, `theme`, `ui`: settings, palettes and shared widgets and wording.
//! - `platform`: storage, the clipboard and, in `platform::macos`, every Objective-C call.
//! - `actions`: commands; `keymap`: their key bindings on each platform.
#![deny(unsafe_code, clippy::undocumented_unsafe_blocks)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod actions;
mod keymap;
mod panels;
mod platform;
mod preferences;
mod shell;
mod table;
mod theme;
mod ui;

#[cfg(test)]
mod ui_fixture;

#[cfg(feature = "dev-tools")]
#[doc(hidden)]
pub mod capture;
#[cfg(any(test, feature = "dev-tools"))]
#[doc(hidden)]
pub mod examples;

pub(crate) use ui::messages::counted;

/// Launch Gewu and open each path in its own document window.
pub fn run(paths: impl Iterator<Item = std::path::PathBuf>) {
    shell::run(paths)
}
