//! The grid's context menus and the cell detail popover.

use gewu_app::SortEdit;
use gpui_kit::{base, prelude::FluentBuilder, *};

use super::{Cell, Panel, Selection, TableView, button};
use crate::{
    actions::{
        AnalyzeColumn, AnalyzeSelectedColumn, ClearColumnFilter, ClearColumnSort, ClearSorting,
        CopyCell, EditFilter, FilterColumn, HideColumn, ManageColumns, SortColumn, ViewCell,
    },
    table::{HEADER_HEIGHT, grid::GridHit},
    theme::metrics,
    ui::{container, menu},
};

const MIN_WIDTH: Pixels = px(194.);

/// The cell popover fits its value between these.
const CELL_MIN_WIDTH: Pixels = px(160.);
const CELL_MAX_WIDTH: Pixels = px(420.);
const CELL_MAX_HEIGHT: Pixels = px(280.);

impl TableView {
    pub(in crate::table) fn context_menu(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let layout = self.layout(cx);
        let local = event.position - layout.bounds.origin;
        let (column, cell) = match self.grid.hit(local, &layout, self.show_scrollbars(cx)) {
            GridHit::Cell(cell) => (cell.column, Some(cell)),
            GridHit::Header(part) => (part.column(), None),
            GridHit::Scrollbar(..) | GridHit::Outside => return,
        };
        if let Some(cell) = cell
            && !self
                .grid
                .selection()
                .is_some_and(|s| s.contains_row(cell.row))
        {
            self.set_selection(Some(Selection::single(cell)), cx);
        }
        let column_id = self.data.columns()[column].id;
        let target = cell.map(|cell| (cell.row, column_id));
        let focus = self.focus.clone();
        // Which commands apply to this column, decided once from the requested query.
        let query = self.data.requested_query();
        let has_sort = query.sorts().iter().any(|s| s.column == column_id);
        let sorted = !query.sorts().is_empty();
        let filtered = query.filter(column_id).is_some();
        let anchor = if target.is_some() {
            event.position + point(px(4.), px(12.))
        } else {
            point(
                event.position.x,
                layout.bounds.top() + px(HEADER_HEIGHT + 2.),
            )
        };
        self.present_menu(anchor, focus.clone(), window, cx, |menu, window| {
            let item = |label: &'static str,
                        action: Box<dyn Action>,
                        enabled: bool,
                        shortcut: Option<&dyn Action>| {
                let shortcut = shortcut.and_then(|action| menu::shortcut(action, &focus, window));
                menu::item(label, enabled, shortcut).action(action)
            };
            let column = column_id;
            let menu = menu.min_w(MIN_WIDTH);
            let menu = if let Some((row, column)) = target {
                menu.item(item(
                    "Copy Cell",
                    Box::new(CopyCell { row, column }),
                    true,
                    None,
                ))
                .item(item(
                    "Copy Selected Rows",
                    Box::new(base::input::Copy),
                    true,
                    Some(&base::input::Copy),
                ))
                .item(item(
                    "View Cell…",
                    Box::new(ViewCell { row, column }),
                    true,
                    None,
                ))
            } else {
                menu.item(item(
                    "Sort Ascending",
                    Box::new(SortColumn {
                        column,
                        descending: false,
                    }),
                    true,
                    None,
                ))
                .item(item(
                    "Sort Descending",
                    Box::new(SortColumn {
                        column,
                        descending: true,
                    }),
                    true,
                    None,
                ))
                .item(item(
                    "Clear Column Sort",
                    Box::new(ClearColumnSort { column }),
                    has_sort,
                    None,
                ))
                .item(item("Clear Sorting", Box::new(ClearSorting), sorted, None))
            };
            let menu = menu
                .separator()
                .item(item(
                    "Filter Column…",
                    Box::new(FilterColumn { column }),
                    true,
                    Some(&EditFilter),
                ))
                .item(item(
                    "Clear Column Filter",
                    Box::new(ClearColumnFilter { column }),
                    filtered,
                    None,
                ))
                .item(item(
                    "Analyze Column",
                    Box::new(AnalyzeColumn { column }),
                    true,
                    Some(&AnalyzeSelectedColumn),
                ));
            if target.is_none() {
                menu.separator()
                    .item(item("Columns…", Box::new(ManageColumns), true, None))
                    .item(item(
                        "Hide Column",
                        Box::new(HideColumn { column }),
                        true,
                        None,
                    ))
            } else {
                menu
            }
        });
        cx.stop_propagation();
    }

    /// Handlers for the context menu's commands, on the table's root.
    pub(in crate::table) fn menu_actions(&self, view: Div, cx: &mut Context<Self>) -> Div {
        view.on_action(
            cx.listener(|t, a: &SortColumn, _, cx| t.set_direction(a.column, a.descending, cx)),
        )
        .on_action(
            cx.listener(|t, a: &ClearColumnSort, _, cx| {
                t.edit_sort(SortEdit::Remove(a.column), cx)
            }),
        )
        .on_action(cx.listener(|t, _: &ClearSorting, _, cx| t.edit_sort(SortEdit::Clear, cx)))
        .on_action(cx.listener(|t, a: &FilterColumn, w, cx| t.filter_column(a.column, w, cx)))
        .on_action(cx.listener(|t, a: &ClearColumnFilter, _, cx| t.set_filter(a.column, None, cx)))
        .on_action(cx.listener(|t, a: &HideColumn, w, cx| {
            t.request_hide(&[a.column], w, cx);
        }))
        .on_action(cx.listener(|t, a: &CopyCell, _, cx| {
            if let Some(cell) = t.data.display_cell(a.row, a.column)
                && let Some(value) = t.read_cell(cell, cx)
            {
                t.copy_cell_text(value.into_text().unwrap_or_default().to_string(), cx);
            }
        }))
        .on_action(cx.listener(|t, a: &ViewCell, w, cx| {
            if let Some(cell) = t.data.display_cell(a.row, a.column) {
                t.show_cell(cell, w, cx);
            }
        }))
    }

    fn read_cell(
        &mut self,
        cell: Cell,
        cx: &mut Context<Self>,
    ) -> Option<crate::table::cache::CellValue> {
        use crate::table::Notice;
        match self.data.cell(cell) {
            Ok(value) => {
                if matches!(self.notice, Some(Notice::ReadFailed(_))) {
                    self.notice = None;
                    cx.notify();
                }
                Some(value)
            }
            Err(error) => {
                self.notice = Some(Notice::ReadFailed(error));
                cx.notify();
                None
            }
        }
    }

    pub(in crate::table) fn show_cell(
        &mut self,
        cell: Cell,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let layout = self.layout(cx);
        let Some(value) = self.read_cell(cell, cx) else {
            return;
        };
        let anchor = layout.bounds.origin
            + point(
                px(layout.column_left(cell.column).unwrap_or(layout.gutter)),
                px(HEADER_HEIGHT + layout.vertical.row_top(cell.row.0 + 1) as f32 + 4.),
            );
        self.set_selection(Some(Selection::single(cell)), cx);
        let value = value.into_text();
        self.open_panel(Panel::Cell { anchor, value }, window, cx);
    }

    pub(super) fn cell_panel(
        &self,
        value: Option<&SharedString>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let copy = value.cloned().unwrap_or_default();
        let colors = crate::theme::GewuPalette::get(cx);
        container::content_popover("cell-preview", "Cell value", window, cx)
            .min_w(container::fit_width(CELL_MIN_WIDTH, window))
            .max_w(container::fit_width(CELL_MAX_WIDTH, window))
            .max_h(CELL_MAX_HEIGHT.min(window.viewport_size().height - metrics::CONTAINER_MARGIN))
            .child(
                div()
                    .id("cell-detail-text")
                    .min_h_0()
                    .overflow_y_scroll()
                    .text_size(px(crate::preferences::Preferences::get(cx).font_size))
                    .font_features(crate::theme::tabular_digits())
                    .when(value.is_none(), |s| {
                        s.italic().text_color(colors.muted_foreground)
                    })
                    .child(value.cloned().unwrap_or_else(|| "null".into())),
            )
            .child(
                container::footer().child(
                    button("copy-cell", "Copy", false, cx)
                        .accessibility_label("Copy cell value")
                        .on_click(cx.listener(move |table, _, _, cx| {
                            table.copy_cell_text(copy.to_string(), cx)
                        })),
                ),
            )
            .into_any_element()
    }
}
