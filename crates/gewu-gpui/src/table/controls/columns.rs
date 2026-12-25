//! The Columns dialog: showing, hiding and reordering columns. Hiding a column that a filter
//! or sort uses waits for the query that removes those conditions.
use std::collections::HashSet;

use gewu_app::ColumnEdit;
use gewu_core::{ColumnId, TextSearch};
use gpui_kit::{
    base::{
        self, CheckboxState, TestSupportExt,
        input::{InputAccessibility, InputEvent, InputState},
    },
    *,
};

use super::{ColumnDrag, Order, Panel, Preferences, TableView, button};
use crate::{
    actions::{MoveRuleEarlier, MoveRuleLater},
    keymap::context,
    table::columns::VisibleCol,
    ui::{Checkbox, assets, checkbox_row, compact, container, style::RoleStyles},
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

pub(super) struct ColumnList {
    pub(super) search: Entity<InputState>,
    filter: Option<gewu_core::Result<HashSet<ColumnId>>>,
    _events: Subscription,
    scroll: ScrollHandle,
    edge: base::AutoScroll,
}

impl ColumnList {
    fn matches(&self, id: ColumnId) -> bool {
        match &self.filter {
            None => true,
            Some(Ok(ids)) => ids.contains(&id),
            Some(Err(_)) => false,
        }
    }
}

pub(super) struct HideConfirmation {
    ids: HashSet<ColumnId>,
    skip_future: bool,
    /// Only a hide requested in the Columns dialog should return there.
    pub(super) return_to: Option<ColumnList>,
}

impl TableView {
    pub(crate) fn open_columns(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let search = cx.new(|cx| {
            let mut input =
                InputState::new(window, cx).placeholder(crate::ui::messages::FIND_COLUMN);
            input.set_accessibility(
                InputAccessibility::new(Some(Role::SearchInput))
                    .with_label(Some(crate::ui::messages::FIND_COLUMN.into())),
            );
            input
        });
        let events = cx.subscribe(&search, |table, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let query = input.read(cx).value();
                // Labels belong to the schema, so moving or hiding a column preserves its match.
                let filter = (!query.is_empty()).then(|| {
                    let search = TextSearch::new(&query)?;
                    Ok(table
                        .snapshot()
                        .columns()
                        .schema()
                        .iter()
                        .filter(|column| search.is_match(&column.name))
                        .map(|column| column.id)
                        .collect())
                });
                if let Some(list) = table.controls.columns_mut() {
                    list.filter = filter;
                    cx.notify();
                }
            }
        });
        let list = ColumnList {
            search,
            filter: None,
            _events: events,
            scroll: ScrollHandle::default(),
            edge: base::AutoScroll::default(),
        };
        self.open_panel(Panel::Columns(list), window, cx);
    }

    pub(super) fn columns_panel(
        &self,
        list: &ColumnList,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let matches: Vec<_> = self
            .columns()
            .visible_then_hidden()
            .filter(|(_, column)| list.matches(column.id))
            .collect();
        let matching: Vec<_> = matches.iter().map(|(_, column)| column.id).collect();
        let state =
            crate::ui::aggregate_state(matches.iter().map(|(position, _)| position.is_some()));
        let all_shown = state == CheckboxState::Checked;
        let all = crate::ui::checkbox_state(
            "all-columns",
            if list.filter.is_none() {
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
            .children(
                list.filter
                    .as_ref()
                    .and_then(|result| result.as_ref().err())
                    .map(|error| {
                        crate::ui::errors::inline_warning(crate::ui::errors::message(error))
                    }),
            )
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
                            .disabled(self.columns().is_in_source_order())
                            // Without a fill, its label aligns with the list above.
                            .ml(px(-8.))
                            .mr_auto()
                            .on_click(cx.listener(|t, _, _, cx| {
                                t.edit_columns(ColumnEdit::RestoreOrder, cx);
                            })),
                    )
                    .child(
                        button("close-dialog", "Done", true, cx).on_click(cx.listener(
                            |t, _, w, cx| {
                                t.dismiss_dialog(w, cx);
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
        let raw = id.index();
        let toggle = crate::ui::checkbox(
            ("toggle-column", raw),
            column.name.clone(),
            position.is_some(),
            cx,
            cx.listener(move |t, _, w, cx| {
                if t.columns().position(id).is_some() {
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
        let count = self.columns().len();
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
            .child(compact::icon(assets::GRIP_VERTICAL, cx));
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
                if let Some(from) = t.columns().position(drag.id)
                    && let Some(to) = t.columns().position(id)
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
        let (Some(position), Some(last)) = (self.columns().position(id), self.columns().last())
        else {
            return;
        };
        let count = self.columns().len();
        let targets = [
            ("Move Up", position.step(-1, count)),
            ("Move Down", position.step(1, count)),
            ("Move to Top", Some(VisibleCol::FIRST)),
            ("Move to Bottom", Some(last)),
        ];
        let weak = cx.weak_entity();
        let return_focus = self.menu_return_focus(window, cx);
        self.present_menu(at, return_focus, window, cx, |mut menu, _| {
            for (label, target) in targets {
                let target = target.filter(|&target| target != position);
                let table = weak.clone();
                menu = menu.item(
                    crate::ui::menu::item(label, target.is_some(), None).on_click(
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
    }

    fn hide_warning(&self, ids: &HashSet<ColumnId>) -> (String, String) {
        let names = |columns: &HashSet<ColumnId>| {
            self.columns()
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
        let conditions = self.session.conditions_on(ids);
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
                    if let Some(confirm) = t.controls.confirmation_mut() {
                        confirm.skip_future = !confirm.skip_future;
                    }
                    cx.notify();
                }),
            ))
            .child(
                container::footer()
                    .child(
                        button("cancel-hide", "Cancel", false, cx)
                            .on_click(cx.listener(|t, _, w, cx| t.dismiss_dialog(w, cx))),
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
        if let Some(list) = self.controls.columns_mut() {
            let delta = event
                .bounds
                .contains(&event.event.position)
                .then(|| base::AutoScroll::compute_delta(event.event.position.y, event.bounds))
                .flatten();
            list.edge.set(delta, cx, |delta, table, cx| {
                if let Some(list) = table.controls.columns_mut() {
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
        if let Some(list) = self.controls.columns_mut() {
            list.edge.stop();
        }
    }

    pub(super) fn dismiss_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(list) = self
            .controls
            .confirmation_mut()
            .and_then(|c| c.return_to.take())
        {
            self.open_panel(Panel::Columns(list), window, cx);
        } else if self.has_modal_panel() {
            self.close_panel(window, cx);
        }
    }

    pub(super) fn confirm_hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(confirmation) = self.controls.confirmation_mut() else {
            return;
        };
        if confirmation.skip_future {
            Preferences::update(cx, |p| p.skip_hide_warning = true);
        }
        let ids = std::mem::take(&mut confirmation.ids);
        self.dismiss_dialog(window, cx);
        self.edit_columns(ColumnEdit::Hide(ids), cx);
    }

    pub(super) fn request_hide(
        &mut self,
        ids: &[ColumnId],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids = ids.iter().copied().collect();
        if self.session.conditions_on(&ids).any() && !Preferences::get(cx).skip_hide_warning {
            let confirmation = HideConfirmation {
                ids,
                skip_future: false,
                return_to: None,
            };
            self.open_panel(Panel::ConfirmHide(confirmation), window, cx);
        } else {
            self.edit_columns(ColumnEdit::Hide(ids), cx);
        }
    }

    fn move_column(&mut self, id: ColumnId, by: isize, cx: &mut Context<Self>) {
        let Some(index) = self.columns().position(id) else {
            return;
        };
        let Some(target) = index.step(by, self.columns().len()) else {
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
        if !self.edit_columns(
            ColumnEdit::Move {
                from: from.index(),
                to: to.index(),
            },
            cx,
        ) {
            return;
        }
        if let Some(Panel::Columns(list)) = self.controls.panel() {
            // The list skips nonmatches and puts hidden columns after all shown columns.
            let row = if list.filter.is_none() {
                to.index()
            } else {
                self.columns()
                    .iter()
                    .take(to.index())
                    .filter(|column| list.matches(column.id))
                    .count()
            };
            list.scroll.scroll_to_item(row);
        }
    }
}
