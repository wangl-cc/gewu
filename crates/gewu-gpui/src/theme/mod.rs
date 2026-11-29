//! Compile-time color palettes and Light/Dark theme projection onto GPUI controls.
use gpui_kit::{
    base::{ColorTokens, ThemeAppearance},
    *,
};

mod color;
pub(crate) mod metrics;
pub(crate) mod palettes;

pub(crate) const DISABLED_OPACITY: f32 = 0.45;
/// The line that marks keyboard focus.
const FOCUS_WIDTH: Pixels = px(2.);

pub(crate) fn tabular_digits() -> FontFeatures {
    static DIGITS: std::sync::LazyLock<FontFeatures> =
        std::sync::LazyLock::new(|| FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])));
    DIGITS.clone()
}

fn inset_line(width: Pixels, color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(0.), color)
        .spread_radius(width)
        .inset()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ElevatedShadow {
    Soft,
    Deep,
}

/// The colors components draw with. Themes derive them from a few base colors when they are
/// built, so components never blend or adjust them.
///
/// An *overlay* is translucent and layers over whatever is below it. Every other color is final.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GewuPalette {
    pub canvas: Hsla,
    /// Overlay on alternate rows.
    pub stripe: Hsla,
    pub surface: Hsla,
    pub elevated: Hsla,
    /// Overlay of a control standing out of its track, adapting to what it sits on.
    pub raised: Hsla,
    /// Fill of a draggable handle. Final, so nothing the handle covers shows through, and one
    /// step above popovers in dark themes.
    pub knob: Hsla,
    /// Overlay behind a modal dialog.
    pub backdrop: Hsla,
    /// Overlay of control borders and separators.
    pub border: Hsla,
    /// Overlay of a hovered field's border.
    pub border_hover: Hsla,
    /// Overlay around popovers and menus.
    pub elevated_border: Hsla,
    /// Overlay of table and chart lines.
    pub grid: Hsla,
    pub foreground: Hsla,
    pub muted_foreground: Hsla,
    /// Overlay under segmented controls.
    pub segment_track: Hsla,
    /// Overlay of unaccented controls and selected headers.
    pub fill: Hsla,
    /// Overlay of hovered controls and rows.
    pub fill_hover: Hsla,
    /// Overlay of pressed controls.
    pub fill_pressed: Hsla,
    /// A pressed menu row. Final, because the toolkit already paints hover on its parent.
    pub menu_pressed: Hsla,
    /// Fill of accented controls, under `accent_foreground`.
    pub accent: Hsla,
    pub accent_foreground: Hsla,
    pub accent_hover: Hsla,
    pub accent_pressed: Hsla,
    /// Accented lines, icons and marks.
    pub accent_ink: Hsla,
    /// Overlay on selected cells of the active window.
    pub selection_active: Hsla,
    /// Overlay on selected cells of an inactive window.
    pub selection_inactive: Hsla,
    pub focus_ring: Hsla,
    /// Overlay on matching text.
    pub find_span: Hsla,
    /// Overlay on the current match's text.
    pub find_span_current: Hsla,
    /// Overlay outlining the current match.
    pub find_current_border: Hsla,
    pub danger_text: Hsla,
    /// Overlay of chart marks.
    pub chart_primary: Hsla,
    pub chart_primary_hover: Hsla,
    /// Overlay of chart marks outside the selection.
    pub chart_muted: Hsla,
    /// Overlay on a brushed range.
    pub brush_fill: Hsla,
    /// Overlay under proportion bars.
    pub bar_track: Hsla,
    /// Overlay of scrollbar thumbs.
    pub scrollbar: Hsla,
    /// Overlay of the scrollbar thumb in use.
    pub scrollbar_active: Hsla,
    pub shadow: Hsla,
    pub elevated_shadow: ElevatedShadow,
}

impl Global for GewuPalette {}

/// Named color theme classified under [`ThemeAppearance::Light`] or [`ThemeAppearance::Dark`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub appearance: ThemeAppearance,
    pub palette: GewuPalette,
}

impl Theme {
    pub const DARK: &'static [&'static Self] = palettes::DARK;
    pub const LIGHT: &'static [&'static Self] = palettes::LIGHT;

    pub const fn default_for(appearance: ThemeAppearance) -> &'static Self {
        palettes::default_for(appearance)
    }

    pub const fn high_contrast_for(appearance: ThemeAppearance) -> &'static Self {
        palettes::high_contrast_for(appearance)
    }

    pub fn install(&self, cx: &mut App) {
        self.palette.install(self.appearance, cx);
    }
}

/// State geometry also responds to Differentiate Without Color when the palette stays Default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VisualCues {
    pub cell_outline: Pixels,
    pub find_outline: Pixels,
    pub brush_outline: Pixels,
    pub unselected_bin_outline: Pixels,
}

impl Global for VisualCues {}

impl VisualCues {
    pub fn for_enhancement(enhanced: bool) -> Self {
        let (cell, find, brush, bin) = if enhanced {
            (2.5, 2.5, 2., 1.)
        } else {
            (1.5, 1.5, 1., 0.)
        };
        Self {
            cell_outline: px(cell),
            find_outline: px(find),
            brush_outline: px(brush),
            unselected_bin_outline: px(bin),
        }
    }

    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>()
            .copied()
            .unwrap_or_else(|| Self::for_enhancement(false))
    }
}

impl GewuPalette {
    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>()
            .copied()
            .unwrap_or_else(|| Theme::default_for(base::Theme::global(cx).appearance).palette)
    }

    /// A line along a focused control's edge, inside its bounds.
    pub fn focus_shadows(self) -> Vec<BoxShadow> {
        vec![inset_line(FOCUS_WIDTH, self.focus_ring)]
    }

    /// The same over an accent fill, which the ring would disappear into: the fill's own edge,
    /// set off by a thin line of its ink.
    pub fn accent_focus_shadows(self) -> Vec<BoxShadow> {
        vec![
            inset_line(FOCUS_WIDTH + px(1.), self.accent_foreground),
            inset_line(FOCUS_WIDTH, self.accent),
        ]
    }

    /// Under a control standing on its track or line.
    pub fn control_shadows(self) -> Vec<BoxShadow> {
        vec![self.shadow_at(1., 2., 0., 0.05)]
    }

    /// Under such a control while it is hovered or dragged.
    pub fn lifted_shadows(self) -> Vec<BoxShadow> {
        vec![
            self.shadow_at(1., 3., 0., 0.1),
            self.shadow_at(1., 2., -1., 0.1),
        ]
    }

    fn shadow_at(self, y: f32, blur: f32, spread: f32, alpha: f32) -> BoxShadow {
        BoxShadow::new(px(0.), px(y), self.shadow.alpha(alpha))
            .blur_radius(px(blur))
            .spread_radius(px(spread))
    }

    pub fn elevated_shadows(self) -> Vec<BoxShadow> {
        let shadow = |y, blur, alpha| self.shadow_at(y, blur, 0., alpha);
        match self.elevated_shadow {
            ElevatedShadow::Soft => vec![shadow(4., 16., 0.12), shadow(1., 3., 0.06)],
            ElevatedShadow::Deep => vec![shadow(6., 20., 0.36)],
        }
    }

    fn base_colors(self) -> ColorTokens {
        let mut c = ColorTokens::default();
        c.background = self.canvas;
        c.surface = self.surface;
        c.surface_foreground = self.foreground;
        c.foreground = self.foreground;
        c.muted = self.segment_track;
        c.muted_foreground = self.muted_foreground;
        c.accent = self.fill_hover;
        c.accent_foreground = self.foreground;
        c.primary = self.accent;
        c.primary_foreground = self.accent_foreground;
        c.secondary = self.fill;
        c.secondary_foreground = self.foreground;
        c.border = self.border;
        c.input = self.border;
        c.ring = self.focus_ring;
        c.selection = self.selection_active;
        c
    }

    pub fn install(self, appearance: ThemeAppearance, cx: &mut App) {
        use gpui_kit::component::{Theme, ThemeMode};
        let mode = match appearance {
            ThemeAppearance::Light => ThemeMode::Light,
            ThemeAppearance::Dark => ThemeMode::Dark,
        };
        if Theme::global(cx).mode != mode {
            Theme::change(mode, None, cx);
        }
        let base_colors = self.base_colors();
        if cx.try_global::<Self>() == Some(&self)
            && base::Theme::global(cx).tokens.colors == base_colors
        {
            return;
        }
        Theme::update(cx, |c| {
            c.background = self.canvas;
            c.foreground = self.foreground;
            c.muted = self.segment_track;
            c.muted_foreground = self.muted_foreground;
            c.popover = self.elevated;
            c.popover_foreground = self.foreground;
            c.colors.list = self.elevated;
            c.list_hover = self.fill_hover;
            c.list_active = self.fill_hover;
            c.accent = self.fill_hover;
            c.accent_foreground = self.foreground;
            c.primary = self.accent;
            c.primary_foreground = self.accent_foreground;
            c.primary_hover = self.accent_hover;
            c.primary_active = self.accent_pressed;
            c.secondary = self.fill;
            c.secondary_foreground = self.foreground;
            c.secondary_hover = self.fill_hover;
            c.border = self.border;
            c.input = self.border;
            c.ring = self.focus_ring;
            c.selection = self.selection_active;
            c.button_primary = self.accent;
            c.button_primary_hover = self.accent_hover;
            c.button_primary_active = self.accent_pressed;
            c.button_primary_foreground = self.accent_foreground;
            c.button_secondary = self.fill;
            c.button_secondary_hover = self.fill_hover;
            c.button_secondary_foreground = self.foreground;
            c.button_secondary_active = self.fill_pressed;
            c.radius = metrics::CONTROL_RADIUS;
            c.radius_lg = metrics::CONTAINER_RADIUS;
        });
        let base = base::Theme::global_mut(cx);
        base.appearance = appearance;
        base.tokens.colors = base_colors;
        base.tokens.radius.lg = metrics::CONTAINER_RADIUS;
        base.tokens.shadow.md = self.elevated_shadows();
        cx.set_global(self);
        cx.refresh_windows();
    }
}

#[cfg(test)]
mod tests;
