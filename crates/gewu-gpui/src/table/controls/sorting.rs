//! The status bar's sort summary: adding, replacing, reversing and reordering sort rules.
use std::collections::HashSet;

use gewu_app::SortEdit;
use gewu_core::{ColumnId, ColumnSort};
use gpui_kit::{
    base::{self, TestSupportExt},
    *,
};

use super::{ColumnDrag, Order, Panel, TableView};
use crate::{
    actions::{MoveRuleEarlier, MoveRuleLater},
    keymap::context,
    theme::metrics,
    ui::{
        assets,
        choice::{Choice, ChoiceField, ChoiceStyle},
        compact, container,
        focus::{STRADDLE, ring, shows_focus},
        style::RoleStyles,
    },
};

/// Fixed so that the summary keeps its width as rules change.
const SUMMARY_WIDTH: Pixels = px(280.);

impl TableView {
    pub(crate) fn open_sort(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_panel(Panel::Sort, window, cx);
    }

    pub(super) fn set_direction(
        &mut self,
        column: ColumnId,
        descending: bool,
        cx: &mut Context<Self>,
    ) {
        self.edit_sort(
            SortEdit::SetDirection(ColumnSort { column, descending }),
            cx,
        );
    }

    fn move_sort(&mut self, column: ColumnId, step: isize, cx: &mut Context<Self>) {
        self.edit_sort(SortEdit::MoveBy { column, step }, cx);
    }

    fn sort_choice(
        table: &Entity<Self>,
        priority: Option<usize>,
        options: Vec<Choice<ColumnId>>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let replacing = priority
            .and_then(|i| table.read(cx).session.requested().sorts().get(i))
            .map(|rule| rule.column);

        let pick = window.listener_for(table, move |t, selected: &ColumnId, _, cx| {
            t.edit_sort(
                SortEdit::Choose {
                    priority,
                    column: *selected,
                },
                cx,
            );
        });
        ChoiceField {
            id: priority.map_or_else(
                || ElementId::from("add-sort"),
                |index| ("sort-column", index).into(),
            ),
            style: ChoiceStyle::Row,
            label: if replacing.is_some() {
                "Sort column"
            } else {
                "Add Column…"
            },
            options,
            selected: replacing,
            search_prompt: Some(crate::ui::messages::FIND_COLUMN),
        }
        .element(window, cx, pick)
    }

    /// One rule's row: dragging, the context menu and the keyboard reorder it.
    fn sort_rule(
        table: &Entity<Self>,
        index: usize,
        column: &gewu_core::ColumnInfo,
        window: &Window,
        cx: &App,
    ) -> base::ObservedElement<Stateful<Div>> {
        let colors = crate::theme::GewuPalette::get(cx);
        let id = column.id;
        let payload = ColumnDrag {
            document: table.entity_id(),
            order: Order::Sorting,
            index,
            id,
            name: column.name.clone().into(),
        };
        div()
            .id(("sort-rule", id.into_raw() as usize))
            .test_support()
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .on_mouse_down(
                MouseButton::Right,
                window.listener_for(table, move |t, event: &MouseDownEvent, window, cx| {
                    let Some(at) = t
                        .session
                        .requested()
                        .sorts()
                        .iter()
                        .position(|s| s.column == id)
                    else {
                        return;
                    };
                    let len = t.session.requested().sorts().len();
                    let weak = cx.weak_entity();
                    let return_focus = t.menu_return_focus(window, cx);
                    t.present_menu(event.position, return_focus, window, cx, |mut menu, _| {
                        for (label, step, enabled) in
                            [("Move Up", -1, at > 0), ("Move Down", 1, at + 1 < len)]
                        {
                            let table = weak.clone();
                            menu = menu.item(crate::ui::menu::item(label, enabled, None).on_click(
                                move |_, _, cx| {
                                    let _ = table.update(cx, |t, cx| t.move_sort(id, step, cx));
                                },
                            ));
                        }
                        menu
                    });
                    cx.stop_propagation();
                }),
            )
            .on_drag(payload.clone(), |drag, _, _, cx| cx.new(|_| drag.clone()))
            .drag_over::<ColumnDrag>(move |style, drag, _, _| {
                payload.insertion_indicator(style, drag, colors.accent_ink)
            })
            .on_drop(
                window.listener_for(table, move |t, drag: &ColumnDrag, _, cx| {
                    if drag.document != cx.entity_id() || drag.order != Order::Sorting {
                        return;
                    }
                    t.edit_sort(
                        SortEdit::MoveTo {
                            column: drag.id,
                            target: id,
                        },
                        cx,
                    );
                }),
            )
            .key_context(context::RULE)
            .on_action(
                window.listener_for(table, move |t, _: &MoveRuleEarlier, _, cx| {
                    t.move_sort(id, -1, cx)
                }),
            )
            .on_action(
                window.listener_for(table, move |t, _: &MoveRuleLater, _, cx| {
                    t.move_sort(id, 1, cx)
                }),
            )
    }

    /// The sort editor. It opens without any rules so the first can be added.
    pub(super) fn sort_summary(
        table: &Entity<Self>,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let state = table.read(cx);
        let sorts = state.session.requested().sorts().to_vec();
        let choices = state.sort_choices();
        let mut panel =
            container::list_popover("sort-summary", "Sort", focus, window, cx).w(SUMMARY_WIDTH);
        // Keep editing the latest request while the grid and counts show the applied view.
        if sorts != state.applied_query().sorts() {
            let label = "Sort changes pending";
            panel = panel.child(
                div()
                    .id("pending-sorts")
                    .role(Role::Status)
                    .aria_label(label)
                    .test_support()
                    .flex_none()
                    .px_2()
                    .py_1()
                    .text_secondary()
                    .text_color(crate::theme::GewuPalette::get(cx).muted_foreground)
                    .child(label),
            );
        }
        for (index, sort) in sorts.iter().enumerate() {
            let id = sort.column;
            let Some(column) = table
                .read(cx)
                .columns()
                .iter()
                .find(|c| c.id == id)
                .cloned()
            else {
                continue;
            };
            let raw = id.into_raw() as usize;
            let descending = sort.descending;
            let (direction, label) = if descending {
                (assets::ARROW_DOWN, "Descending, sort ascending")
            } else {
                (assets::ARROW_UP, "Ascending, sort descending")
            };
            panel = panel.child(
                Self::sort_rule(table, index, &column, window, cx)
                    .child(Self::sort_handle(
                        table,
                        index,
                        sorts.len(),
                        &column,
                        window,
                        cx,
                    ))
                    .child(div().flex_1().min_w_0().child(Self::sort_choice(
                        table,
                        Some(index),
                        choices.options(Some(id)),
                        window,
                        cx,
                    )))
                    .child(
                        compact::icon_button(("sort-direction", raw), label, direction, cx)
                            .on_click(window.listener_for(table, move |t, _, _, cx| {
                                t.set_direction(id, !descending, cx)
                            })),
                    )
                    .child(
                        compact::icon_button(
                            ("remove-sort", raw),
                            format!("Remove sort on {}", column.name),
                            assets::CLOSE,
                            cx,
                        )
                        .on_click(window.listener_for(
                            table,
                            move |t, _, w, cx| {
                                t.edit_sort(SortEdit::Remove(id), cx);
                                let emptied = t.session.requested().sorts().is_empty();
                                t.summary_edited(emptied, w, cx);
                            },
                        )),
                    ),
            );
        }
        if sorts.is_empty() {
            return panel
                .child(Self::sort_choice(
                    table,
                    None,
                    choices.options(None),
                    window,
                    cx,
                ))
                .into_any_element();
        }
        panel
            .child(compact::separator(window, cx))
            .child(Self::sort_choice(
                table,
                None,
                choices.options(None),
                window,
                cx,
            ))
            .child(
                compact::row_button("clear-sorts", "Clear All Sorting", cx)
                    .child("Clear All Sorting")
                    .on_click(window.listener_for(table, |t, _, w, cx| {
                        t.edit_sort(SortEdit::Clear, cx);
                        t.summary_edited(true, w, cx);
                    })),
            )
            .into_any_element()
    }

    /// A rule's priority, adjustable by dragging its row and by assistive technology.
    fn sort_handle(
        table: &Entity<Self>,
        index: usize,
        rules: usize,
        column: &gewu_core::ColumnInfo,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let colors = crate::theme::GewuPalette::get(cx);
        let id = column.id;
        let raw = id.into_raw() as usize;
        let focus = window
            .use_keyed_state(("sort-handle-focus", raw), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let ring = shows_focus(focus.is_focused(window), window)
            .then(|| ring(metrics::COMPACT_RADIUS, STRADDLE, colors.focus_ring));
        let mut handle = div()
            .id(("sort-handle", raw))
            .role(Role::Slider)
            .aria_label(format!("Sort priority of {}", column.name))
            .aria_value(format!("{} of {rules}", index + 1))
            .test_support()
            .track_focus(&focus.tab_index(0).tab_stop(true))
            .flex_none()
            .flex()
            .items_center()
            .gap_0p5()
            .h_menu_row()
            // Room for the focus ring beside the number, without moving what follows.
            .px_1()
            .mr_neg_1()
            .rounded_compact()
            .cursor(CursorStyle::OpenHand)
            .text_secondary()
            .text_color(colors.muted_foreground)
            .font_features(crate::theme::tabular_digits())
            .child(compact::icon(assets::GRIP_VERTICAL, cx))
            .child((index + 1).to_string())
            .children(ring);
        for (action, step) in [
            (AccessibleAction::Increment, -1),
            (AccessibleAction::Decrement, 1),
        ] {
            let table = table.downgrade();
            handle = handle.on_a11y_action(action, move |_, _, cx| {
                _ = table.update(cx, |t, cx| t.move_sort(id, step, cx));
            });
        }
        handle.into_any_element()
    }

    fn sort_choices(&self) -> SortChoices {
        SortChoices {
            columns: self
                .columns()
                .iter()
                .map(|column| Choice {
                    value: column.id,
                    label: column.name.clone().into(),
                })
                .collect(),
            used: self
                .session
                .requested()
                .sorts()
                .iter()
                .map(|s| s.column)
                .collect(),
        }
    }
}

/// The columns a rule can sort by: each column sorts at most once.
struct SortChoices {
    columns: Vec<Choice<ColumnId>>,
    used: HashSet<ColumnId>,
}

impl SortChoices {
    fn options(&self, current: Option<ColumnId>) -> Vec<Choice<ColumnId>> {
        self.columns
            .iter()
            .filter(|c| Some(c.value) == current || !self.used.contains(&c.value))
            .cloned()
            .collect()
    }
}
