//! Searchable selectors shared by settings, sorting and the Inspector.
use std::rc::Rc;

use gewu_core::{ColumnId, ColumnInfo};
use gpui_kit::{
    component::{
        IndexPath, Sizable,
        searchable_list::{SearchableListItem, SearchableVec},
        select::{Select, SelectEvent, SelectState},
    },
    prelude::FluentBuilder,
    *,
};

use crate::{
    theme::metrics,
    ui::{
        focus::{INSET, ring, shows_focus},
        style::RoleStyles,
    },
};

#[derive(Clone, PartialEq)]
pub(crate) struct Choice<T> {
    pub value: T,
    pub label: SharedString,
}

/// Duplicate names include the source column position, even when only one is selectable.
pub(crate) fn column_labels<'a>(
    columns: impl Iterator<Item = &'a ColumnInfo> + Clone,
    reserved: Option<&'static str>,
) -> impl Iterator<Item = (ColumnId, SharedString)> {
    let mut seen: std::collections::HashSet<_> = reserved.into_iter().collect();
    let duplicates: std::collections::HashSet<_> = columns
        .clone()
        .filter_map(|c| (!seen.insert(c.name.as_str())).then_some(c.name.as_str()))
        .collect();
    columns.map(move |c| {
        let label = if duplicates.contains(c.name.as_str()) {
            // The source position separates generated labels from each other. The
            // file may itself contain any of those labels, in any visible order.
            let base = format!("{} · column {}", c.name, u64::from(c.id.into_raw()) + 1);
            let mut label = base.clone();
            let mut attempt = 2;
            while seen.contains(label.as_str()) {
                label = format!("{base} ({attempt})");
                attempt += 1;
            }
            label.into()
        } else {
            c.name.clone().into()
        };
        (c.id, label)
    })
}

impl<T: Clone + PartialEq> SearchableListItem for Choice<T> {
    type Value = T;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(self.label.clone())
            .role(Role::Label)
            .aria_label(self.label.clone())
            .test_support()
            .truncate()
            .child(self.label.clone())
    }

    fn value(&self) -> &T {
        &self.value
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChoiceStyle {
    /// A bordered field.
    Field,
    /// A row of a compact popover, filled only under the pointer.
    Row,
}

pub(crate) struct ChoiceField<T> {
    pub id: ElementId,
    pub style: ChoiceStyle,
    pub label: &'static str,
    pub options: Vec<Choice<T>>,
    pub selected: Option<T>,
    /// A search field is shown only when a prompt is supplied.
    pub search_prompt: Option<&'static str>,
}

type ChoiceHandler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

struct ChoiceControl<T: Clone + PartialEq + 'static> {
    options: Vec<Choice<T>>,
    select: Entity<SelectState<SearchableVec<Choice<T>>>>,
    choose: ChoiceHandler<T>,
    _changes: Subscription,
    _activation: Subscription,
}

impl<T: Clone + PartialEq + 'static> ChoiceField<T> {
    pub fn element(
        self,
        window: &mut Window,
        cx: &mut App,
        choose: impl Fn(&T, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let empty = self.options.is_empty();
        let choose: ChoiceHandler<T> = Rc::new(choose);
        // Keep the same trigger and keyboard focus when an option is committed, including when
        // choosing a sort key changes the options still available to its neighbors.
        let control = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let index = self
                .options
                .iter()
                .position(|c| Some(&c.value) == self.selected.as_ref());
            let select = cx.new(|cx| {
                SelectState::new(
                    SearchableVec::from(self.options.clone()),
                    index.map(IndexPath::new),
                    window,
                    cx,
                )
                .searchable(self.search_prompt.is_some())
            });
            let changes = cx.subscribe_in(
                &select,
                window,
                |control: &mut ChoiceControl<T>, _, event, window, cx| {
                    if let SelectEvent::Confirm(Some(value)) = event {
                        (control.choose)(value, window, cx);
                    }
                },
            );
            let trigger_focus = select.focus_handle(cx);
            let activation = cx.observe_window_activation(
                window,
                move |control: &mut ChoiceControl<T>, window, cx| {
                    if !window.is_window_active() {
                        // The selector exposes its list's focus handle while open and the trigger's
                        // while closed. Route Cancel to the list so it also discards its search
                        // query.
                        let current = control.select.focus_handle(cx);
                        if current != trigger_focus {
                            current.dispatch_action(&base::actions::Cancel, window, cx);
                        }
                    }
                },
            );
            ChoiceControl {
                options: self.options.clone(),
                select,
                choose: choose.clone(),
                _changes: changes,
                _activation: activation,
            }
        });
        // The popup can stay open across renders while the action's target changes.
        let select = control.update(cx, |control, cx| {
            control.choose = choose;
            if control.options != self.options {
                let items = SearchableVec::from(self.options.clone());
                control
                    .select
                    .update(cx, |s, cx| s.set_items(items, window, cx));
                control.options = self.options;
            }
            control.select.clone()
        });
        if select.read(cx).selected_value() != self.selected.as_ref() {
            select.update(cx, |s, cx| match &self.selected {
                Some(value) => s.set_selected_value(value, window, cx),
                None => s.set_selected_index(None, window, cx),
            });
        }
        // The product owns the trigger frame. Select retains the popup, keyboard handling
        // and accessibility relationship between the trigger and the list.
        let focus = select.focus_handle(cx);
        let (frame, height) = match self.style {
            ChoiceStyle::Field => (
                crate::ui::input_frame(div(), !empty, &focus, window, cx),
                metrics::CONTROL_HEIGHT - px(2. / window.scale_factor()),
            ),
            ChoiceStyle::Row => {
                let colors = crate::theme::GewuPalette::get(cx);
                let focused = shows_focus(focus.is_focused(window), window);
                let frame = div()
                    .min_w_0()
                    .rounded_control()
                    .when(!empty, |row| row.hover(move |s| s.bg(colors.fill_hover)))
                    .when(empty, |row| row.opacity(crate::theme::DISABLED_OPACITY))
                    .when(focused, |row| {
                        row.child(ring(metrics::CONTROL_RADIUS, INSET, colors.focus_ring))
                    });
                (frame, metrics::MENU_ROW_HEIGHT)
            }
        };
        let trigger = Select::new(&select)
            .appearance(false)
            .id(self.id)
            .accessibility_label(self.label)
            .placeholder(self.label)
            .when_some(self.search_prompt, |select, prompt| {
                select.search_placeholder(prompt)
            })
            .disabled(empty)
            .small()
            .border_0()
            .h(height)
            .text_body()
            .rounded_control()
            .w_full()
            .menu_max_h(px(220.));
        frame.w_full().child(trigger).into_any_element()
    }
}

#[cfg(test)]
#[path = "choice_tests.rs"]
mod tests;
