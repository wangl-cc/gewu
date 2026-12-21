//! Command buttons, disclosure controls and toggles.
use gpui_kit::{base, prelude::FluentBuilder, *};

use super::{
    Button, ChevronDirection, Toggle, chevron, focus::Ringed, sliders_icon, style::RoleStyles,
};

#[derive(Clone, Copy)]
pub(crate) enum ButtonTone {
    Primary,
    Secondary,
    Ghost,
}

enum ButtonSize {
    Regular,
    Compact,
    Status,
}

fn button_chrome(
    id: impl Into<ElementId>,
    tone: ButtonTone,
    active: bool,
    disabled: bool,
    cx: &App,
) -> Button {
    let colors = crate::theme::GewuPalette::get(cx);
    let (fill, ink, hover, pressed) = match tone {
        ButtonTone::Primary => (
            Some(colors.accent),
            colors.accent_foreground,
            colors.accent_hover,
            colors.accent_pressed,
        ),
        ButtonTone::Secondary => (
            Some(if active {
                colors.fill_hover
            } else {
                colors.fill
            }),
            colors.foreground,
            colors.fill_hover,
            colors.fill_pressed,
        ),
        ButtonTone::Ghost => (
            active.then_some(colors.fill),
            colors.foreground,
            colors.fill_hover,
            colors.fill_pressed,
        ),
    };
    let id = id.into();
    let control = base::Button::new(id.clone())
        .styles(|styles| {
            styles.disabled(|style| {
                style
                    .opacity(crate::theme::DISABLED_OPACITY)
                    .cursor_default()
            })
        })
        .disabled(disabled)
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .when_some(fill, |button, bg| button.bg(bg))
        .text_color(ink)
        .when(!disabled, |button| {
            button
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(pressed))
        });
    Ringed::new(id, control).over_accent(matches!(tone, ButtonTone::Primary))
}

fn labeled_button(
    id: impl Into<ElementId>,
    label: SharedString,
    tone: ButtonTone,
    size: ButtonSize,
    active: bool,
    disabled: bool,
    cx: &App,
) -> Button {
    let control = button_chrome(id, tone, active, disabled, cx)
        .accessibility_label(label.clone())
        .whitespace_nowrap();
    let control = match size {
        ButtonSize::Regular => control.h_control().px_2().rounded_control().text_body(),
        ButtonSize::Compact => control
            .h_compact()
            .px_2()
            .rounded_compact()
            .text_secondary()
            .font_weight(FontWeight::MEDIUM),
        ButtonSize::Status => control
            .h_status()
            .px_1p5()
            .rounded_small()
            .text_secondary()
            .font_features(crate::theme::tabular_digits()),
    };
    control.child(label)
}

pub(crate) fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    accented: bool,
    cx: &App,
) -> Button {
    let tone = if accented {
        ButtonTone::Primary
    } else {
        ButtonTone::Secondary
    };
    labeled_button(
        id,
        label.into(),
        tone,
        ButtonSize::Regular,
        false,
        false,
        cx,
    )
}

/// A button that is only its label until the pointer is over it, for a container's secondary
/// command beside its buttons.
pub(crate) fn text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    labeled_button(
        id,
        label.into(),
        ButtonTone::Ghost,
        ButtonSize::Regular,
        false,
        false,
        cx,
    )
}

pub(crate) fn compact_button(
    id: impl Into<ElementId>,
    label: &'static str,
    tone: ButtonTone,
    disabled: bool,
    cx: &App,
) -> Button {
    labeled_button(
        id,
        label.into(),
        tone,
        ButtonSize::Compact,
        false,
        disabled,
        cx,
    )
}

pub(crate) fn status_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    labeled_button(
        id,
        label.into(),
        ButtonTone::Secondary,
        ButtonSize::Status,
        false,
        false,
        cx,
    )
}

/// Status text that opens a popover. It carries a fill only under the pointer or while open.
pub(crate) fn status_trigger(
    id: impl Into<ElementId>,
    mark: impl IntoElement,
    label: impl Into<SharedString>,
    open: bool,
    cx: &App,
) -> Button {
    let label = label.into();
    ghost_button(id, label.clone(), open, false, cx)
        .aria_expanded(open)
        .h_status()
        .px_1p5()
        .gap_1()
        .rounded_small()
        .whitespace_nowrap()
        .text_secondary()
        .text_color(crate::theme::GewuPalette::get(cx).muted_foreground)
        .child(mark)
        .child(label)
}

pub(crate) fn ghost_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    disabled: bool,
    cx: &App,
) -> Button {
    button_chrome(id, ButtonTone::Ghost, active, disabled, cx).accessibility_label(label.into())
}

pub(crate) fn options_trigger(id: &'static str, active: bool, expanded: bool, cx: &App) -> Button {
    let colors = crate::theme::GewuPalette::get(cx);
    ghost_button(id, "Display options", expanded, false, cx)
        .aria_expanded(expanded)
        .size_compact()
        .rounded_compact()
        .child(sliders_icon(if active || expanded {
            colors.accent_ink
        } else {
            colors.muted_foreground
        }))
}

pub(crate) fn disclosure(
    id: impl Into<ElementId>,
    label: &'static str,
    expanded: bool,
    cx: &App,
) -> Button {
    let colors = crate::theme::GewuPalette::get(cx);
    let direction = if expanded {
        ChevronDirection::Down
    } else {
        ChevronDirection::Right
    };
    let id = id.into();
    Ringed::new(id.clone(), base::Button::new(id))
        .reaching(size(px(4.), px(4.)))
        .accessibility_label(label)
        .aria_expanded(expanded)
        .rounded_small()
        .flex()
        .items_center()
        .justify_start()
        .gap_1()
        .text_secondary()
        .text_color(colors.muted_foreground)
        .cursor_pointer()
        .child(chevron(direction, colors.muted_foreground))
        .child(label)
}

/// A text button that stays pressed while its setting is on.
pub(crate) fn toggle_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    pressed: bool,
    disabled: bool,
    cx: &App,
) -> Toggle {
    let colors = crate::theme::GewuPalette::get(cx);
    let (fill, ink, hover, active) = if pressed {
        (
            colors.accent,
            colors.accent_foreground,
            colors.accent_hover,
            colors.accent_pressed,
        )
    } else {
        (
            colors.fill,
            colors.foreground,
            colors.fill_hover,
            colors.fill_pressed,
        )
    };
    let id = id.into();
    let control = base::Toggle::new(id.clone())
        .pressed(pressed)
        .disabled(disabled)
        .styles(|styles| {
            styles.disabled(|style| {
                style
                    .opacity(crate::theme::DISABLED_OPACITY)
                    .cursor_default()
            })
        })
        .flex_none()
        .h_control()
        .px_2()
        .rounded_control()
        .text_body()
        // One weight for both states. A bolder label would widen the button and move its neighbors.
        .font_weight(FontWeight::MEDIUM)
        .bg(fill)
        .text_color(ink)
        .when(!disabled, |toggle| {
            toggle
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(active))
        })
        .child(label.into());
    Ringed::new(id, control).over_accent(pressed)
}
