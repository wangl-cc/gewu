use gpui_kit::{Hsla, Rgba, white};

use super::{GewuPalette, Theme, ThemeAppearance, color, palettes};

fn luminance(color: Hsla) -> f32 {
    let channel = |x: f32| {
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    let Rgba { r, g, b, .. } = color.to_rgb();
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

fn contrast_ratio(ink: Hsla, on: Hsla) -> f32 {
    assert_eq!(on.a, 1.);
    let ink_lum = luminance(on.blend(ink));
    let on_lum = luminance(on);
    (ink_lum.max(on_lum) + 0.05) / (ink_lum.min(on_lum) + 0.05)
}

fn assert_contrast(ink: Hsla, on: Hsla, minimum: f32) {
    let ratio = contrast_ratio(ink, on);
    assert!(
        ratio >= minimum,
        "expected {minimum:.1}:1, got {ratio:.2}:1 for {ink:?} over {on:?}"
    );
}

#[test]
fn const_rgb_and_rgba_match_gpui() {
    for (hex, alpha) in [
        (0x000000, 0.25),
        (0xffffff, 1.0),
        (0x007aff, 0.75),
        (0xe5b84b, 0.48),
        (0x1e66f5, 1.0),
        (0x8caaee, 0.22),
        (0x8aadf4, 0.18),
        (0x89b4fa, 1.0),
        (0xf38ba8, 1.0),
    ] {
        let actual_rgba = color::rgba(hex, alpha);
        let expected_rgba: Hsla = gpui_kit::rgb(hex).alpha(alpha).into();
        let actual_rgb = color::rgb(hex);
        let expected_rgb: Hsla = gpui_kit::rgb(hex).into();
        for (actual, expected, kind) in [
            (actual_rgba, expected_rgba, "rgba"),
            (actual_rgb, expected_rgb, "rgb"),
        ] {
            assert!(
                (actual.h - expected.h).abs() < 1e-5,
                "{kind} hue for {hex:#x}"
            );
            assert!(
                (actual.s - expected.s).abs() < 1e-5,
                "{kind} saturation for {hex:#x}"
            );
            assert!(
                (actual.l - expected.l).abs() < 1e-5,
                "{kind} lightness for {hex:#x}"
            );
            assert!(
                (actual.a - expected.a).abs() < 1e-5,
                "{kind} alpha for {hex:#x}"
            );
        }
    }

    for (actual, expected) in [
        (
            color::mix_rgb(0x1e66f5, 0x4c4f69, 0.0),
            color::rgb(0x1e66f5),
        ),
        (
            color::mix_rgb(0x1e66f5, 0x4c4f69, 1.0),
            color::rgb(0x4c4f69),
        ),
    ] {
        assert!((actual.h - expected.h).abs() < 1e-5);
        assert!((actual.s - expected.s).abs() < 1e-5);
        assert!((actual.l - expected.l).abs() < 1e-5);
        assert!((actual.a - expected.a).abs() < 1e-5);
    }
    let mid = color::mix_rgb(0x000000, 0xffffff, 0.5).to_rgb();
    assert!((mid.r - 0.5).abs() < 1e-3);
    assert!((mid.g - 0.5).abs() < 1e-3);
    assert!((mid.b - 0.5).abs() < 1e-3);
}

#[test]
fn themes_classify_light_and_dark_with_unique_ids() {
    let mut ids = std::collections::HashSet::new();
    for theme in Theme::LIGHT {
        assert_eq!(theme.appearance, ThemeAppearance::Light);
        assert!(ids.insert(theme.id), "duplicate id {}", theme.id);
        assert!(!theme.name.is_empty());
    }
    for theme in Theme::DARK {
        assert_eq!(theme.appearance, ThemeAppearance::Dark);
        assert!(ids.insert(theme.id), "duplicate id {}", theme.id);
        assert!(!theme.name.is_empty());
    }
    for (theme, appearance) in [
        (&palettes::high_contrast::LIGHT, ThemeAppearance::Light),
        (&palettes::high_contrast::DARK, ThemeAppearance::Dark),
    ] {
        assert_eq!(theme.appearance, appearance);
        assert!(ids.insert(theme.id), "duplicate id {}", theme.id);
        assert!(!theme.name.is_empty());
    }
    assert_eq!(
        Theme::default_for(ThemeAppearance::Light),
        &palettes::default::LIGHT
    );
    assert_eq!(
        Theme::default_for(ThemeAppearance::Dark),
        &palettes::default::DARK
    );
    assert_eq!(
        Theme::high_contrast_for(ThemeAppearance::Light),
        &palettes::high_contrast::LIGHT
    );
    assert_eq!(
        Theme::high_contrast_for(ThemeAppearance::Dark),
        &palettes::high_contrast::DARK
    );
}

#[test]
fn default_solid_controls_pair_white_ink_with_opaque_fills() {
    for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        let p = &Theme::default_for(mode).palette;
        assert_eq!(p.accent_foreground, white());
        for fill in [p.accent, p.accent_hover, p.accent_pressed] {
            assert_eq!(fill.a, 1.);
        }
    }
}

#[test]
fn default_and_high_contrast_matches_keep_their_color_over_a_selection() {
    for appearance in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        for theme in [
            Theme::default_for(appearance),
            Theme::high_contrast_for(appearance),
        ] {
            let p = &theme.palette;
            for find in [p.find_span, p.find_span_current] {
                assert_eq!(p.canvas.blend(p.selection_active).blend(find), find);
                assert_contrast(p.foreground, find, 4.5);
            }
            // The current match stands out from the others as well as from the cells.
            assert_contrast(p.find_span, p.canvas, 1.1);
            assert_contrast(p.find_span_current, p.find_span, 1.2);
        }
    }
}

fn every_theme() -> impl Iterator<Item = &'static Theme> {
    [ThemeAppearance::Light, ThemeAppearance::Dark]
        .map(Theme::high_contrast_for)
        .into_iter()
        .chain(Theme::LIGHT.iter().copied())
        .chain(Theme::DARK.iter().copied())
}

#[test]
fn every_theme_presses_menu_rows_with_its_own_pressed_fill() {
    for theme in every_theme() {
        let p = &theme.palette;
        let expected = p.elevated.blend(p.fill_pressed).to_rgb();
        let actual = p.menu_pressed.to_rgb();
        assert_eq!(p.menu_pressed.a, 1., "{}", theme.id);
        for (a, b) in [
            (actual.r, expected.r),
            (actual.g, expected.g),
            (actual.b, expected.b),
        ] {
            assert!((a - b).abs() < 0.01, "{}", theme.id);
        }
        assert!(
            p.fill.a < p.fill_hover.a && p.fill_hover.a < p.fill_pressed.a,
            "{}",
            theme.id
        );
    }
}

#[test]
fn every_theme_keeps_marks_and_grid_lines_visible_on_its_surfaces() {
    for theme in every_theme() {
        let p = &theme.palette;
        for backing in [p.canvas, p.surface, p.elevated] {
            assert_contrast(p.accent_ink, backing, 3.);
            assert_contrast(p.grid, backing, 1.1);
        }
        for backing in [p.canvas, p.elevated] {
            assert_contrast(p.accent_ink, backing.blend(p.brush_fill), 3.);
            assert_contrast(p.chart_muted, backing, 1.4);
        }
        let selected = p.elevated.blend(p.chart_primary);
        let unselected = p.elevated.blend(p.chart_muted);
        assert_contrast(selected, unselected, 1.4);
        assert_ne!(p.chart_primary, p.chart_primary_hover, "{}", theme.id);
    }
}

#[test]
fn every_theme_fills_handles_apart_from_popovers_and_shows_their_grip() {
    for theme in every_theme() {
        let p = &theme.palette;
        assert_eq!(p.knob.a, 1., "{}", theme.id);
        if theme.id == "high-contrast-dark" {
            // Its bars nearly reach a lighter fill, so the handle stays close to the popover
            // and relies on its outline.
            assert_contrast(p.knob, p.elevated, 1.25);
            assert_contrast(p.knob, p.elevated.blend(p.chart_muted), 2.5);
            assert_contrast(p.accent_ink, p.knob, 4.5);
        } else if theme.appearance == ThemeAppearance::Dark {
            assert_contrast(p.knob, p.elevated, 1.5);
        }
        if theme.appearance == ThemeAppearance::Dark {
            assert!(luminance(p.knob) > luminance(p.elevated), "{}", theme.id);
        }
        assert_contrast(p.muted_foreground, p.knob, 2.4);
        assert_contrast(p.accent_ink, p.knob, 1.8);
    }
}

#[test]
fn every_theme_marks_focus_apart_from_surfaces_and_accent_fills() {
    for theme in every_theme() {
        let p = &theme.palette;
        for backing in [p.canvas, p.surface, p.elevated] {
            assert_contrast(p.focus_ring, backing, 3.);
            assert_contrast(p.accent_ring, backing, 1.4);
            assert_contrast(p.accent, backing.blend(p.accent_ring), 1.4);
        }
    }
}

#[test]
fn dark_surfaces_and_raised_controls_rise_above_their_backing() {
    let p = &Theme::default_for(ThemeAppearance::Dark).palette;
    assert!(luminance(p.elevated) > luminance(p.surface));
    assert!(luminance(p.surface) > luminance(p.canvas));
    let track = p.surface.blend(p.segment_track);
    assert!(luminance(track.blend(p.raised)) > luminance(track));
}

#[test]
fn catppuccin_flavors_keep_text_and_control_ink_legible() {
    for theme in [
        &palettes::catppuccin::LATTE,
        &palettes::catppuccin::FRAPPE,
        &palettes::catppuccin::MACCHIATO,
        &palettes::catppuccin::MOCHA,
    ] {
        let p = &theme.palette;
        for backing in [p.canvas, p.surface, p.elevated] {
            assert_contrast(p.foreground, backing, 4.5);
            for button in [p.fill, p.fill_hover, p.fill_pressed] {
                assert_contrast(p.foreground, backing.blend(button), 4.5);
            }
        }
        for backing in [
            p.raised,
            p.surface.blend(p.segment_track).blend(p.raised),
            p.canvas.blend(p.selection_active),
            p.canvas.blend(p.selection_inactive),
            p.canvas.blend(p.find_span),
            p.canvas.blend(p.find_span_current),
        ] {
            assert_contrast(p.foreground, backing, 4.5);
        }
        for backing in [p.canvas, p.surface] {
            assert_contrast(p.muted_foreground, backing, 4.0);
        }
        for fill in [p.accent, p.accent_hover, p.accent_pressed] {
            assert_contrast(p.accent_foreground, fill, 4.5);
        }
    }
    assert_ne!(palettes::catppuccin::LATTE.palette.elevated, white());
}

#[test]
fn high_contrast_text_and_control_ink_remain_legible_in_painted_states() {
    for appearance in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        let p = &Theme::high_contrast_for(appearance).palette;
        for backing in [p.canvas, p.surface, p.elevated] {
            for ink in [p.foreground, p.muted_foreground, p.danger_text] {
                assert_contrast(ink, backing, 4.5);
            }
            let track = backing.blend(p.segment_track);
            for substrate in [
                track,
                track.blend(p.raised),
                backing.blend(p.fill),
                backing.blend(p.fill_hover),
                backing.blend(p.fill_pressed),
            ] {
                assert_contrast(p.foreground, substrate, 4.5);
            }
            for backing in [backing, backing.blend(p.stripe)] {
                for selection in [
                    backing,
                    backing.blend(p.selection_active),
                    backing.blend(p.selection_inactive),
                ] {
                    assert_contrast(p.foreground, selection, 4.5);
                    assert_contrast(p.muted_foreground, selection, 4.5);
                    for find in [p.find_span, p.find_span_current] {
                        assert_contrast(p.foreground, selection.blend(find), 4.5);
                    }
                }
            }
        }
        assert_contrast(p.foreground, p.menu_pressed, 4.5);
        assert_contrast(p.muted_foreground, p.surface.blend(p.fill), 4.5);
        for fill in [p.accent, p.accent_hover, p.accent_pressed] {
            assert_contrast(p.accent_foreground, fill, 4.5);
        }
    }
}

#[test]
fn changing_contrast_and_theme_preference_restyles_an_open_window() {
    use gpui_kit::{AppContext, TestAppContext};

    use crate::{
        platform,
        preferences::{HighContrast, Preferences},
        theme::VisualCues,
    };
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let window = app.add_empty_window();
    window.update(|w, cx| {
        let _owner = cx.new(|cx| platform::follow_appearance(w, cx));
        let appearance = gpui_kit::base::Theme::global(cx).appearance;
        for (choice, expected) in [
            (
                HighContrast::On,
                Theme::high_contrast_for(appearance).palette,
            ),
            (HighContrast::Off, Theme::default_for(appearance).palette),
        ] {
            Preferences::update(cx, |prefs| prefs.high_contrast = choice);
            assert_eq!(GewuPalette::get(cx), expected);
            assert_eq!(
                gpui_kit::base::Theme::global(cx).tokens.colors.primary,
                expected.accent
            );
            assert_eq!(
                gpui_kit::component::Theme::global(cx).popover,
                expected.elevated
            );
            if choice == HighContrast::On {
                assert_eq!(VisualCues::get(cx), VisualCues::for_enhancement(true));
            }
        }

        let target = match appearance {
            ThemeAppearance::Light => &palettes::catppuccin::LATTE,
            ThemeAppearance::Dark => &palettes::catppuccin::MOCHA,
        };
        Preferences::update(cx, |prefs| match appearance {
            ThemeAppearance::Light => prefs.light_theme = target,
            ThemeAppearance::Dark => prefs.dark_theme = target,
        });
        assert_eq!(GewuPalette::get(cx), target.palette);
        assert_eq!(
            gpui_kit::base::Theme::global(cx).tokens.colors.background,
            target.palette.canvas
        );
    });
    app.quit();
}
