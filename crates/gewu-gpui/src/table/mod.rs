//! The table view: fixed-height virtualized rows and columns, painted with
//! one canvas. `render` fetches the visible text from Core synchronously and
//! builds a [`Frame`]; the canvas paints it. Nothing is drawn as a
//! placeholder: a cell is either text from Core or `null`. `TableView` is the shell around
//! the pure [`GridModel`] that owns selection, scrolling, drags and hover.

mod accessibility;
mod cache;
mod columns;
mod controls;
mod copy;
mod data;
mod find;
mod find_style;
mod frame;
mod grid;
mod header;
mod input;
mod layout;
mod paint;
mod query;
mod render;
mod scroll;
mod selection;

use std::{cell::RefCell, ops::Range, rc::Rc};

use columns::ColumnWidth;
pub(crate) use controls::ExportSource;
use copy::CopyFailure;
use data::TableData;
use find::FindEvent;
use gewu_app::TableQuery;
use gpui_kit::*;
use grid::{GridModel, HeaderHover};
use layout::Layout;
use query::Notice;
use scroll::VerticalScroll;
use selection::{Cell, Selection};

use crate::{
    actions::{self, Navigate},
    preferences::Preferences,
};

pub const HEADER_HEIGHT: f32 = 32.;
const SCROLLBAR: f32 = 12.;
const MIN_THUMB: f32 = 24.;
const ROW_NUMBER_SIZE: Pixels = crate::theme::metrics::TEXT_SECONDARY;
const PAD: f32 = 8.;
const RESIZE_SLOP: f32 = 4.;
const MIN_COLUMN: f32 = 76.;

/// What the document hosting a table reacts to.
pub(crate) enum TableEvent {
    /// The snapshot or visible columns changed, including any selection remapping.
    ContextChanged,
    /// The selection changed within the same row and column order.
    SelectionChanged,
}

impl EventEmitter<TableEvent> for TableView {}

pub(crate) struct TableView {
    data: TableData,
    prefs: Preferences,
    _style_changes: Subscription,
    _window_activation: Subscription,
    grid: GridModel,
    /// A frame callback is queued to continue scrolling during a drag.
    edge_frame_pending: bool,
    scrollbar_timer: Option<Task<()>>,
    pub(crate) focus: FocusHandle,
    find: Entity<crate::table::find::FindController>,
    _find_events: Subscription,
    _find_changed: Subscription,
    notice: Option<Notice>,
    controls: controls::Controls,
    query_task: Option<Task<()>>,
    copy_task: Option<Task<()>>,
    /// The same committed geometry used to draw and hit-test the grid.
    layouts: layout::GridLayouts,
    _find_viewport: Subscription,
}

struct PaintColumn {
    x: f32,
    width: f32,
    right_aligned: bool,
    cells: Vec<PaintCell>,
}

struct PaintCell {
    y: f32,
    text: SharedString,
    missing: bool,
    current_match: bool,
    /// Slice of the frame's text matches belonging to this cell.
    spans: Range<usize>,
}

struct PaintHeader {
    name: SharedString,
    kind: SharedString,
    sort: Option<header::SortMarker>,
    funnel: Option<bool>,
    selected: bool,
}

struct FrameRow {
    display: gewu_core::ViewRow,
    source: gewu_core::SourceRow,
    y: f32,
    label: SharedString,
    selected: bool,
}

/// Everything one paint needs, moved into the canvas.
struct Frame {
    formatting_error: Option<SharedString>,
    layout: Rc<Layout>,
    header: Vec<PaintHeader>,
    style: Preferences,
    rows: Vec<FrameRow>,
    columns: Vec<PaintColumn>,
    current_match: Option<Bounds<Pixels>>,
    text_matches: Vec<Range<usize>>,
    selected_columns: Option<(f32, f32)>,
    head: Option<Bounds<Pixels>>,
    active_thumb: Option<Axis>,
    show_scrollbars: bool,
    hovered_row_y: Option<f32>,
    header_hover: Option<HeaderHover>,
    insertion_x: Option<f32>,
}

impl TableView {
    pub(crate) fn new(
        dataset: gewu_core::Dataset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let data = TableData::from_dataset(std::sync::Arc::new(dataset));
        let prefs = Preferences::get(cx);
        let style_changes = cx.observe_global::<Preferences>(|table, cx| {
            let prefs = Preferences::get(cx);
            if table.prefs.font_size != prefs.font_size {
                table.data.presentation.invalidate_measurements();
            }
            table.prefs = prefs;
            table.grid.set_row_height(f64::from(table.prefs.row_height));
            cx.notify();
        });
        let scroll = VerticalScroll::new(
            data.row_count(),
            f64::from(prefs.row_height),
            800.0 - f64::from(HEADER_HEIGHT),
        );
        let scope = data
            .columns()
            .iter()
            .map(|c| (c.id, c.name.clone().into()))
            .collect();
        let find = cx.new(|cx| {
            crate::table::find::FindController::new(data.view().clone(), scope, window, cx)
        });
        let find_events = cx.subscribe_in(
            &find,
            window,
            |table, _, event: &FindEvent, window, cx| match event {
                FindEvent::Reveal(hit) => {
                    if let Some(cell) = table.data.display_cell(hit.display_row, hit.column) {
                        let layout = table.layout(cx);
                        table.set_selection(Some(Selection::single(cell)), cx);
                        table.reveal(cell, &layout);
                        cx.notify();
                    }
                }
                FindEvent::Clear => table.clear_find(window, cx),
            },
        );
        let changed = cx.observe(&find, |_, _, cx| cx.notify());
        Self {
            prefs,
            _style_changes: style_changes,
            _window_activation: cx
                .observe_window_activation(window, Self::window_activation_changed),
            data,
            layouts: layout::GridLayouts::unpainted(&scroll),
            grid: GridModel::new(scroll),
            _find_viewport: cx.subscribe_self(|table, _: &layout::FindViewportChanged, cx| {
                table.refresh_highlights(cx);
            }),
            edge_frame_pending: false,
            scrollbar_timer: None,
            focus: cx.focus_handle(),
            find,
            _find_changed: changed,
            _find_events: find_events,
            notice: None,
            controls: controls::Controls::default(),
            query_task: None,
            copy_task: None,
        }
    }

    fn refresh_highlights(&mut self, cx: &mut Context<Self>) {
        let layout = self.layout(cx);
        let columns = layout
            .columns
            .iter()
            .map(|laid| self.data.columns()[laid.column].id)
            .collect();
        self.find.update(cx, |find, cx| {
            find.set_viewport(layout.vertical.visible_rows(), columns, cx)
        });
    }

    fn sync_find_columns(&mut self, change: columns::ColumnChange, cx: &mut Context<Self>) {
        let columns = self
            .data
            .columns()
            .iter()
            .map(|c| (c.id, c.name.clone().into()))
            .collect();
        self.find
            .update(cx, |find, cx| find.set_columns(columns, change, cx));
        self.refresh_highlights(cx);
    }

    /// The search field the document shows in its title bar.
    pub(crate) fn find_bar(&self) -> &Entity<crate::table::find::FindController> {
        &self.find
    }

    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find
            .update(cx, |find, cx| find.focus_input(window, cx));
        self.refresh_highlights(cx);
    }

    pub(crate) fn can_step_find(&self, cx: &App) -> bool {
        self.find.read(cx).can_navigate()
    }

    pub(crate) fn step_find(&mut self, previous: bool, cx: &mut Context<Self>) {
        self.find
            .update(cx, |find, cx| find.find_match(previous, cx));
    }

    /// Close the innermost overlay, or else the search, restoring focus to its parent.
    /// Returns false when nothing was open.
    pub(crate) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.dismiss_overlay(window, cx) {
            return true;
        }
        if !self.find.read(cx).is_open() {
            return false;
        }
        self.clear_find(window, cx);
        true
    }

    fn clear_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_panels(cx);
        self.find.update(cx, |find, cx| find.close(window, cx));
        window.focus(&self.focus, cx);
    }

    pub(crate) fn snapshot(&self) -> gewu_app::AppliedView {
        self.data.snapshot()
    }

    /// Visible columns in display order.
    pub(crate) fn visible_columns(&self) -> crate::columns::VisibleColumns {
        self.data.columns().snapshot()
    }

    /// Whether the applied or the requested query filters or sorts any column.
    pub(crate) fn has_conditions(&self) -> bool {
        [self.data.applied_query(), self.data.requested_query()]
            .iter()
            .any(|query| !query.filters().is_empty() || !query.sorts().is_empty())
    }

    pub(crate) fn has_requested_filters(&self) -> bool {
        !self.data.requested_query().filters().is_empty()
    }

    /// The selected column, once the displayed query has settled.
    pub(crate) fn analyzable_column(&self) -> Option<gewu_core::ColumnId> {
        self.selected_column()
            .filter(|_| !self.data.queries().is_running())
    }

    fn compute_layout(&self, bounds: Bounds<Pixels>, auto_hide_scrollbars: bool) -> Layout {
        let source_rows = self.data.source_row_count();
        let digits = source_rows.max(1).ilog10() + 1;
        let gutter = if self.prefs.show_row_numbers {
            (digits as f32 * ROW_NUMBER_SIZE.as_f32() * 0.65 + 2. * PAD).ceil()
        } else {
            0.
        };
        Layout::new(
            bounds,
            gutter,
            &self.data.columns(),
            self.grid.scroll(),
            self.grid.horizontal(),
            auto_hide_scrollbars,
        )
    }

    pub(crate) fn scroll_to_row(&mut self, row: u64) {
        self.grid.scroll_to_row(row);
    }

    #[cfg(feature = "ui-capture")]
    pub(crate) fn capture_cell_point(&self, column: &str, row: u64) -> Option<Point<Pixels>> {
        let index = self.capture_column(column)?;
        let layout = self.layouts.drawn();
        let left = layout.column_left(index)?;
        let row_height = layout.vertical.row_height() as f32;
        Some(
            layout.bounds.origin
                + point(
                    px(left + 10.),
                    px(HEADER_HEIGHT + layout.vertical.row_top(row) as f32 + row_height / 2.),
                ),
        )
    }

    #[cfg(feature = "ui-capture")]
    pub(crate) fn capture_header_bounds(&self, column: &str) -> Option<Bounds<Pixels>> {
        let index = self.capture_column(column)?;
        let layout = self.layouts.drawn();
        let left = layout.column_left(index)?;
        let width = self.data.columns().width(index);
        Some(Bounds::new(
            layout.bounds.origin + point(px(left), px(0.)),
            size(px(width), px(HEADER_HEIGHT)),
        ))
    }

    #[cfg(feature = "ui-capture")]
    fn capture_column(&self, name: &str) -> Option<columns::VisibleCol> {
        let columns = &self.data.columns();
        columns
            .positions()
            .find(|&column| columns.entry(column).label == name)
    }

    #[cfg(feature = "ui-capture")]
    pub(crate) fn capture_dimensions(&self) -> (u64, usize) {
        (self.data.row_count(), self.data.columns().len())
    }

    fn reveal(&mut self, cell: Cell, layout: &Layout) {
        self.grid.reveal(cell, &self.data.columns(), layout);
    }

    fn reveal_column(&mut self, column: columns::VisibleCol, layout: &Layout) {
        self.grid
            .reveal_column(column, &self.data.columns(), layout);
    }
}

fn size_(w: f32, h: f32) -> Size<Pixels> {
    size(px(w), px(h))
}

#[cfg(test)]
mod gesture_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod ui_fixture;
#[cfg(test)]
mod workflow_tests;
