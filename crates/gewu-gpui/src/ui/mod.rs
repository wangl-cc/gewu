//! Shared low-level UI primitives styled with `GewuPalette`.
pub(crate) mod assets;
mod button;
mod checkbox;
pub(crate) mod choice;
pub(crate) mod compact;
pub(crate) mod container;
pub(crate) mod errors;
pub(crate) mod focus;
mod icons;
pub(crate) mod marks;
pub(crate) mod menu;
pub(crate) mod messages;
pub(crate) mod preview;
mod segment;
pub(crate) mod style;

pub(crate) use button::{
    ButtonTone, button, compact_button, disclosure, ghost_button, options_trigger, status_button,
    status_trigger, text_button, toggle_button,
};
pub(crate) use checkbox::{aggregate_state, checkbox, checkbox_row, checkbox_state};
use focus::Ringed;
use gpui_kit::{
    base::{
        self,
        input::{Input, InputState},
    },
    component::{Icon, tooltip::Tooltip},
    prelude::FluentBuilder,
    *,
};
pub(crate) use icons::{ChevronDirection, chevron, sliders_icon};
pub(crate) use segment::{scrolling_tabs, segment, segmented_radios, segmented_tabs};
use style::RoleStyles;

pub(crate) type Button = Ringed<base::Button>;
pub(crate) type Checkbox = Ringed<base::Checkbox>;
pub(crate) type Toggle = Ringed<base::Toggle>;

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
            Icon::empty()
                .path(assets::SEARCH)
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
