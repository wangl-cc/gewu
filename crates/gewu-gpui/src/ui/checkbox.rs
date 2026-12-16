//! Individual checkboxes and the mixed state of a group.
use gpui_kit::{
    base::{self, CheckboxState},
    prelude::FluentBuilder,
    *,
};

use super::{
    Checkbox,
    focus::{INSET, Ringed},
    style::RoleStyles,
};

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
