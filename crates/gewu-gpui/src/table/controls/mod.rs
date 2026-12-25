//! Document controls operate on stable column identities and the displayed view snapshot.
use std::{cell::Cell as ValueCell, rc::Rc};

use gewu_core::{ColumnId, SourceRow};
use gpui_kit::{base, *};
pub(super) use overlays::Controls;

use super::{Cell, Layout, Selection, TableEvent, TableView, columns::VisibleCol};
use crate::{
    panels::{FilterEditor, FilterEvent},
    preferences::Preferences,
    ui::{button, container},
};

mod columns;
mod menus;
mod overlays;
mod sorting;
mod status;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    Columns,
    Sorting,
}

#[derive(Clone)]
struct ColumnDrag {
    document: EntityId,
    order: Order,
    /// The row's position in the dragged list (visible order or sort priority), which
    /// places the insertion marker above or below a target row.
    index: usize,
    id: ColumnId,
    name: SharedString,
}
impl ColumnDrag {
    fn insertion_indicator(
        &self,
        style: StyleRefinement,
        dragged: &Self,
        color: Hsla,
    ) -> StyleRefinement {
        if dragged.document != self.document
            || dragged.order != self.order
            || dragged.index == self.index
        {
            return style;
        }
        if dragged.index < self.index {
            style.border_b_2().border_color(color)
        } else {
            style.border_t_2().border_color(color)
        }
    }
}

impl Render for ColumnDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = crate::theme::GewuPalette::get(cx);
        div()
            .px_2()
            .py_1()
            .bg(colors.surface)
            .text_color(colors.foreground)
            .child(self.name.clone())
    }
}

enum PopoverTarget {
    Point(Point<Pixels>),
    Header(Rc<ValueCell<Point<Pixels>>>),
}

enum Panel {
    Filter {
        column: ColumnId,
        editor: Entity<FilterEditor>,
        _events: Subscription,
    },
    Columns(columns::ColumnList),
    ConfirmHide(columns::HideConfirmation),
    Sort,
    Filters,
    Cell {
        anchor: Point<Pixels>,
        value: Option<SharedString>,
    },
}

impl TableView {
    pub(super) fn set_selection(&mut self, selection: Option<Selection>, cx: &mut Context<Self>) {
        self.follow_find = false;
        self.apply_selection(selection, cx);
    }

    pub(super) fn apply_selection(&mut self, selection: Option<Selection>, cx: &mut Context<Self>) {
        if self.grid.select(selection) {
            cx.emit(TableEvent::SelectionChanged);
        }
    }

    /// Select and reveal the displayed cell of `row` in `column`, giving a distant record
    /// context. Returns whether the row and column are displayed.
    pub(crate) fn reveal_source_cell(
        &mut self,
        row: SourceRow,
        column: ColumnId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let layout = self.layout(cx);
        let Some(cell) = self
            .view()
            .display_row_for_source(row)
            .and_then(|display| self.display_cell(display, column))
        else {
            return false;
        };
        self.set_selection(Some(Selection::single(cell)), cx);
        self.grid.center_if_outside(cell.row.0);
        self.reveal(cell, &layout);
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    /// The column and source row of a single selected cell, independent of column order.
    pub(crate) fn selected_source_cell(&self) -> Option<(ColumnId, SourceRow)> {
        let selection = self.grid.selection().filter(|s| s.is_single())?;
        let column = self.columns().get(selection.head.column)?.id;
        let row = self.view().source_row_at(selection.head.row)?;
        Some((column, row))
    }

    pub(crate) fn selected_column(&self) -> Option<ColumnId> {
        let column = self
            .grid
            .selection()
            .map_or(VisibleCol::FIRST, |s| s.head.column);
        self.columns().get(column).map(|column| column.id)
    }

    pub(crate) fn filter_column(
        &mut self,
        id: ColumnId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(column) = self.columns().iter().find(|c| c.id == id).cloned() else {
            return;
        };
        let snapshot = self.snapshot().applied();
        let requested_filter = self.session.requested().filter(id);
        let editor = cx.new(|cx| FilterEditor::new(snapshot, column, requested_filter, window, cx));
        let events = cx.subscribe_in(
            &editor,
            window,
            |table, _, event: &FilterEvent, window, cx| {
                table.close_panel(window, cx);
                if let FilterEvent::Apply(id, filter) = event {
                    table.set_filter(*id, filter.clone(), cx);
                }
            },
        );
        self.open_panel(
            Panel::Filter {
                column: id,
                editor,
                _events: events,
            },
            window,
            cx,
        );
    }

    pub(super) fn filter_panel_column(&self) -> Option<ColumnId> {
        match self.controls.panel() {
            Some(Panel::Filter { column, .. }) => Some(*column),
            _ => None,
        }
    }

    pub(super) fn filter_anchor(&self, column: ColumnId, layout: &Layout) -> Point<Pixels> {
        let center = layout
            .clipped_columns()
            .find(|laid| {
                self.columns()
                    .get(laid.column)
                    .is_some_and(|c| c.id == column)
            })
            .map(|laid| laid.x + laid.width / 2.)
            .unwrap_or_else(
                || match (layout.columns.last(), self.columns().position(column)) {
                    (Some(last), Some(position)) if position > last.column => layout.body_right(),
                    _ => layout.gutter,
                },
            );
        layout.bounds.origin + point(px(center), px(super::HEADER_HEIGHT))
    }

    pub(super) fn panel(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        filter_anchor: Option<Rc<ValueCell<Point<Pixels>>>>,
    ) -> Vec<AnyElement> {
        let mut elements = Vec::new();
        if let Some(menu) = self.controls.menu() {
            elements.push(menu.element(window, cx));
        }
        let Some(overlays::OpenPanel { content, focus }) = self.controls.active_panel() else {
            return elements;
        };
        let panel = match content {
            Panel::Filter { editor, .. } => editor.clone().into_any_element(),
            Panel::Columns(list) => self.columns_panel(list, window, cx),
            Panel::ConfirmHide(confirm) => self.hide_confirmation(confirm, window, cx),
            Panel::Cell { value, .. } => self.cell_panel(value.as_ref(), window, cx),
            // The status-bar triggers own the geometry of their popups.
            Panel::Filters | Panel::Sort => return elements,
        };
        let entity = cx.weak_entity();
        let target = match content {
            Panel::Cell { anchor, .. } => Some(PopoverTarget::Point(*anchor)),
            _ => filter_anchor.map(PopoverTarget::Header),
        };
        let overlay = if let Some(target) = target {
            let popup = div()
                .id("table-popover")
                .track_focus(focus)
                .occlude()
                .on_mouse_down_out(cx.listener(|table, _, window, cx| {
                    if !base::GlobalState::is_in_deferred_context(cx) {
                        table.close_panel(window, cx);
                        return;
                    }
                    // Display options can reach past the panel that opened them. A press
                    // outside them closes them during this event, so decide after it.
                    cx.defer_in(window, |table, window, cx| {
                        if !base::GlobalState::is_in_deferred_context(cx) {
                            table.close_panel(window, cx);
                        }
                    });
                }))
                .child(panel);
            let popup = match target {
                PopoverTarget::Point(at) => {
                    container::placed(popup, Anchor::TopLeft, at).into_any_element()
                }
                PopoverTarget::Header(anchor) => {
                    // Resolve against this frame's grid, after measuring and clipping its headers.
                    canvas(
                        move |_, window, cx| {
                            let mut popup =
                                container::placed(popup, Anchor::TopCenter, anchor.get())
                                    .into_any_element();
                            popup.prepaint_as_root(
                                Point::default(),
                                window.viewport_size().into(),
                                window,
                                cx,
                            );
                            popup
                        },
                        |_, mut popup, window, cx| popup.paint(window, cx),
                    )
                    .absolute()
                    .into_any_element()
                }
            };
            deferred(popup)
                .with_priority(container::POPOVER_PRIORITY)
                .into_any_element()
        } else {
            base::Dialog::new(cx)
                .accessibility_label("Table options")
                .focus_handle(focus.clone())
                // The blocking surface must own the press as well. Its hitbox
                // shields both the document and Dialog's outer backdrop handler.
                .close_on_backdrop_press(false)
                .backdrop(
                    div()
                        .size_full()
                        .occlude()
                        .on_any_mouse_down(cx.listener(
                            |table, event: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                if event.button == MouseButton::Left {
                                    table.dismiss_dialog(window, cx);
                                }
                            },
                        ))
                        .bg(crate::theme::GewuPalette::get(cx).backdrop),
                )
                .popup(div().occlude().child(panel))
                .on_ok({
                    let table = entity.clone();
                    move |_, window, cx| {
                        table
                            .update(cx, |table, cx| match table.controls.panel() {
                                Some(Panel::ConfirmHide(_)) => {
                                    table.confirm_hide(window, cx);
                                    false
                                }
                                Some(Panel::Columns(list))
                                    if list.search.focus_handle(cx).is_focused(window) =>
                                {
                                    false
                                }
                                _ => true,
                            })
                            .unwrap_or(true)
                    }
                })
                .on_open_change(move |open, _, window, cx| {
                    if !open {
                        let _ = entity.update(cx, |t, cx| t.dismiss_dialog(window, cx));
                    }
                })
                .into_any_element()
        };
        elements.push(overlay);
        elements
    }
}

#[cfg(test)]
mod tests;
