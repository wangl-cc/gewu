//! The surfaces that float above a window's content, in three tiers.
//!
//! - Small popovers act at once and have no title or confirming button: [`list_popover`] holds
//!   rows, [`content_popover`] a few controls or a value.
//! - [`edit_popover`] edits a draft that its compact buttons apply or discard.
//! - [`dialog`] is modal, with a title and at most one primary button.
use gpui_kit::{
    base::{ObservedElement, TestSupportExt},
    prelude::FluentBuilder,
    *,
};

use super::style::RoleStyles;
use crate::theme::metrics;

type Surface = ObservedElement<Stateful<Div>>;

/// Where a table popover paints among deferred elements: above the window's content and the
/// component library's own popups. A popover opened from inside one paints above it.
pub(crate) const POPOVER_PRIORITY: usize = 8;

/// Narrowed to fit the window beside the margin that containers keep to its edges.
pub(crate) fn fit_width(width: Pixels, window: &Window) -> Pixels {
    let available = window.viewport_size().width - metrics::CONTAINER_MARGIN;
    width.min(available.max(px(0.)))
}

/// Shortened to fit the window, leaving room for the bar that opened the container.
fn fit_height(height: Pixels, window: &Window) -> Pixels {
    let available = window.viewport_size().height - px(40.);
    height.min(available.max(px(0.)))
}

fn surface(id: &'static str, label: impl Into<SharedString>, window: &Window, cx: &App) -> Surface {
    super::elevated(div().id(id), window, cx)
        .role(Role::Group)
        .aria_label(label)
        .test_support()
        .flex_none()
        .flex()
        .flex_col()
        .text_body()
}

/// A small popover of rows, sized to its content.
pub(crate) fn list_popover(
    id: &'static str,
    label: &'static str,
    focus: Option<&FocusHandle>,
    window: &Window,
    cx: &App,
) -> Surface {
    surface(id, label, window, cx)
        .when_some(focus, |surface, focus| surface.track_focus(focus))
        .min_w(fit_width(px(240.), window))
        .max_w(fit_width(px(320.), window))
        .max_h(fit_height(metrics::CONTAINER_MAX_HEIGHT, window))
        .overflow_y_scroll()
        .p_1()
}

/// A small popover of controls or a value, sized by its caller.
pub(crate) fn content_popover(
    id: &'static str,
    label: &'static str,
    window: &Window,
    cx: &App,
) -> Surface {
    surface(id, label, window, cx).gap_3().p_3()
}

/// A popover that edits a draft. Its last row holds the buttons that apply or discard it.
pub(crate) fn edit_popover(
    id: &'static str,
    label: impl Into<SharedString>,
    window: &Window,
    cx: &App,
) -> Surface {
    surface(id, label, window, cx)
        .w(fit_width(px(300.), window))
        .max_h_full()
        .overflow_y_scroll()
        .gap_3()
        .p_3()
}

/// A modal dialog's surface and title.
pub(crate) fn dialog(
    id: &'static str,
    title: impl Into<SharedString>,
    window: &Window,
    cx: &App,
) -> Surface {
    let title = title.into();
    surface(id, title.clone(), window, cx)
        .w(fit_width(px(368.), window))
        .max_h(fit_height(metrics::CONTAINER_MAX_HEIGHT, window))
        .overflow_y_scroll()
        .gap_3()
        .p_3()
        .child(
            div()
                .id("dialog-title")
                .role(Role::Label)
                .aria_label(title.clone())
                .test_support()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

/// The trailing buttons of a container.
pub(crate) fn footer() -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_end()
        .gap_2()
}

/// The surface around a menu, which owns its own rows.
pub(crate) fn menu(menu: impl IntoElement, window: &Window, cx: &App) -> Div {
    super::elevated(div(), window, cx)
        .overflow_hidden()
        .child(menu)
}
