//! Drive real document windows from the capture tool and UI benchmarks.

use std::{path::PathBuf, sync::Arc};

use gpui_kit::{
    Action, AnyView, AnyWindowHandle, App, AssetSource, Bounds, Entity, Pixels, Point, Render,
    Size, Window, base::ThemeAppearance,
};

use crate::{
    actions, platform, preferences, shell,
    theme::{GewuPalette, Theme},
};
pub use crate::{panels::scatter_data_bounds, shell::application};

fn all_themes() -> impl Iterator<Item = &'static Theme> {
    Theme::LIGHT
        .iter()
        .copied()
        .chain(Theme::DARK.iter().copied())
        .chain([
            Theme::high_contrast_for(ThemeAppearance::Light),
            Theme::high_contrast_for(ThemeAppearance::Dark),
        ])
}

/// Returns all built-in theme identifiers supported by [`select_theme`].
pub fn theme_ids() -> Vec<&'static str> {
    all_themes().map(|theme| theme.id).collect()
}

/// Returns the [`ThemeAppearance`] of built-in theme `id`, if known.
pub fn theme_appearance(id: &str) -> Option<ThemeAppearance> {
    all_themes()
        .find(|theme| theme.id == id)
        .map(|theme| theme.appearance)
}

/// Selects built-in theme `id` in preferences, installs its palette, and refreshes windows.
pub fn select_theme(id: &str, cx: &mut App) -> bool {
    let Some(theme) = all_themes().find(|theme| theme.id == id) else {
        return false;
    };
    if theme == Theme::high_contrast_for(theme.appearance) {
        preferences::Preferences::update(cx, |p| p.high_contrast = preferences::HighContrast::On);
    } else {
        preferences::Preferences::update(cx, |p| {
            p.high_contrast = preferences::HighContrast::Off;
            match theme.appearance {
                ThemeAppearance::Light => p.light_theme = theme,
                ThemeAppearance::Dark => p.dark_theme = theme,
            }
        });
    }
    platform::install_theme(theme.appearance, cx);
    cx.refresh_windows();
    true
}

/// Returns the identifier of the currently installed theme palette, if it matches a built-in one.
pub fn installed_theme_id(cx: &App) -> Option<&'static str> {
    let appearance = gpui_kit::base::Theme::global(cx).appearance;
    let installed = GewuPalette::get(cx);
    all_themes()
        .find(|theme| theme.appearance == appearance && theme.palette == installed)
        .map(|theme| theme.id)
}

#[cfg(test)]
#[path = "dev_tests.rs"]
mod tests;

/// A document window with in-memory preferences and portable platform services.
pub struct DocumentSession {
    pub window: AnyWindowHandle,
    document: Entity<shell::document::Document>,
}

/// Returns Gewu's bundled asset source for headless screenshot rendering.
pub fn assets() -> Arc<dyn AssetSource> {
    Arc::new(crate::ui::assets::AppAssets)
}

/// Initializes Gewu globals/actions in an isolated session and opens `path` in a window.
pub fn open_document(
    path: PathBuf,
    window_size: Option<Size<Pixels>>,
    cx: &mut App,
) -> impl Future<Output = gpui_kit::Result<DocumentSession>> + use<> {
    shell::init_session(preferences::Preferences::default(), cx);
    let opening = shell::open_document_with_size(path, window_size, cx);
    async move {
        let (window, document) = opening.await?;
        Ok(DocumentSession { window, document })
    }
}

/// Opens (or focuses) the Settings window.
pub fn open_settings(cx: &mut App) {
    preferences::open(cx);
}

/// Installs the palette for `appearance` and current contrast preference and refreshes windows.
pub fn set_appearance(appearance: ThemeAppearance, cx: &mut App) {
    platform::install_theme(appearance, cx);
    cx.refresh_windows();
}

impl DocumentSession {
    /// Wrap a document in a custom host to measure painting at a fixed grid size.
    pub fn open_hosted<V: Render>(
        path: PathBuf,
        bounds: Option<Bounds<Pixels>>,
        cx: &mut App,
        host: impl FnOnce(Self, &mut Window, &mut App) -> Entity<V> + 'static,
    ) -> gpui_kit::Task<gpui_kit::Result<(AnyWindowHandle, Entity<V>)>> {
        shell::init_session(
            preferences::Preferences {
                show_inspector: false,
                ..Default::default()
            },
            cx,
        );
        shell::open_document(
            shell::canonical(path),
            true,
            bounds,
            cx,
            move |document, window, cx| {
                host(
                    Self {
                        window: window.window_handle(),
                        document,
                    },
                    window,
                    cx,
                )
            },
        )
    }

    pub fn view(&self) -> AnyView {
        self.document.clone().into()
    }

    fn table<'a>(&self, cx: &'a App) -> Option<&'a crate::table::TableView> {
        Some(self.document.read(cx).table()?.read(cx))
    }

    /// Only returns the current order after its first paint. Holding it keeps the dataset alive.
    pub fn painted_rows(&self, cx: &App) -> Option<Arc<gewu_core::OrderedView>> {
        self.table(cx)?.painted_rows().cloned()
    }

    pub fn scroll_to_row(&self, row: u64, cx: &mut App) {
        if let Some(table) = self.document.read(cx).table() {
            table.update(cx, |table, cx| {
                table.scroll_to_row(row);
                cx.notify();
            });
        }
    }

    pub fn cell_point(&self, column: &str, row: u64, cx: &App) -> Option<Point<Pixels>> {
        self.table(cx)?.capture_cell_point(column, row)
    }

    pub fn header_bounds(&self, column: &str, cx: &App) -> Option<Bounds<Pixels>> {
        self.table(cx)?.capture_header_bounds(column)
    }

    pub fn table_dimensions(&self, cx: &App) -> Option<(u64, usize)> {
        Some(self.table(cx)?.capture_dimensions())
    }
}

/// Dispatches one of the named document actions supported by automated capture scenes.
pub fn dispatch_action(name: &str, window: &mut Window, cx: &mut App) -> bool {
    let action: Box<dyn Action> = match name {
        "columns" => Box::new(actions::ManageColumns),
        "sort" => Box::new(actions::EditSort),
        "filter" => Box::new(actions::EditFilter),
        "chart" => Box::new(actions::ShowChartInspector),
        "analyze" => Box::new(actions::AnalyzeSelectedColumn),
        _ => return false,
    };
    window.dispatch_action(action, cx);
    true
}
