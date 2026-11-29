//! The high-contrast light and dark themes: Default's rules with stronger steps.
use gpui_kit::base::ThemeAppearance;

use super::{
    super::{
        GewuPalette, Theme,
        color::{rgb, rgba},
    },
    neutral::{self, Base, Steps},
};

pub(crate) const LIGHT: Theme = Theme {
    id: "high-contrast-light",
    name: "High Contrast Light",
    appearance: ThemeAppearance::Light,
    palette: GewuPalette {
        focus_ring: rgb(0x00468c),
        chart_primary: rgb(0x005bbb),
        chart_primary_hover: rgb(0x003d81),
        ..neutral::light(
            Base {
                canvas: 0xffffff,
                surface: 0xf4f4f6,
                elevated: 0xffffff,
                foreground: 0x111113,
                muted_foreground: 0x38383c,
                accent: 0x005bbc,
                accent_hover: 0x004e9f,
                accent_ink: 0x005bbc,
                danger: 0x9d161c,
                find: 0xda9d19,
                find_border: 0x735000,
            },
            Steps {
                stripe: 0.06,
                backdrop: 0.32,
                border: 0.56,
                border_hover: 0.65,
                elevated_border: 0.68,
                grid: 0.33,
                segment_track: 0.14,
                fill: 0.11,
                fill_hover: 0.18,
                fill_pressed: 0.22,
                selection_active: 0.23,
                selection_inactive: 0.14,
                find: 0.33,
                find_current: 0.53,
                find_border: 1.,
                chart: 1.,
                chart_muted: 0.34,
                brush: 0.13,
                bar_track: 0.16,
            },
        )
    },
};

pub(crate) const DARK: Theme = Theme {
    id: "high-contrast-dark",
    name: "High Contrast Dark",
    appearance: ThemeAppearance::Dark,
    palette: GewuPalette {
        selection_active: rgba(0x3185ff, 0.28),
        focus_ring: rgb(0x8ac6ff),
        chart_primary: rgb(0x80bcff),
        chart_primary_hover: rgb(0xbaddff),
        brush_fill: rgba(0x3893ff, 0.16),
        ..neutral::dark(
            Base {
                canvas: 0x101012,
                surface: 0x19191c,
                elevated: 0x222226,
                foreground: 0xffffff,
                muted_foreground: 0xdfdfe4,
                accent: 0x0070d6,
                accent_hover: 0x0066c5,
                accent_ink: 0x0070d6,
                danger: 0xffaaa5,
                find: 0xe6ab3d,
                find_border: 0xffdd83,
            },
            Steps {
                stripe: 0.055,
                backdrop: 0.60,
                border: 0.55,
                border_hover: 0.65,
                elevated_border: 0.68,
                grid: 0.34,
                segment_track: 0.60,
                fill: 0.16,
                fill_hover: 0.22,
                fill_pressed: 0.26,
                selection_active: 0.28,
                selection_inactive: 0.14,
                find: 0.27,
                find_current: 0.41,
                find_border: 1.,
                chart: 1.,
                chart_muted: 0.37,
                brush: 0.16,
                bar_track: 0.18,
            },
            0.27,
        )
    },
};
