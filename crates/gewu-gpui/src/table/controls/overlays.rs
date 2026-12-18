//! A table has one panel and, optionally, a menu over it. Only this module
//! replaces them, so every entry point follows the same focus and dismissal rules.
use gpui_kit::{base, component::menu::PopupMenu, *};

use super::{
    Panel, TableView,
    columns::{ColumnList, HideConfirmation},
    container,
};

#[derive(Default)]
pub(in crate::table) struct Controls {
    panel: Option<OpenPanel>,
    menu: Option<OpenMenu>,
}

// The window restores focus when the focused handle goes away. A handle
// retained by the table after its panel closed would leave keys without a target.
pub(super) struct OpenPanel {
    pub(super) content: Panel,
    pub(super) focus: FocusHandle,
}

impl Controls {
    pub(super) fn active_panel(&self) -> Option<&OpenPanel> {
        self.panel.as_ref()
    }

    pub(super) fn panel(&self) -> Option<&Panel> {
        self.panel.as_ref().map(|p| &p.content)
    }

    pub(super) fn menu(&self) -> Option<&OpenMenu> {
        self.menu.as_ref()
    }

    pub(super) fn columns_mut(&mut self) -> Option<&mut ColumnList> {
        match &mut self.panel.as_mut()?.content {
            Panel::Columns(list) => Some(list),
            _ => None,
        }
    }

    pub(super) fn confirmation_mut(&mut self) -> Option<&mut HideConfirmation> {
        match &mut self.panel.as_mut()?.content {
            Panel::ConfirmHide(confirm) => Some(confirm),
            _ => None,
        }
    }
}

pub(super) struct OpenMenu {
    position: Point<Pixels>,
    popup: Entity<PopupMenu>,
    return_focus: FocusHandle,
    _dismiss: Subscription,
}

impl OpenMenu {
    pub(super) fn element(&self, window: &Window, cx: &App) -> AnyElement {
        deferred(
            anchored()
                .position(self.position)
                .snap_to_window()
                .child(container::menu(self.popup.clone(), window, cx)),
        )
        .with_priority(base::POPUP_PRIORITY + 1)
        .into_any_element()
    }
}

impl TableView {
    pub(crate) fn has_modal_panel(&self) -> bool {
        matches!(
            self.controls.panel(),
            Some(Panel::Columns(_) | Panel::ConfirmHide(_))
        )
    }

    /// Leave an unrelated focus alone. If the panel owned focus, the
    /// document restores it when the panel and its menu are dropped.
    pub(crate) fn dismiss_panels(&mut self, cx: &mut Context<Self>) {
        let menu = self.controls.menu.take();
        let panel = self.controls.panel.take();
        if menu.is_some() || panel.is_some() {
            cx.notify();
        }
    }

    /// Discard overlays anchored to cells or columns that no longer exist.
    pub(in crate::table) fn dismiss_stale_overlays(&mut self, cx: &mut Context<Self>) {
        if matches!(self.controls.panel(), Some(Panel::Cell { .. }))
            || self
                .filter_panel_column()
                .is_some_and(|id| self.columns().position(id).is_none())
        {
            self.dismiss_panels(cx);
        } else {
            self.controls.menu = None;
        }
    }

    pub(in crate::table) fn refresh_query_panel(&mut self, cx: &mut Context<Self>) {
        match self.controls.panel() {
            Some(Panel::Filter { editor, .. }) => editor.update(cx, |panel, cx| {
                panel.set_snapshot(self.snapshot().applied().clone(), cx)
            }),
            Some(Panel::Filters) if self.applied_query().filters().is_empty() => {
                self.dismiss_panels(cx)
            }
            _ => {}
        }
    }

    /// The host takes focus on entry, before any of the panel's fields are rendered.
    pub(super) fn open_panel(
        &mut self,
        mut panel: Panel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.controls.menu = None;
        if let Panel::ConfirmHide(confirmation) = &mut panel
            && let Some(OpenPanel {
                content: Panel::Columns(list),
                ..
            }) = self.controls.panel.take()
        {
            confirmation.return_to = Some(list);
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.controls.panel = Some(OpenPanel {
            content: panel,
            focus,
        });
        cx.notify();
    }

    pub(super) fn menu_return_focus(&self, window: &Window, cx: &App) -> FocusHandle {
        window.focused(cx).unwrap_or_else(|| {
            self.controls
                .active_panel()
                .map_or(&self.focus, |panel| &panel.focus)
                .clone()
        })
    }

    /// Explicit panel commands close the panel together with any menu it owns.
    pub(super) fn close_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.controls.panel.is_some() {
            self.dismiss_panels(cx);
            window.focus(&self.focus, cx);
        }
    }

    /// Fallback for overlays that did not handle Cancel along the focus path.
    pub(in crate::table) fn dismiss_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.dismiss_menu(window, cx) {
            cx.notify();
        } else if self.controls.panel.is_some() {
            self.close_panel(window, cx);
        } else {
            return false;
        }
        true
    }

    fn dismiss_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(menu) = self.controls.menu.take() else {
            return false;
        };
        window.focus(&menu.return_focus, cx);
        true
    }

    pub(in crate::table) fn window_activation_changed(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !window.is_window_active() {
            self.dismiss_menu(window, cx);
        }
        cx.notify();
    }

    pub(super) fn present_menu(
        &mut self,
        position: Point<Pixels>,
        return_focus: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
        build: impl FnOnce(PopupMenu, &mut Window) -> PopupMenu,
    ) {
        // GPUI restores the action context on normal dismissal. The document
        // command and window deactivation must restore the same control.
        let popup = PopupMenu::build(window, cx, |menu, window, _| {
            build(menu.action_context(return_focus.clone()), window)
        });
        let dismiss = cx.subscribe(&popup, |t, _, _: &DismissEvent, cx| {
            t.controls.menu = None;
            cx.notify();
        });
        window.focus(&popup.focus_handle(cx), cx);
        self.controls.menu = Some(OpenMenu {
            position,
            popup,
            return_focus,
            _dismiss: dismiss,
        });
        cx.notify();
    }
}
