//! The Default light and dark themes: a fixed accent over AppKit-like neutrals.
use gpui_kit::base::ThemeAppearance;

use super::{
    super::{GewuPalette, Theme, color::rgba},
    neutral::{self, Base, Steps},
};

pub(crate) const LIGHT: Theme = Theme {
    id: "default-light",
    name: "Default Light",
    appearance: ThemeAppearance::Light,
    palette: GewuPalette {
        // A step lighter than black layered over the canvas, so it stays apart from a stripe.
        selection_inactive: rgba(0xdcdcdc, 0.55),
        ..neutral::light(
            Base {
                canvas: 0xffffff,
                surface: 0xf6f6f6,
                elevated: 0xffffff,
                foreground: 0x262626,
                muted_foreground: 0x68686d,
                accent: 0x007aff,
                accent_hover: 0x006ce6,
                accent_ink: 0x007aff,
                danger: 0xc92a2a,
                find: 0xe5b84b,
                find_border: 0xc48f00,
            },
            Steps {
                stripe: 0.035,
                backdrop: 0.24,
                border: 0.11,
                border_hover: 0.20,
                elevated_border: 0.12,
                grid: 0.07,
                segment_track: 0.06,
                raised: 1.,
                knob: 1.,
                fill: 0.06,
                fill_hover: 0.10,
                fill_pressed: 0.14,
                selection_active: 0.16,
                selection_inactive: 0.10,
                accent_ring: 0.5,
                find: 0.28,
                find_current: 0.48,
                find_border: 0.78,
                chart: 0.75,
                chart_muted: 0.20,
                brush: 0.14,
                bar_track: 0.07,
            },
        )
    },
};

pub(crate) const DARK: Theme = Theme {
    id: "default-dark",
    name: "Default Dark",
    appearance: ThemeAppearance::Dark,
    palette: neutral::dark(
        Base {
            canvas: 0x1e1e1e,
            surface: 0x252527,
            elevated: 0x2c2c2e,
            foreground: 0xe5e5e7,
            muted_foreground: 0x98989d,
            accent: 0x0a84ff,
            accent_hover: 0x2693ff,
            accent_ink: 0x0a84ff,
            danger: 0xff6961,
            find: 0xe5b84b,
            find_border: 0xf0c24b,
        },
        Steps {
            stripe: 0.04,
            backdrop: 0.46,
            border: 0.12,
            border_hover: 0.22,
            elevated_border: 0.13,
            grid: 0.07,
            segment_track: 0.28,
            raised: 0.16,
            knob: 0.16,
            fill: 0.11,
            fill_hover: 0.16,
            fill_pressed: 0.20,
            selection_active: 0.22,
            selection_inactive: 0.10,
            accent_ring: 0.5,
            find: 0.26,
            find_current: 0.44,
            find_border: 0.78,
            chart: 0.82,
            chart_muted: 0.22,
            brush: 0.18,
            bar_track: 0.10,
        },
    ),
};
