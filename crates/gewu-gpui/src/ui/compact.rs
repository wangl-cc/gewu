//! The parts of small popovers: menu-height rows, icons and icon buttons.
use gpui_kit::{assets::IconName, base, component::Icon, *};

use crate::ui::style::RoleStyles;

pub(crate) fn icon(name: IconName, cx: &App) -> Icon {
    Icon::new(name)
        .size(px(14.))
        .text_color(crate::theme::GewuPalette::get(cx).muted_foreground)
}

/// A row that performs an action, filling the popover's width.
pub(crate) fn row_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
) -> base::Button {
    super::ghost_button(id, label, false, false, cx)
        .justify_start()
        .h_menu_row()
        .px_2()
        .gap_2()
        .rounded_control()
}

pub(crate) fn icon_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    name: IconName,
    cx: &App,
) -> base::Button {
    let label = label.into();
    super::ghost_button(id, label.clone(), false, false, cx)
        .tooltip(super::tooltip(label))
        .size_compact()
        .rounded_compact()
        .child(icon(name, cx))
}

/// Separates a popover's rows from the actions on all of them.
pub(crate) fn separator(window: &Window, cx: &App) -> Div {
    div()
        .flex_none()
        .my_1()
        .mx_2()
        .h(px(1. / window.scale_factor()))
        .bg(crate::theme::GewuPalette::get(cx).border)
}
