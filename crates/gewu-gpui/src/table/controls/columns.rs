//! The Columns dialog: showing, hiding and reordering columns. Hiding a column that a filter
//! or sort uses waits for the query that removes those conditions.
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

use super::{Cell, ColumnDrag, Order, Panel, Preferences, Selection, TableView, button};
use crate::{
    actions::{MoveRuleEarlier, MoveRuleLater, RULE_CONTEXT},
    table::{
        columns::{TableColumns, VisibleCol},
        data::TableQuery,
    },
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

fn uses_column(query: &TableQuery, id: ColumnId) -> bool {
    query.filters.iter().any(|filter| filter.column == id)
        || query.sorts.iter().any(|sort| sort.column == id)
}

fn matches_search(column: &gewu_core::ColumnInfo, query: &str) -> bool {
    query.is_empty() || column.name.to_lowercase().contains(query)
}

#[derive(Default)]
pub(super) struct ColumnListScroll {
    scroll: ScrollHandle,
    edge: base::AutoScroll,
}

pub(super) struct HideConfirmation {
    ids: Vec<ColumnId>,
    skip_future: bool,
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
        self.controls.panel = Some(Panel::Columns {
            search,
            _events: events,
            confirm: None,
            list: ColumnListScroll::default(),
        });
        cx.notify();
    }

    pub(super) fn columns_panel(
        &self,
        search: &Entity<InputState>,
        confirm: Option<&HideConfirmation>,
        list: &ColumnListScroll,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(confirmation) = confirm {
            return self.hide_confirmation(confirmation, window, cx);
        }
        let query = search.read(cx).value().to_lowercase();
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
                    t.set_visible(&matching, true, cx);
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
            .child(crate::ui::search_input("find-column", search, window, cx))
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
                                if t.change_columns(true, TableColumns::restore_source_order, cx) {
                                    cx.notify();
                                }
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
                    t.set_visible(&[id], true, cx);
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
            .key_context(RULE_CONTEXT)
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

    fn hide_confirmation(
        &self,
        confirmation: &HideConfirmation,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let names = self
            .data
            .columns
            .iter()
            .filter(|c| confirmation.ids.contains(&c.id))
            .map(|c| format!("“{}”", c.name))
            .collect::<Vec<_>>();
        let conditions = [self.requested_query(), self.data.query().as_ref()];
        let sorted = conditions
            .iter()
            .any(|q| q.sorts.iter().any(|s| confirmation.ids.contains(&s.column)));
        let filtered = conditions.iter().any(|q| {
            q.filters
                .iter()
                .any(|f| confirmation.ids.contains(&f.column))
        });
        let removed = match (sorted, filtered) {
            (true, true) => "filtering and sorting",
            (true, false) => "sorting",
            _ => "filtering",
        };
        let (title, message) = if let [name] = names.as_slice() {
            (
                format!("Hide {name}?"),
                format!("This removes {removed} on this column."),
            )
        } else {
            (
                format!("Hide {}?", crate::counted(names.len() as u64, "column")),
                format!("This removes {removed} on {}.", names.join(", ")),
            )
        };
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
                    if let Some(Panel::Columns {
                        confirm: Some(confirm),
                        ..
                    }) = &mut t.controls.panel
                    {
                        confirm.skip_future = !confirm.skip_future;
                    }
                    cx.notify();
                }),
            ))
            .child(
                container::footer()
                    .child(
                        button("cancel-hide", "Cancel", false, cx)
                            .on_click(cx.listener(|t, _, w, cx| t.cancel_hide(w, cx))),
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
        if let Some(Panel::Columns { list, .. }) = &mut self.controls.panel {
            let delta = event
                .bounds
                .contains(&event.event.position)
                .then(|| base::AutoScroll::compute_delta(event.event.position.y, event.bounds))
                .flatten();
            list.edge.set(delta, cx, |delta, table, cx| {
                if let Some(Panel::Columns { list, .. }) = &mut table.controls.panel {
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
        if let Some(Panel::Columns { list, .. }) = &mut self.controls.panel {
            list.edge.stop();
        }
    }

    pub(super) fn cancel_hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Panel::Columns { confirm, .. }) = &mut self.controls.panel {
            *confirm = None;
        }
        self.focus_panel(window, cx);
        cx.notify();
    }

    pub(super) fn confirm_hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Panel::Columns { confirm, .. }) = &mut self.controls.panel else {
            return;
        };
        let Some(confirmation) = confirm.take() else {
            return;
        };
        if confirmation.skip_future {
            Preferences::update(cx, |p| p.skip_hide_warning = true);
        }
        self.set_visible(&confirmation.ids, false, cx);
        self.focus_panel(window, cx);
        cx.notify();
    }

    pub(super) fn request_hide(
        &mut self,
        ids: &[ColumnId],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.hiding_clears_conditions(ids) && !Preferences::get(cx).skip_hide_warning {
            if let Some(Panel::Columns { confirm, .. }) = &mut self.controls.panel {
                *confirm = Some(HideConfirmation {
                    ids: ids.to_owned(),
                    skip_future: false,
                });
                self.focus_panel(window, cx);
                cx.notify();
            }
        } else {
            self.set_visible(ids, false, cx);
        }
    }

    fn hiding_clears_conditions(&self, ids: &[ColumnId]) -> bool {
        ids.iter().any(|&id| {
            uses_column(self.data.query(), id) || uses_column(self.requested_query(), id)
        })
    }

    fn set_visible(&mut self, ids: &[ColumnId], visible: bool, cx: &mut Context<Self>) {
        if visible {
            self.controls.pending_hides.retain(|id| !ids.contains(id));
        } else if self.hiding_clears_conditions(ids) {
            self.controls.pending_hides.extend(ids);
            self.edit_query(cx, |query| {
                query.filters.retain(|f| !ids.contains(&f.column));
                query.sorts.retain(|s| !ids.contains(&s.column));
            });
            return;
        }
        self.change_columns(
            false,
            |columns| columns.set_visible(ids.iter().copied().collect(), visible),
            cx,
        );
        cx.notify();
    }

    pub(in crate::table) fn apply_pending_hides(&mut self, cx: &mut Context<Self>) -> bool {
        let mut ids = std::mem::take(&mut self.controls.pending_hides);
        if ids.is_empty() {
            return false;
        }
        // A subsequent edit can restore a condition before the cleanup query finishes.
        ids.retain(|&id| !uses_column(self.data.query(), id));
        self.update_columns(false, |columns| columns.set_visible(ids, false), cx)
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
        if !self.change_columns(true, |columns| columns.move_to(from, to), cx) {
            return;
        }
        if let Some(Panel::Columns { list, search, .. }) = &self.controls.panel {
            // The list skips nonmatches and puts hidden columns after all shown columns.
            let query = search.read(cx).value().to_lowercase();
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
        cx.notify();
    }

    fn change_columns(
        &mut self,
        reordered: bool,
        update: impl FnOnce(&mut TableColumns) -> bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.update_columns(reordered, update, cx) {
            return false;
        }
        self.grid_changed(cx);
        true
    }

    fn update_columns(
        &mut self,
        reordered: bool,
        update: impl FnOnce(&mut TableColumns) -> bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let selected = self.grid.selection().map(|s| {
            (
                s,
                self.data.columns[s.anchor.column].id,
                self.data.columns[s.head.column].id,
            )
        });
        if !update(&mut self.data.columns) {
            return false;
        }
        let columns = &self.data.columns;
        if self
            .filter_panel_column()
            .is_some_and(|id| columns.position(id).is_none())
        {
            self.controls.panel = None;
        }
        let selection = selected
            .filter(|_| !columns.is_empty())
            .map(|(s, anchor, head)| {
                let relocate = |cell: Cell, id| Cell {
                    column: columns.position(id).unwrap_or(VisibleCol::FIRST),
                    ..cell
                };
                Selection {
                    anchor: relocate(s.anchor, anchor),
                    head: relocate(s.head, head),
                }
            });
        self.set_selection(selection, cx);
        self.sync_find_columns(reordered, cx);
        true
    }
}
