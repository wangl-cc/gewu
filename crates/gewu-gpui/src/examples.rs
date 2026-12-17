//! Entry points the crate's examples and benchmarks drive, outside the product API.
use std::path::PathBuf;

use gpui_kit::{AnyView, AnyWindowHandle, App, Bounds, Entity, Pixels, Render, Window};

pub use crate::{panels::scatter_data_bounds, shell::application};
use crate::{preferences::Preferences, shell};

#[cfg(test)]
#[path = "examples_tests.rs"]
mod tests;

/// Install Gewu's actions and globals for an example: default preferences with the Inspector
/// hidden, recent documents kept in memory, and GPUI's portable dialogs and clipboard.
pub fn init(cx: &mut App) {
    shell::init_session(
        Preferences {
            show_inspector: false,
            ..Preferences::default()
        },
        cx,
    );
}

/// A document opened the way the app opens a file, to embed in an example's window.
pub struct Document(Entity<shell::document::Document>);

impl Document {
    /// Open a Gewu window with an example-specific host around the document. Requires [`init`].
    pub fn open_window<V: Render>(
        path: PathBuf,
        bounds: Option<Bounds<Pixels>>,
        cx: &mut App,
        host: impl FnOnce(Self, &mut Window, &mut App) -> Entity<V> + 'static,
    ) -> gpui_kit::Task<gpui_kit::Result<(AnyWindowHandle, Entity<V>)>> {
        shell::open_document(
            shell::canonical(path),
            true,
            bounds,
            cx,
            move |document, window, cx| host(Self(document), window, cx),
        )
    }

    pub fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    pub fn is_loaded(&self, cx: &App) -> bool {
        self.0.read(cx).table().is_some()
    }

    /// Put display row `row` at the top of the loaded table.
    pub fn scroll_to_row(&self, row: u64, cx: &mut App) {
        if let Some(table) = self.0.read(cx).table() {
            table.update(cx, |table, cx| {
                table.scroll_to_row(row);
                cx.notify();
            });
        }
    }
}
