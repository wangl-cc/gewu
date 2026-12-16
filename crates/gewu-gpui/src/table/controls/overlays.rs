//! A table has one panel and, optionally, a menu over it. Only this module
//! replaces them, so every entry point follows the same focus and dismissal rules.
use gpui_kit::{base, component::menu::PopupMenu, *};

use super::{
    Panel, TableView,
    columns::{ColumnList, HideConfirmation},
    container,
};

pub(in crate::table) struct Controls {
    panel: Option<Panel>,
    menu: Option<OpenMenu>,
    pub(super) panel_focus: FocusHandle,
}

impl Controls {
    pub(in crate::table) fn new(cx: &mut App) -> Self {
        Self {
            panel: None,
            menu: None,
            panel_focus: cx.focus_handle(),
        }
    }

    pub(super) fn panel(&self) -> Option<&Panel> {
        self.panel.as_ref()
    }

    pub(super) fn menu(&self) -> Option<&OpenMenu> {
        self.menu.as_ref()
    }

    pub(super) fn columns_mut(&mut self) -> Option<&mut ColumnList> {
        match &mut self.panel {
            Some(Panel::Columns(list)) => Some(list),
            _ => None,
        }
    }

    pub(super) fn confirmation_mut(&mut self) -> Option<&mut HideConfirmation> {
        match &mut self.panel {
            Some(Panel::ConfirmHide(confirm)) => Some(confirm),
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
    /// Close the open menu and panel without moving focus.
    pub(crate) fn dismiss_panels(&mut self, cx: &mut Context<Self>) {
        let menu = self.controls.menu.take();
        let panel = self.controls.panel.take();
        if menu.is_some() || panel.is_some() {
            cx.notify();
        }
    }

    /// Discard overlays anchored to cells or columns that no longer exist.
    pub(in crate::table) fn dismiss_stale_overlays(&mut self) {
        self.controls.menu = None;
        if matches!(self.controls.panel, Some(Panel::Cell { .. }))
            || self
                .filter_panel_column()
                .is_some_and(|id| self.data.columns.position(id).is_none())
        {
            self.controls.panel = None;
        }
    }

    pub(in crate::table) fn refresh_query_panel(&mut self, cx: &mut Context<Self>) {
        match &self.controls.panel {
            Some(Panel::Filter { editor, .. }) => {
                editor.update(cx, |panel, cx| panel.set_snapshot(self.data.snapshot(), cx))
            }
            Some(Panel::Filters) if self.data.applied_query().filters.is_empty() => {
                self.controls.panel = None
            }
            _ => {}
        }
    }

    /// Show `panel` in place of any open panel or menu. Every panel but a filter editor,
    /// which focuses its own field, takes the shared panel focus so keys stay inside it.
    pub(super) fn open_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        let focuses_itself = matches!(panel, Panel::Filter { .. });
        self.controls.menu = None;
        if let Some(Panel::Columns(list)) = self.controls.panel.replace(panel)
            && let Some(confirmation) = self.controls.confirmation_mut()
        {
            confirmation.return_to = Some(list);
        }
        if !focuses_itself {
            window.focus(&self.controls.panel_focus, cx);
        }
        cx.notify();
    }

    /// Explicit panel commands close the panel together with any menu it owns.
    pub(super) fn close_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.controls.panel.is_some() {
            self.dismiss_panels(cx);
            window.focus(&self.focus, cx);
        }
    }

    /// The document command can reach us without the popup's own Escape handler.
    /// Dismiss one level and return focus to the control underneath it.
    pub(in crate::table) fn dismiss_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.dismiss_menu(window, cx) {
            cx.notify();
        } else if matches!(self.controls.panel, Some(Panel::ConfirmHide(_))) {
            self.dismiss_hide(window, cx);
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
