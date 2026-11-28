//! Small popovers that act at once: sized to their content, with menu-height rows and no title
//! or confirming button.
use gpui_kit::{
    assets::IconName,
    base::{self, ObservedElement, TestSupportExt},
    component::Icon,
    *,
};

pub(crate) const ROW_HEIGHT: f32 = 24.;

pub(crate) fn surface(
    id: &'static str,
    label: &'static str,
    window: &Window,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    let viewport = window.viewport_size();
    super::elevated(div().id(id), window, cx)
        .role(Role::Group)
        .aria_label(label)
        .test_support()
        .flex_none()
        .min_w(px(240.).min((viewport.width - px(12.)).max(px(0.))))
        .max_w(px(320.).min((viewport.width - px(12.)).max(px(0.))))
        .max_h(px(400.).min((viewport.height - px(40.)).max(px(0.))))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .p_1()
        .text_size(px(13.))
}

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
        .h(px(ROW_HEIGHT))
        .px_2()
        .gap_2()
        .rounded(px(6.))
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
        .size(px(ROW_HEIGHT - 2.))
        .rounded(px(5.))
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
