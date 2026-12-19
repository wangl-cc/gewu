//! The ring that marks keyboard focus on controls without a border of their own. Fields mark it
//! with their border instead.
use gpui_kit::{
    base::{Button, Checkbox, Selectable, Toggle},
    *,
};

use crate::theme::{GewuPalette, metrics::FOCUS_WIDTH};

/// The reach of a ring half inside the control's edge and half outside.
pub(crate) const STRADDLE: Size<Pixels> = Size {
    width: px(1.),
    height: px(1.),
};

/// The reach of a ring wholly inside the control's edge, where fields mark focus with their
/// border: a list row or a segmented track then keeps the size of the field beside it.
pub(crate) const INSET: Size<Pixels> = Size {
    width: px(0.),
    height: px(0.),
};

/// A control that can lend out the focus it owns.
pub(crate) trait Control: Styled + ParentElement + IntoElement + Sized + 'static {
    fn track_focus(self, focus: &FocusHandle) -> Self;
}

impl Control for Button {
    fn track_focus(self, focus: &FocusHandle) -> Self {
        Self::track_focus(self, focus)
    }
}

impl Control for Checkbox {
    fn track_focus(self, focus: &FocusHandle) -> Self {
        Self::track_focus(self, focus)
    }
}

impl Control for Toggle {
    fn track_focus(self, focus: &FocusHandle) -> Self {
        Self::track_focus(self, focus)
    }
}

/// A control with a ring around its edge while it has keyboard focus.
///
/// The ring is a hollow overlay, because a shadow would also fill a control without an opaque
/// background. An ancestor that clips its content needs room for as far as the ring reaches.
#[derive(IntoElement)]
pub(crate) struct Ringed<E: Control> {
    id: ElementId,
    control: E,
    reach: Size<Pixels>,
    over_accent: bool,
}

impl<E: Control> Ringed<E> {
    pub fn new(id: ElementId, control: E) -> Self {
        Self {
            id,
            control,
            reach: STRADDLE,
            over_accent: false,
        }
    }

    /// How far the ring reaches past the control. A control without padding needs more than
    /// the default to keep the ring off its content.
    pub fn reaching(mut self, reach: Size<Pixels>) -> Self {
        self.reach = reach;
        self
    }

    /// Around an accent fill, which would hide a ring of its own color and any part of one
    /// inside its edge.
    pub fn over_accent(mut self, over_accent: bool) -> Self {
        self.over_accent = over_accent;
        self
    }

    fn map(mut self, change: impl FnOnce(E) -> E) -> Self {
        self.control = change(self.control);
        self
    }
}

impl Ringed<Button> {
    pub fn accessibility_label(self, label: impl Into<SharedString>) -> Self {
        self.map(|button| button.accessibility_label(label))
    }

    pub fn disabled(self, disabled: bool) -> Self {
        self.map(|button| button.disabled(disabled))
    }

    pub fn on_click(self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.map(|button| button.on_click(handler))
    }
}

impl Selectable for Ringed<Button> {
    fn selected(self, selected: bool) -> Self {
        self.map(|button| button.selected(selected))
    }

    fn is_selected(&self) -> bool {
        self.control.is_selected()
    }
}

impl Ringed<Checkbox> {
    pub fn accessibility_label(self, label: impl Into<SharedString>) -> Self {
        self.map(|checkbox| checkbox.accessibility_label(label))
    }

    pub fn disabled(self, disabled: bool) -> Self {
        self.map(|checkbox| checkbox.disabled(disabled))
    }
}

impl Ringed<Toggle> {
    pub fn accessibility_label(self, label: impl Into<SharedString>) -> Self {
        self.map(|toggle| toggle.accessibility_label(label))
    }

    pub fn on_change(
        self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.map(|toggle| toggle.on_change(handler))
    }
}

impl<E: Control> Styled for Ringed<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}

impl<E: Control> ParentElement for Ringed<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(elements);
    }
}

impl<E: Control + InteractiveElement> InteractiveElement for Ringed<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.control.interactivity()
    }

    fn hover(self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.map(|control| control.hover(style))
    }
}

impl<E: Control + StatefulInteractiveElement> StatefulInteractiveElement for Ringed<E> {
    fn active(self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.map(|control| control.active(style))
    }
}

impl<E: Control> RenderOnce for Ringed<E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state((self.id, "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let mut control = self.control.track_focus(&focus);
        if !shows_focus(focus.is_focused(window), window) {
            return control;
        }
        let colors = GewuPalette::get(cx);
        let (color, reach) = if self.over_accent {
            (colors.accent_ring, size(FOCUS_WIDTH, FOCUS_WIDTH))
        } else {
            (colors.focus_ring, self.reach)
        };
        let radius = control.style().corner_radii.top_left;
        let radius = radius.map_or(px(0.), |radius| radius.to_pixels(window.rem_size()));
        control.child(ring(radius, reach, color))
    }
}

/// Whether focus that a control `has` is shown: only while the keyboard is in use.
pub(crate) fn shows_focus(has: bool, window: &Window) -> bool {
    has && window.is_window_active() && window.last_input_was_keyboard()
}

/// A ring around its parent, which has corners of `radius`, reaching past its edge.
pub(crate) fn ring(radius: Pixels, reach: Size<Pixels>, color: Hsla) -> Div {
    div()
        .absolute()
        .top(-reach.height)
        .right(-reach.width)
        .bottom(-reach.height)
        .left(-reach.width)
        .border(FOCUS_WIDTH)
        .border_color(color)
        .rounded(radius + reach.height)
}
