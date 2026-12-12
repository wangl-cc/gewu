//! Shared low-level UI primitives styled with `GewuPalette`.
pub(crate) mod compact;
pub(crate) mod container;
pub(crate) mod errors;
pub(crate) mod focus;
pub(crate) mod marks;
pub(crate) mod messages;
pub(crate) mod style;

use focus::{INSET, Ringed, ring, shows_focus};
use gpui_kit::{
    assets::IconName,
    base::{
        self, CheckboxState,
        input::{Input, InputState},
    },
    component::{Icon, tooltip::Tooltip},
    prelude::FluentBuilder,
    *,
};
use style::RoleStyles;

use crate::theme::metrics;

pub(crate) type Button = Ringed<base::Button>;
pub(crate) type Checkbox = Ringed<base::Checkbox>;
pub(crate) type Toggle = Ringed<base::Toggle>;

#[derive(Clone, Copy)]
pub(crate) enum ChevronDirection {
    Down,
    Right,
}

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

pub(crate) fn chevron(direction: ChevronDirection, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let mut path = PathBuilder::stroke(px(1.3));
            let vertices = match direction {
                ChevronDirection::Down => [(-3., -1.5), (0., 1.5), (3., -1.5)],
                ChevronDirection::Right => [(-1.5, -3.), (1.5, 0.), (-1.5, 3.)],
            };
            let [a, b, c] = vertices.map(|(x, y)| center + point(px(x), px(y)));
            path.move_to(a);
            path.line_to(b);
            path.line_to(c);
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(12.))
    .flex_none()
}

pub(crate) fn sliders_icon(color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let o = bounds.origin;
            for (y, knob_x) in [(3.5, 2.75), (8.375, 6.75)] {
                window.paint_quad(
                    fill(
                        Bounds::new(o + point(px(1.5), px(y)), size(px(10.), px(1.25))),
                        color,
                    )
                    .corner_radii(px(0.625)),
                );
                window.paint_quad(
                    fill(
                        Bounds::new(o + point(px(knob_x), px(y - 1.125)), size(px(3.5), px(3.5))),
                        color,
                    )
                    .corner_radii(px(1.75)),
                );
            }
        },
    )
    .size(px(13.))
    .flex_none()
}

pub(crate) fn tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| {
        Tooltip::new(text.clone())
            .text_secondary()
            .build(window, cx)
    }
}

pub(crate) fn input_frame<T: Styled + InteractiveElement + FluentBuilder>(
    frame: T,
    enabled: bool,
    focus: &FocusHandle,
    window: &Window,
    cx: &App,
) -> T {
    let colors = crate::theme::GewuPalette::get(cx);
    let focused = enabled && window.is_window_active() && focus.is_focused(window);
    frame
        .h_control()
        .min_w_0()
        .rounded_control()
        .bg(colors.canvas)
        .border(px(1. / window.scale_factor()))
        .border_color(colors.border)
        .text_body()
        .text_color(colors.foreground)
        .when(enabled && !focused, |s| {
            s.hover(move |s| s.border_color(colors.border_hover))
        })
        .when(!enabled, |s| {
            s.opacity(crate::theme::DISABLED_OPACITY).cursor_default()
        })
        .when(focused, |s| {
            // The focus line takes the border's place.
            s.border_color(transparent_black())
                .shadow(colors.focus_border_shadows())
        })
}

pub(crate) fn search_input(
    id: impl Into<ElementId>,
    input: &Entity<InputState>,
    window: &Window,
    cx: &App,
) -> base::ObservedElement<Stateful<Div>> {
    use base::TestSupportExt;

    let colors = crate::theme::GewuPalette::get(cx);
    input_frame(div().id(id), true, &input.focus_handle(cx), window, cx)
        .flex_none()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .child(
            Icon::new(IconName::Search)
                .size(px(14.))
                .text_color(colors.muted_foreground),
        )
        .child(div().min_w_0().flex_1().child(Input::new(input)))
        .test_support()
}

fn elevated<T: Styled>(surface: T, window: &Window, cx: &App) -> T {
    let colors = crate::theme::GewuPalette::get(cx);
    surface
        .rounded_container()
        .border(px(1. / window.scale_factor()))
        .border_color(colors.elevated_border)
        .bg(colors.elevated)
        .text_color(colors.foreground)
        .shadow(colors.elevated_shadows())
}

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

/// A text button that stays pressed while its setting is on.
pub(crate) fn toggle_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    pressed: bool,
    disabled: bool,
    cx: &App,
) -> Toggle {
    let colors = crate::theme::GewuPalette::get(cx);
    let (fill, ink, weight, hover, active) = if pressed {
        (
            colors.accent,
            colors.accent_foreground,
            FontWeight::SEMIBOLD,
            colors.accent_hover,
            colors.accent_pressed,
        )
    } else {
        (
            colors.fill,
            colors.foreground,
            FontWeight::MEDIUM,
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
        .font_weight(weight)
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

pub(crate) fn checkbox(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
    cx: &App,
    activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Checkbox {
    let state = if checked {
        CheckboxState::Checked
    } else {
        CheckboxState::Unchecked
    };
    checkbox_state(id, label, state, cx, activate)
}

/// The state of a checkbox over `members`: checked when every member is, unchecked when none is or
/// there are none, mixed otherwise.
pub(crate) fn aggregate_state(members: impl IntoIterator<Item = bool>) -> CheckboxState {
    let (mut any, mut all) = (false, true);
    for checked in members {
        any |= checked;
        all &= checked;
    }
    match (any, all) {
        (false, _) => CheckboxState::Unchecked,
        (true, true) => CheckboxState::Checked,
        (true, false) => CheckboxState::Indeterminate,
    }
}

/// A checkbox over several others, mixed while they disagree.
pub(crate) fn checkbox_state(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    state: CheckboxState,
    cx: &App,
    activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Checkbox {
    let checked = state == CheckboxState::Checked;
    let mixed = state == CheckboxState::Indeterminate;
    let filled = checked || mixed;
    let colors = crate::theme::GewuPalette::get(cx);
    let label = label.into();
    let id = id.into();
    let control = base::Checkbox::new(id.clone())
        .accessibility_label(label.clone())
        .state(state)
        .styles(|styles| {
            styles.disabled(|style| {
                style
                    .opacity(crate::theme::DISABLED_OPACITY)
                    .cursor_default()
            })
        })
        .group("checkbox")
        .cursor_pointer()
        .rounded_small()
        .on_change(move |_, ev, w, cx| activate(ev, w, cx))
        .flex()
        .items_center()
        .gap_2()
        .text_body()
        .child(
            div()
                .id("checkbox-mark")
                .flex_none()
                .size(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(3.))
                .border_1()
                .border_color(if filled {
                    colors.accent
                } else {
                    colors.muted_foreground
                })
                .bg(if filled { colors.accent } else { colors.canvas })
                .group_hover("checkbox", move |s| {
                    if filled {
                        s.bg(colors.accent_hover).border_color(colors.accent_hover)
                    } else {
                        s.border_color(colors.foreground)
                    }
                })
                .group_active("checkbox", move |s| {
                    if filled {
                        s.bg(colors.accent_pressed)
                    } else {
                        s.bg(colors.fill_hover)
                    }
                })
                .when(mixed, |box_| {
                    box_.child(
                        div()
                            .w(px(8.))
                            .h(px(1.6))
                            .rounded_full()
                            .bg(colors.accent_foreground),
                    )
                })
                .when(checked, |box_| {
                    box_.child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let p = |x, y| bounds.origin + point(px(x), px(y));
                                let mut mark = PathBuilder::stroke(px(1.6));
                                mark.move_to(p(1., 5.));
                                mark.line_to(p(4., 8.));
                                mark.line_to(p(10., 1.5));
                                if let Ok(path) = mark.build() {
                                    window.paint_path(path, colors.accent_foreground);
                                }
                            },
                        )
                        .w(px(11.))
                        .h(px(10.)),
                    )
                }),
        )
        .child(div().min_w_0().truncate().child(label));
    // Its line of text leaves room above and below, but none at the sides.
    Ringed::new(id, control).reaching(size(px(4.), px(2.)))
}

/// A checkbox that fills a row of a popover's list.
pub(crate) fn checkbox_row(checkbox: Checkbox, cx: &App) -> Checkbox {
    let colors = crate::theme::GewuPalette::get(cx);
    checkbox
        .reaching(INSET)
        .flex_none()
        .px_2()
        .h_menu_row()
        .rounded_control()
        .hover(move |s| s.bg(colors.fill_hover))
}
