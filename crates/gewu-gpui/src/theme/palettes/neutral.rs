//! Derives a palette from a few base colors by layering black or white over them, as Default
//! and High Contrast do.
use super::super::{
    ElevatedShadow, GewuPalette,
    color::{black, black_alpha, mix_rgb, rgb, rgba, white, white_alpha},
};

/// The colors a theme chooses.
#[derive(Clone, Copy)]
pub(super) struct Base {
    pub canvas: u32,
    pub surface: u32,
    pub elevated: u32,
    pub foreground: u32,
    pub muted_foreground: u32,
    /// Fills under white text.
    pub accent: u32,
    pub accent_hover: u32,
    /// Lines, marks and charts, which need to stand out from the surfaces instead.
    pub accent_ink: u32,
    pub danger: u32,
    /// Behind every match. Opaque, since layering yellow over a blue selection turns it gray.
    pub find: u32,
    pub find_current: u32,
    /// Outlines the current match, so it contrasts with the canvas more than its fill does.
    pub find_border: u32,
}

/// How strongly the neutral and accent colors are layered, from 0 to 1.
#[derive(Clone, Copy)]
pub(super) struct Steps {
    pub stripe: f32,
    pub backdrop: f32,
    pub border: f32,
    pub border_hover: f32,
    pub elevated_border: f32,
    pub grid: f32,
    pub segment_track: f32,
    /// The white layered over whatever a raised control sits on.
    pub raised: f32,
    /// The white mixed into `elevated` for a handle.
    pub knob: f32,
    pub fill: f32,
    pub fill_hover: f32,
    pub fill_pressed: f32,
    pub selection_active: f32,
    pub selection_inactive: f32,
    pub accent_ring: f32,
    pub find_border: f32,
    pub chart: f32,
    pub chart_muted: f32,
    pub brush: f32,
    pub bar_track: f32,
}

pub(super) const fn light(base: Base, steps: Steps) -> GewuPalette {
    GewuPalette {
        elevated_shadow: ElevatedShadow::Soft,
        ..layered(base, steps, 0x000000)
    }
}

pub(super) const fn dark(base: Base, steps: Steps) -> GewuPalette {
    GewuPalette {
        elevated_shadow: ElevatedShadow::Deep,
        ..layered(base, steps, 0xffffff)
    }
}

const fn layered(base: Base, steps: Steps, neutral: u32) -> GewuPalette {
    GewuPalette {
        canvas: rgb(base.canvas),
        stripe: rgba(neutral, steps.stripe),
        surface: rgb(base.surface),
        elevated: rgb(base.elevated),
        raised: white_alpha(steps.raised),
        knob: mix_rgb(base.elevated, 0xffffff, steps.knob),
        backdrop: black_alpha(steps.backdrop),
        border: rgba(neutral, steps.border),
        border_hover: rgba(neutral, steps.border_hover),
        elevated_border: rgba(neutral, steps.elevated_border),
        grid: rgba(neutral, steps.grid),
        foreground: rgb(base.foreground),
        muted_foreground: rgb(base.muted_foreground),
        segment_track: black_alpha(steps.segment_track),
        fill: rgba(neutral, steps.fill),
        fill_hover: rgba(neutral, steps.fill_hover),
        fill_pressed: rgba(neutral, steps.fill_pressed),
        menu_pressed: mix_rgb(base.elevated, neutral, steps.fill_pressed),
        accent: rgb(base.accent),
        accent_foreground: white(),
        accent_hover: rgb(base.accent_hover),
        accent_pressed: mix_rgb(base.accent, 0x000000, 0.12),
        accent_ink: rgb(base.accent_ink),
        selection_active: rgba(base.accent_ink, steps.selection_active),
        selection_inactive: rgba(neutral, steps.selection_inactive),
        focus_ring: rgb(base.accent_ink),
        accent_ring: rgba(base.accent_ink, steps.accent_ring),
        find_span: rgb(base.find),
        find_span_current: rgb(base.find_current),
        find_current_border: rgba(base.find_border, steps.find_border),
        danger_text: rgb(base.danger),
        chart_primary: rgba(base.accent_ink, steps.chart),
        chart_primary_hover: rgb(base.accent_ink),
        chart_muted: rgba(neutral, steps.chart_muted),
        brush_fill: rgba(base.accent_ink, steps.brush),
        bar_track: rgba(neutral, steps.bar_track),
        scrollbar: rgba(base.muted_foreground, 0.55),
        scrollbar_active: rgba(base.muted_foreground, 0.8),
        shadow: black(),
        elevated_shadow: ElevatedShadow::Soft,
    }
}
