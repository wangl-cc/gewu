//! The Columns dialog: showing, hiding and reordering columns. Hiding a column that a filter
//! or sort uses waits for the query that removes those conditions.
use std::collections::HashSet;

use gewu_core::ColumnId;
use gpui_kit::{
    assets::IconName,
    base::{
        self, CheckboxState, TestSupportExt,
        input::{InputAccessibility, InputEvent, InputState},
    },
    component::menu::PopupMenu,
    *,
};

use super::{ColumnDrag, Order, Panel, Preferences, TableView, button};
use crate::{
    actions::{MoveRuleEarlier, MoveRuleLater},
    keymap::context,
    table::columns::{ColumnEdit, VisibleCol},
    ui::{Checkbox, checkbox_row, compact, container, style::RoleStyles},
};

const GRIP_WIDTH: Pixels = px(14.);
const TYPE_WIDTH: Pixels = px(64.);

/// A row of the column list, with the handle's lane before its checkbox. The row for all
/// columns leaves that lane empty, so every checkbox lines up.
fn rule_row(raw: Option<usize>, checkbox: Checkbox) -> base::ObservedElement<Stateful<Div>> {
    let id = raw.map_or_else(
        || ElementId::from("all-columns-rule"),
        |raw| ("column-rule", raw).into(),
    );
    div()
        .id(id)
        .test_support()
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .pl(GRIP_WIDTH)
        .child(checkbox.flex_1())
}

fn matches_search(column: &gewu_core::ColumnInfo, query: &str) -> bool {
    query.is_empty() || column.name.to_lowercase().contains(query)
}

pub(super) struct ColumnList {
    pub(super) search: Entity<InputState>,
    _events: Subscription,
    scroll: ScrollHandle,
    edge: base::AutoScroll,
}

pub(super) struct HideConfirmation {
    ids: HashSet<ColumnId>,
    skip_future: bool,
    /// Only a hide requested in the Columns dialog should return there.
    return_to: Option<ColumnList>,
}

impl TableView {
    pub(crate) fn open_columns(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let search = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("Find column");
            input.set_accessibility(
                InputAccessibility::new(Some(Role::SearchInput))
                    .with_label(Some("Find column".into())),
            );
            input
        });
        let events = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        self.focus_panel(window, cx);
        self.controls.menu = None;
        self.controls.panel = Some(Panel::Columns(ColumnList {
            search,
            _events: events,
            scroll: ScrollHandle::default(),
            edge: base::AutoScroll::default(),
        }));
        cx.notify();
    }

    pub(super) fn columns_panel(
        &self,
        list: &ColumnList,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query = list.search.read(cx).value().to_lowercase();
        let mut matches = Vec::new();
        for (position, column) in self.data.columns.visible_then_hidden() {
            if matches_search(column, &query) {
                matches.push((position, column));
            }
        }
        let matching: Vec<_> = matches.iter().map(|(_, column)| column.id).collect();
        let state =
            crate::ui::aggregate_state(matches.iter().map(|(position, _)| position.is_some()));
        let all_shown = state == CheckboxState::Checked;
        let all = crate::ui::checkbox_state(
            "all-columns",
            if query.is_empty() {
                "All Columns"
            } else {
                crate::ui::messages::ALL_MATCHING
            },
            state,
            cx,
            cx.listener(move |t, _, w, cx| {
                if all_shown {
                    t.request_hide(&matching, w, cx);
                } else {
                    t.edit_columns(ColumnEdit::Show(matching.iter().copied().collect()), cx);
                }
            }),
        )
        .disabled(matches.is_empty());
        let mut rows = div()
            .id("column-list")
            .test_support()
            .track_scroll(&list.scroll)
            .on_drag_move(cx.listener(Self::scroll_column_drag))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|t, _, _, _| t.stop_column_scroll()),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|t, _, _, _| t.stop_column_scroll()),
            )
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col();
        for (position, column) in matches {
            rows = rows.child(self.column_rule(position, column, cx));
        }
        container::dialog("table-dialog", "Visible columns", window, cx)
            .child(crate::ui::search_input(
                "find-column",
                &list.search,
                window,
                cx,
            ))
            .child(
                div()
                    .id("column-selection")
                    .role(Role::Group)
                    .aria_label("Column selection")
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .flex_1()
                    .child(rule_row(None, checkbox_row(all, cx)))
                    .child(compact::separator(window, cx))
                    .child(rows),
            )
            .child(
                container::footer()
                    .child(
                        crate::ui::text_button("restore-column-order", "Restore Default Order", cx)
                            .disabled(self.data.columns.is_in_source_order())
                            .mr_auto()
                            .on_click(cx.listener(|t, _, _, cx| {
                                t.edit_columns(ColumnEdit::RestoreOrder, cx);
                            })),
                    )
                    .child(
                        button("close-dialog", "Done", true, cx).on_click(cx.listener(
                            |t, _, w, cx| {
                                t.close_panel(w, cx);
                            },
                        )),
                    ),
            )
            .into_any_element()
    }

    /// One column's row. A shown column is reordered by dragging, with its context menu, with
    /// Option-Up and Option-Down while its checkbox has focus, and by assistive technology on
    /// its handle.
    fn column_rule(
        &self,
        position: Option<VisibleCol>,
        column: &gewu_core::ColumnInfo,
        cx: &mut Context<Self>,
    ) -> base::ObservedElement<Stateful<Div>> {
        let colors = crate::theme::GewuPalette::get(cx);
        let id = column.id;
        let raw = id.into_raw() as usize;
        let toggle = crate::ui::checkbox(
            ("toggle-column", raw),
            column.name.clone(),
            position.is_some(),
            cx,
            cx.listener(move |t, _, w, cx| {
                if t.data.columns.position(id).is_some() {
                    t.request_hide(&[id], w, cx);
                } else {
                    t.edit_columns(ColumnEdit::Show([id].into()), cx);
                }
            }),
        )
        .flex_1()
        .min_w_0()
        .child(
            div()
                .ml_auto()
                .flex_none()
                .max_w(TYPE_WIDTH)
                .truncate()
                .text_secondary()
                .text_color(colors.muted_foreground)
                .child(column.display_type.clone()),
        );
        let Some(position) = position else {
            return rule_row(Some(raw), checkbox_row(toggle, cx));
        };
        let count = self.data.columns.len();
        let mut handle = div()
            .id(("column-grip", raw))
            .role(Role::Slider)
            .aria_label(format!("Position of {}", column.name))
            .aria_value(format!("{} of {count}", position.index() + 1))
            .test_support()
            .size_full()
            .flex()
            .items_center()
            .cursor(CursorStyle::OpenHand)
            .child(compact::icon(IconName::GripVertical, cx));
        for (action, step) in [
            (AccessibleAction::Increment, -1),
            (AccessibleAction::Decrement, 1),
        ] {
            let table = cx.weak_entity();
            handle = handle.on_a11y_action(action, move |_, _, cx| {
                _ = table.update(cx, |t, cx| t.move_column(id, step, cx));
            });
        }
        let payload = ColumnDrag {
            document: cx.entity_id(),
            order: Order::Columns,
            index: position.index(),
            id,
            name: column.name.clone().into(),
        };
        rule_row(Some(raw), checkbox_row(toggle, cx))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .w(GRIP_WIDTH)
                    .h_full()
                    .child(handle),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |t, event: &MouseDownEvent, window, cx| {
                    t.open_column_menu(id, event.position, window, cx);
                    cx.stop_propagation();
                }),
            )
            .on_drag(payload.clone(), |drag, _, _, cx| cx.new(|_| drag.clone()))
            .drag_over::<ColumnDrag>(move |style, drag, _, _| {
                payload.insertion_indicator(style, drag, colors.accent_ink)
            })
            .on_drop(cx.listener(move |t, drag: &ColumnDrag, _, cx| {
                if drag.document != cx.entity_id() || drag.order != Order::Columns {
                    return;
                }
                t.stop_column_scroll();
                if let Some(from) = t.data.columns.position(drag.id)
                    && let Some(to) = t.data.columns.position(id)
                {
                    t.reorder_column(from, to, cx);
                }
            }))
            .key_context(context::RULE)
            .on_action(cx.listener(move |t, _: &MoveRuleEarlier, _, cx| t.move_column(id, -1, cx)))
            .on_action(cx.listener(move |t, _: &MoveRuleLater, _, cx| t.move_column(id, 1, cx)))
    }

    fn open_column_menu(
        &mut self,
        id: ColumnId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(position), Some(last)) =
            (self.data.columns.position(id), self.data.columns.last())
        else {
            return;
        };
        let count = self.data.columns.len();
        let targets = [
            ("Move Up", position.step(-1, count)),
            ("Move Down", position.step(1, count)),
            ("Move to Top", Some(VisibleCol::FIRST)),
            ("Move to Bottom", Some(last)),
        ];
        let weak = cx.weak_entity();
        let return_focus = window
            .focused(cx)
            .or_else(|| self.controls.panel_focus.clone())
            .unwrap_or_else(|| self.focus.clone());
        let popup = PopupMenu::build(window, cx, |menu, _, _| {
            let mut menu = menu.action_context(return_focus);
            for (label, target) in targets {
                let target = target.filter(|&target| target != position);
                let table = weak.clone();
                menu = menu.item(
                    super::menus::menu_item(label, target.is_some(), None).on_click(
                        move |_, _, cx| {
                            let Some(target) = target else {
                                return;
                            };
                            let _ =
                                table.update(cx, |t, cx| t.reorder_column(position, target, cx));
                        },
                    ),
                );
            }
            menu
        });
        self.present_menu(popup, at, window, cx);
    }

    fn hide_warning(&self, ids: &HashSet<ColumnId>) -> (String, String) {
        let names = |columns: &HashSet<ColumnId>| {
            self.data
                .columns
                .iter()
                .filter(|c| columns.contains(&c.id))
                .map(|c| format!("“{}”", c.name))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let title = if ids.len() == 1 {
            format!("Hide {}?", names(ids))
        } else {
            format!("Hide {}?", crate::counted(ids.len() as u64, "column"))
        };
        let target = |columns: &HashSet<ColumnId>| {
            if ids.len() == 1 {
                "this column".to_owned()
            } else {
                names(columns)
            }
        };
        let conditions = self.data.conditions_on(ids);
        let filters = &conditions.filtered;
        let sorts = &conditions.sorted;
        let message = if !conditions.any() {
            // A pending query can fail while the confirmation is open.
            "There are no longer any filters or sorts to remove.".to_owned()
        } else if filters == sorts {
            format!("This removes filtering and sorting on {}.", target(filters))
        } else if filters.is_empty() {
            format!("This removes sorting on {}.", target(sorts))
        } else if sorts.is_empty() {
            format!("This removes filtering on {}.", target(filters))
        } else {
            format!(
                "This removes filtering on {} and sorting on {}.",
                names(filters),
                names(sorts)
            )
        };
        (title, message)
    }

    pub(super) fn hide_confirmation(
        &self,
        confirmation: &HideConfirmation,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, message) = self.hide_warning(&confirmation.ids);
        container::dialog("table-dialog", title, window, cx)
            .child(
                div()
                    .id("hide-explanation")
                    .role(Role::Label)
                    .aria_label(message.clone())
                    .test_support()
                    .child(message),
            )
            .child(crate::ui::checkbox(
                "skip-hide-warning",
                "Don’t ask again",
                confirmation.skip_future,
                cx,
                cx.listener(|t, _, _, cx| {
                    if let Some(Panel::ConfirmHide(confirm)) = &mut t.controls.panel {
                        confirm.skip_future = !confirm.skip_future;
                    }
                    cx.notify();
                }),
            ))
            .child(
                container::footer()
                    .child(
                        button("cancel-hide", "Cancel", false, cx)
                            .on_click(cx.listener(|t, _, w, cx| t.dismiss_hide(w, cx))),
                    )
                    .child(
                        button("confirm-hide", "Hide", true, cx)
                            .on_click(cx.listener(|t, _, w, cx| t.confirm_hide(w, cx))),
                    ),
            )
            .into_any_element()
    }

    fn scroll_column_drag(
        &mut self,
        event: &DragMoveEvent<ColumnDrag>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let drag = event.drag(cx);
        if drag.document != cx.entity_id() || drag.order != Order::Columns {
            return;
        }
        if let Some(Panel::Columns(list)) = &mut self.controls.panel {
            let delta = event
                .bounds
                .contains(&event.event.position)
                .then(|| base::AutoScroll::compute_delta(event.event.position.y, event.bounds))
                .flatten();
            list.edge.set(delta, cx, |delta, table, cx| {
                if let Some(Panel::Columns(list)) = &mut table.controls.panel {
                    let mut offset = list.scroll.offset();
                    let next = (offset.y - delta).clamp(-list.scroll.max_offset().y, px(0.));
                    if offset.y == next {
                        list.edge.stop();
                    } else {
                        offset.y = next;
                        list.scroll.set_offset(offset);
                        cx.notify();
                    }
                }
            });
        }
    }

    fn stop_column_scroll(&mut self) {
        if let Some(Panel::Columns(list)) = &mut self.controls.panel {
            list.edge.stop();
        }
    }

    pub(super) fn dismiss_hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Panel::ConfirmHide(confirm)) = &mut self.controls.panel else {
            return;
        };
        if let Some(list) = confirm.return_to.take() {
            self.controls.panel = Some(Panel::Columns(list));
            self.focus_panel(window, cx);
            cx.notify();
        } else {
            self.close_panel(window, cx);
        }
    }

    pub(super) fn confirm_hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Panel::ConfirmHide(confirmation)) = &mut self.controls.panel else {
            return;
        };
        if confirmation.skip_future {
            Preferences::update(cx, |p| p.skip_hide_warning = true);
        }
        let ids = std::mem::take(&mut confirmation.ids);
        self.dismiss_hide(window, cx);
        self.edit_columns(ColumnEdit::Hide(ids), cx);
    }

    pub(super) fn request_hide(
        &mut self,
        ids: &[ColumnId],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids = ids.iter().copied().collect();
        if self.data.conditions_on(&ids).any() && !Preferences::get(cx).skip_hide_warning {
            let return_to = match self.controls.panel.take() {
                Some(Panel::Columns(list)) => Some(list),
                _ => None,
            };
            self.controls.menu = None;
            self.controls.panel = Some(Panel::ConfirmHide(HideConfirmation {
                ids,
                skip_future: false,
                return_to,
            }));
            self.focus_panel(window, cx);
            cx.notify();
        } else {
            self.edit_columns(ColumnEdit::Hide(ids), cx);
        }
    }

    fn move_column(&mut self, id: ColumnId, by: isize, cx: &mut Context<Self>) {
        let Some(index) = self.data.columns.position(id) else {
            return;
        };
        let Some(target) = index.step(by, self.data.columns.len()) else {
            return;
        };
        self.reorder_column(index, target, cx);
    }

    pub(in crate::table) fn reorder_column(
        &mut self,
        from: VisibleCol,
        to: VisibleCol,
        cx: &mut Context<Self>,
    ) {
        if !self.edit_columns(ColumnEdit::Move { from, to }, cx) {
            return;
        }
        if let Some(Panel::Columns(list)) = &self.controls.panel {
            // The list skips nonmatches and puts hidden columns after all shown columns.
            let query = list.search.read(cx).value().to_lowercase();
            let row = if query.is_empty() {
                to.index()
            } else {
                self.data
                    .columns
                    .iter()
                    .take(to.index())
                    .filter(|column| matches_search(column, &query))
                    .count()
            };
            list.scroll.scroll_to_item(row);
        }
    }
}
