//! The Sort drawer and the status bar's sort summary: adding, replacing, reversing and reordering
//! sort rules.
use std::collections::HashSet;

use gewu_core::{ColumnId, ColumnSort};
use gpui_kit::{
    assets::IconName,
    base::{self, TestSupportExt},
    component::menu::PopupMenu,
    prelude::FluentBuilder,
    *,
};

use super::{ColumnDrag, Drawer, Order, TableView, button};
use crate::{
    actions::{MoveRuleEarlier, MoveRuleLater},
    panels::choice::{Choice, ChoiceField, ChoiceStyle, column_labels},
    ui::compact,
};

impl TableView {
    pub(crate) fn open_sort(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_panel(window, cx);
        self.controls.drawer = Some(Drawer::Sort { summary: false });
        self.controls.menu = None;
        cx.notify();
    }

    pub(super) fn change_sorts(
        &mut self,
        edit: impl FnOnce(&mut Vec<ColumnSort>),
        cx: &mut Context<Self>,
    ) {
        self.edit_query(cx, |query| edit(&mut query.sorts));
    }

    pub(super) fn set_direction(&mut self, id: ColumnId, descending: bool, cx: &mut Context<Self>) {
        self.change_sorts(
            |sorts| {
                if let Some(s) = sorts.iter_mut().find(|s| s.column == id) {
                    s.descending = descending;
                } else {
                    sorts.push(ColumnSort {
                        column: id,
                        descending,
                    });
                }
            },
            cx,
        );
    }

    fn move_sort(&mut self, id: ColumnId, by: isize, cx: &mut Context<Self>) {
        self.change_sorts(
            |sorts| {
                if let Some(index) = sorts.iter().position(|s| s.column == id)
                    && let Some(target) = index.checked_add_signed(by).filter(|i| *i < sorts.len())
                {
                    sorts.swap(index, target);
                }
            },
            cx,
        );
    }

    fn sort_choice(
        &self,
        priority: Option<usize>,
        style: ChoiceStyle,
        options: Vec<Choice<ColumnId>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let replacing = priority
            .and_then(|i| self.requested_query().sorts.get(i))
            .map(|rule| rule.column);

        let pick = cx.listener(move |t, selected: &ColumnId, _, cx| {
            let selected = *selected;
            t.change_sorts(
                |rules| {
                    if rules.iter().any(|r| r.column == selected) {
                        return;
                    }
                    if let Some(index) = priority {
                        if let Some(rule) = rules.get_mut(index) {
                            rule.column = selected;
                        }
                    } else {
                        rules.push(ColumnSort {
                            column: selected,
                            descending: false,
                        });
                    }
                },
                cx,
            );
        });
        ChoiceField {
            id: priority.map_or_else(
                || ElementId::from("add-sort"),
                |index| ("sort-column", index).into(),
            ),
            style,
            label: match (replacing, style) {
                (Some(_), _) => "Sort column",
                (None, ChoiceStyle::Field) => "Add sort column…",
                (None, ChoiceStyle::Row) => "Add Column…",
            },
            options,
            selected: replacing,
            searchable: true,
        }
        .element(window, cx, pick)
    }

    fn sort_direction(
        &self,
        id: ColumnId,
        descending: bool,
        cx: &mut Context<Self>,
    ) -> base::Button {
        let raw = id.into_raw() as usize;
        let (text, accessible) = if descending {
            ("▼ Desc", "Sort descending")
        } else {
            ("▲ Asc", "Sort ascending")
        };
        button(("sort-direction", raw), text, false, cx)
            .accessibility_label(accessible)
            .w(px(68.))
            .on_click(cx.listener(move |t, _, _, cx| t.set_direction(id, !descending, cx)))
    }

    /// One rule's row: dragging, the context menu and the keyboard reorder it.
    fn sort_rule(
        &self,
        index: usize,
        column: &gewu_core::ColumnInfo,
        cx: &mut Context<Self>,
    ) -> base::ObservedElement<Stateful<Div>> {
        let colors = crate::theme::GewuPalette::get(cx);
        let id = column.id;
        let payload = ColumnDrag {
            document: cx.entity_id(),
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
                cx.listener(move |t, event: &MouseDownEvent, window, cx| {
                    let Some(at) = t
                        .requested_query()
                        .sorts
                        .iter()
                        .position(|s| s.column == id)
                    else {
                        return;
                    };
                    let len = t.requested_query().sorts.len();
                    let weak = cx.weak_entity();
                    let return_focus = window
                        .focused(cx)
                        .or_else(|| t.controls.panel_focus.clone())
                        .unwrap_or_else(|| t.focus.clone());
                    let popup = PopupMenu::build(window, cx, |menu, _, _| {
                        let mut menu = menu.action_context(return_focus);
                        for (label, step, enabled) in
                            [("Move Up", -1, at > 0), ("Move Down", 1, at + 1 < len)]
                        {
                            let table = weak.clone();
                            menu =
                                menu.item(super::menus::menu_item(label, enabled, None).on_click(
                                    move |_, _, cx| {
                                        let _ = table.update(cx, |t, cx| t.move_sort(id, step, cx));
                                    },
                                ));
                        }
                        menu
                    });
                    t.present_menu(popup, event.position, window, cx);
                    cx.stop_propagation();
                }),
            )
            .on_drag(payload.clone(), |drag, _, _, cx| cx.new(|_| drag.clone()))
            .drag_over::<ColumnDrag>(move |style, drag, _, _| {
                payload.insertion_indicator(style, drag, colors.accent)
            })
            .on_drop(cx.listener(move |t, drag: &ColumnDrag, _, cx| {
                if drag.document != cx.entity_id() || drag.order != Order::Sorting {
                    return;
                }
                t.change_sorts(
                    |rules| {
                        if let (Some(from), Some(to)) = (
                            rules.iter().position(|r| r.column == drag.id),
                            rules.iter().position(|r| r.column == id),
                        ) {
                            let rule = rules.remove(from);
                            rules.insert(to, rule);
                        }
                    },
                    cx,
                );
            }))
            .key_context("GewuSortRule")
            .on_action(cx.listener(move |t, _: &MoveRuleEarlier, _, cx| t.move_sort(id, -1, cx)))
            .on_action(cx.listener(move |t, _: &MoveRuleLater, _, cx| t.move_sort(id, 1, cx)))
    }

    pub(super) fn sort_panel(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let colors = crate::theme::GewuPalette::get(cx);
        let mut panel = self.drawer("Sort", window, cx);
        let sorts = &self.requested_query().sorts;
        let choices = self.sort_choices();
        let mut rows = div()
            .id("sort-list")
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1();
        for (index, sort) in sorts.iter().enumerate() {
            let id = sort.column;
            let Some(col) = self.data.columns.iter().find(|c| c.id == id) else {
                continue;
            };
            let raw = id.into_raw() as usize;
            let descending = sort.descending;
            let row = self
                .sort_rule(index, col, cx)
                .child(
                    div()
                        .flex_none()
                        .w(px(24.))
                        .font_features(crate::theme::tabular_digits())
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .cursor(CursorStyle::OpenHand)
                        .child(format!("⠿ {}", index + 1)),
                )
                .child(div().flex_1().min_w_0().child(self.sort_choice(
                    Some(index),
                    ChoiceStyle::Field,
                    choices.options(Some(id)),
                    window,
                    cx,
                )))
                .child(self.sort_direction(id, descending, cx))
                .when(sorts.len() > 1, |row| {
                    row.child(
                        super::icon_button(("earlier-sort", raw), "Move rule earlier", "↑", cx)
                            .disabled(index == 0)
                            .on_click(cx.listener(move |t, _, _, cx| t.move_sort(id, -1, cx))),
                    )
                    .child(
                        super::icon_button(("later-sort", raw), "Move rule later", "↓", cx)
                            .disabled(index + 1 == sorts.len())
                            .on_click(cx.listener(move |t, _, _, cx| t.move_sort(id, 1, cx))),
                    )
                })
                .child(
                    super::icon_button(("remove-sort", raw), "Remove rule", "×", cx).on_click(
                        cx.listener(move |t, _, _, cx| {
                            t.change_sorts(|s| s.retain(|r| r.column != id), cx)
                        }),
                    ),
                );
            rows = rows.child(row);
        }
        panel = panel.child(rows);
        let add_row = self.sort_choice(None, ChoiceStyle::Field, choices.options(None), window, cx);
        if sorts.is_empty() {
            panel = panel.child(add_row);
        } else {
            panel = panel.child(
                div()
                    .pt_2()
                    .border_t(px(1. / window.scale_factor()))
                    .border_color(colors.border)
                    .child(add_row),
            );
        }
        let mut footer = super::footer();
        if !sorts.is_empty() {
            footer = footer.child(
                button("clear-sorts", "Clear sorting", false, cx)
                    .on_click(cx.listener(|t, _, _, cx| t.change_sorts(Vec::clear, cx))),
            );
        }
        panel
            .child(footer.child(self.close_button("Done", cx)))
            .into_any_element()
    }

    /// The status bar's compact sort editor.
    pub(super) fn sort_summary(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let sorts = &self.requested_query().sorts;
        let choices = self.sort_choices();
        let mut panel = self
            .summary_surface("sort-summary", "Sort", window, cx)
            .w(px(280.));
        for (index, sort) in sorts.iter().enumerate() {
            let id = sort.column;
            let Some(column) = self.data.columns.iter().find(|c| c.id == id) else {
                continue;
            };
            let raw = id.into_raw() as usize;
            let descending = sort.descending;
            let (direction, label) = if descending {
                (IconName::ArrowDownWideNarrow, "Descending, sort ascending")
            } else {
                (IconName::ArrowUpNarrowWide, "Ascending, sort descending")
            };
            panel = panel.child(
                self.sort_rule(index, column, cx)
                    .child(self.sort_handle(index, sorts.len(), column, cx))
                    .child(div().flex_1().min_w_0().child(self.sort_choice(
                        Some(index),
                        ChoiceStyle::Row,
                        choices.options(Some(id)),
                        window,
                        cx,
                    )))
                    .child(
                        compact::icon_button(("sort-direction", raw), label, direction, cx)
                            .on_click(
                                cx.listener(move |t, _, _, cx| {
                                    t.set_direction(id, !descending, cx)
                                }),
                            ),
                    )
                    .child(
                        compact::icon_button(
                            ("remove-sort", raw),
                            format!("Remove sort on {}", column.name),
                            IconName::X,
                            cx,
                        )
                        .on_click(cx.listener(move |t, _, w, cx| {
                            t.change_sorts(|s| s.retain(|r| r.column != id), cx);
                            let emptied = t.requested_query().sorts.is_empty();
                            t.summary_edited(emptied, w, cx);
                        })),
                    ),
            );
        }
        panel
            .child(compact::separator(window, cx))
            .child(self.sort_choice(None, ChoiceStyle::Row, choices.options(None), window, cx))
            .child(
                compact::row_button("clear-sorts", "Clear All Sorting", cx)
                    .child("Clear All Sorting")
                    .on_click(cx.listener(|t, _, w, cx| {
                        t.change_sorts(Vec::clear, cx);
                        t.summary_edited(true, w, cx);
                    })),
            )
            .into_any_element()
    }

    /// A rule's priority, adjustable by dragging its row and by assistive technology.
    fn sort_handle(
        &self,
        index: usize,
        rules: usize,
        column: &gewu_core::ColumnInfo,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = crate::theme::GewuPalette::get(cx);
        let id = column.id;
        let mut handle = div()
            .id(("sort-handle", id.into_raw() as usize))
            .role(Role::Slider)
            .aria_label(format!("Sort priority of {}", column.name))
            .aria_value(format!("{} of {rules}", index + 1))
            .tab_index(0)
            .focus_visible(move |s| s.shadow(colors.focus_shadows()))
            .test_support()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .h(px(compact::ROW_HEIGHT))
            .pl_1()
            .rounded(px(5.))
            .cursor(CursorStyle::OpenHand)
            .text_size(px(11.))
            .text_color(colors.muted_foreground)
            .font_features(crate::theme::tabular_digits())
            .child(compact::icon(IconName::GripVertical, cx))
            .child((index + 1).to_string());
        for (action, step) in [
            (AccessibleAction::Increment, -1),
            (AccessibleAction::Decrement, 1),
        ] {
            let table = cx.weak_entity();
            handle = handle.on_a11y_action(action, move |_, _, cx| {
                _ = table.update(cx, |t, cx| t.move_sort(id, step, cx));
            });
        }
        handle.into_any_element()
    }

    fn sort_choices(&self) -> SortChoices {
        SortChoices {
            columns: column_labels(self.data.columns.iter(), None)
                .map(|(value, label)| Choice { value, label })
                .collect(),
            used: self
                .requested_query()
                .sorts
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
