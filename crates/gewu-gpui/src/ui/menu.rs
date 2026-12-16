//! Popup rows shared by desktop commands, table actions and reorder menus.
use gpui_kit::{
    component::{kbd::Kbd, menu::PopupMenuItem},
    prelude::FluentBuilder,
    *,
};

use super::style::RoleStyles;
use crate::theme::metrics;

pub(crate) fn shortcut(action: &dyn Action, focus: &FocusHandle, window: &Window) -> Option<Kbd> {
    Kbd::binding_for_action_in(action, focus, window)
        .or_else(|| Kbd::global_binding_for_action(action, window))
}

/// PopupMenu owns keyboard selection, dismissal and click dispatch. AccessKit names a
/// MenuItem from its Label child's value.
pub(crate) fn item(
    label: impl Into<SharedString>,
    enabled: bool,
    shortcut: Option<Kbd>,
) -> PopupMenuItem {
    let label = label.into();
    PopupMenuItem::element(move |_, cx| {
        let palette = crate::theme::GewuPalette::get(cx);
        // ElementItem inserts 0.5rem of horizontal padding around custom content.
        // Extend the press target across that padding, keeping the label's normal inset.
        div()
            .id("menu-content")
            .role(Role::Label)
            .aria_value(label.clone())
            .test_support()
            .flex_1()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .mx_neg_2()
            .px_2()
            .h_menu_row()
            .rounded_control()
            .text_body()
            // GPUI registers the row's hitbox for its cursor; active styling alone
            // does not register one. Native menus keep the arrow over their items.
            .cursor_default()
            .when(enabled, |row| {
                row.active(move |s| s.bg(palette.menu_pressed))
            })
            .when(!enabled, |row| row.opacity(crate::theme::DISABLED_OPACITY))
            .child(div().min_w_0().truncate().child(label.clone()))
            .children(shortcut.clone().map(|key| {
                key.p_0()
                    .flex_nowrap()
                    .border_0()
                    .bg(Background::default())
                    .text_body()
                    .text_color(palette.muted_foreground)
            }))
    })
    .disabled(!enabled)
}

// PopupMenu imposes a 1.625rem minimum even on custom rows. Scope the
// conversion to the menu so its hit boxes and pressed fill agree, including
// in deferred submenus. Text and control sizes stay in logical pixels.
pub(crate) fn sized(menu: impl IntoElement) -> impl IntoElement {
    MenuRows(menu.into_any_element())
}

struct MenuRows(AnyElement);

#[cfg(not(feature = "gpui-fast"))]
impl IntoElement for MenuRows {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for MenuRows {
    type PrepaintState = ();
    type RequestLayoutState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let layout = window.with_rem_size(Some(menu_rem()), |w| self.0.request_layout(w, cx));
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_rem_size(Some(menu_rem()), |w| self.0.prepaint(w, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_rem_size(Some(menu_rem()), |w| self.0.paint(w, cx));
    }
}

fn menu_rem() -> Pixels {
    metrics::MENU_ROW_HEIGHT / 1.625
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
