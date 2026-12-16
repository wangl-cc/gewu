//! Observe toolkit copies before the focused control handles them. This also
//! covers menu commands, remapped shortcuts and search inputs inside selects.
use std::collections::HashMap;

use gpui_kit::{
    base::{
        Root, RootPlugin, TextSelection,
        input::{Copy, Cut, InputState},
    },
    *,
};

use crate::platform::clipboard::{has_pending_copy, supersede};

#[derive(Default)]
struct Inputs(HashMap<ElementId, WeakEntity<InputState>>);
impl Global for Inputs {}

pub(super) fn init(cx: &mut App) {
    // Both plain and styled fields share InputState. Observe their lifetimes
    // so a pending copy in another window need not know the owner of the field.
    cx.observe_new::<InputState>(|input, _, cx| {
        let focus = ElementId::from(&input.focus_handle(cx));
        let handle = cx.weak_entity();
        cx.default_global::<Inputs>()
            .0
            .insert(focus.clone(), handle);
        cx.on_release(move |_, cx| {
            cx.global_mut::<Inputs>().0.remove(&focus);
        })
        .detach();
    })
    .detach();
    Root::register_plugin(cx, |_, _| ClipboardActions);
}

fn focused_input(window: &Window, cx: &App) -> Option<Entity<InputState>> {
    let focus = window.focused(cx)?;
    cx.try_global::<Inputs>()?
        .0
        .get(&ElementId::from(&focus))?
        .upgrade()
}

struct ClipboardActions;

impl RootPlugin for ClipboardActions {
    fn style(&self, surface: &mut Stateful<Div>, _: &mut Window, _: &mut App) {
        surface
            .interactivity()
            .capture_action(|_: &Copy, window, cx| {
                if has_pending_copy(cx)
                    && (focused_input(window, cx).is_some_and(|input| input.read(cx).is_copyable())
                        || !TextSelection::selected_text(window, cx).trim().is_empty())
                {
                    supersede(cx);
                }
            });
        surface
            .interactivity()
            .capture_action(|_: &Cut, window, cx| {
                if has_pending_copy(cx)
                    && focused_input(window, cx).is_some_and(|input| {
                        let state = input.read(cx);
                        state.is_editable() && state.is_copyable()
                    })
                {
                    supersede(cx);
                }
            });
    }
}

impl Render for ClipboardActions {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}
