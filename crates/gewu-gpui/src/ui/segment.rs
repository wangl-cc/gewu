//! Shared track, focus ring and labels for segmented tabs and radio buttons.
use gpui_kit::{base, prelude::FluentBuilder, *};

use super::{
    focus::{INSET, ring, shows_focus},
    style::RoleStyles,
};
use crate::theme::metrics;

pub(crate) fn segmented_tabs(
    id: &'static str,
    label: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> base::Tabs {
    segment_track(id.into(), base::Tabs::new(id).aria_label(label), window, cx)
}

/// Tabs that scroll within `scroll`, which would move a ring of their own with the tabs.
pub(crate) fn scrolling_tabs(
    id: &'static str,
    label: &'static str,
    scroll: &ScrollHandle,
    tabs: impl FnOnce(base::Tabs) -> base::Tabs,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let ring = segment_ring(id.into(), window, cx);
    let track = base::Tabs::new(id).aria_label(label);
    let track = plain_segment_track(id.into(), track, window, cx)
        .flex_shrink_1()
        .min_w_0()
        .overflow_x_scroll()
        .track_scroll(scroll);
    div()
        .relative()
        .flex()
        .min_w_0()
        .child(tabs(track))
        .children(ring)
}

pub(crate) fn segmented_radios(
    id: impl Into<ElementId>,
    label: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> base::RadioGroup {
    let id = id.into();
    let radios = base::RadioGroup::new(id.clone())
        .axis(Axis::Horizontal)
        .aria_label(label);
    segment_track(id, radios, window, cx)
}

fn segment_track<T: Styled + InteractiveElement + ParentElement>(
    id: ElementId,
    track: T,
    window: &mut Window,
    cx: &mut App,
) -> T {
    let ring = segment_ring(id.clone(), window, cx);
    plain_segment_track(id, track, window, cx).children(ring)
}

fn plain_segment_track<T: Styled + InteractiveElement>(
    id: ElementId,
    track: T,
    window: &mut Window,
    cx: &mut App,
) -> T {
    let colors = crate::theme::GewuPalette::get(cx);
    track
        .flex()
        .items_center()
        .flex_none()
        .h_control()
        .p_0p5()
        .rounded_control()
        .bg(colors.segment_track)
        .track_focus(&segment_focus(id, window, cx))
}

/// The tab or radio owns keyboard focus. The group paints a single ring around its children.
fn segment_focus(id: ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id, cx, |_, cx| cx.focus_handle().tab_stop(false))
        .read(cx)
        .clone()
}

fn segment_ring(id: ElementId, window: &mut Window, cx: &mut App) -> Option<Div> {
    let focused = segment_focus(id, window, cx).contains_focused(window, cx);
    shows_focus(focused, window).then(|| {
        let colors = crate::theme::GewuPalette::get(cx);
        ring(metrics::CONTROL_RADIUS, INSET, colors.focus_ring)
    })
}

pub(crate) fn segment<T: Styled + StatefulInteractiveElement + ParentElement + FluentBuilder>(
    control: T,
    label: impl Into<SharedString>,
    selected: bool,
    cx: &App,
) -> T {
    let colors = crate::theme::GewuPalette::get(cx);
    control
        .flex_1()
        .min_w_0()
        .flex()
        .justify_center()
        .items_center()
        .h_full()
        .rounded_small()
        .cursor_pointer()
        .text_body()
        .text_color(colors.foreground)
        .when(selected, |c| {
            c.bg(colors.raised)
                .shadow(colors.control_shadows())
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!selected, |c| {
            c.hover(move |s| s.bg(colors.fill_hover))
                .active(move |s| s.bg(colors.fill_pressed))
        })
        .child(label.into())
}
