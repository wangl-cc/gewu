//! The grid's interaction state and its rules: the selection, the requested scroll position,
//! the active drag and the pointer hover.
//!
//! Input arrives as a pointer position in canvas coordinates or as a keyboard motion and is
//! resolved against the committed [`Layout`], the geometry that was drawn. Methods change the
//! state and return the work the table must carry out with gpui (sorting, filtering,
//! measuring, showing a cell). Nothing here needs a window, so the rules are tested directly.
//!
//! Scroll positions are requests. The next layout resolves them against the measured column
//! widths and the viewport, and [`GridModel::commit`] takes back what it resolved.

use gpui_kit::{Along, Axis, Pixels, Point};

use super::{
    HEADER_HEIGHT, MIN_COLUMN,
    columns::{TableColumns, VisibleCol},
    layout::{HeaderPart, HorizontalScroll, Layout, Scrollbar},
    scroll::VerticalScroll,
    selection::{Cell, Selection},
};
use crate::actions::Motion;

/// The modifiers a press honors, resolved by the caller for the host platform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PressModifiers {
    /// Shift: extend the selection or add a sort key.
    pub extend: bool,
    /// The primary modifier, Command on macOS and Control elsewhere: toggle a row.
    pub toggle: bool,
}

/// A press becomes a drag after this much movement in either direction.
const HEADER_DRAG_THRESHOLD: f32 = 4.;
/// A drag starts scrolling this far inside the body edge.
const EDGE_MARGIN: f32 = 8.;
/// The most a selection drag scrolls per frame, in points.
const EDGE_SCROLL_LIMIT: f32 = 64.;

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    None,
    /// Extending the selection. `edge` holds the pointer while it keeps the grid scrolling.
    Select {
        edge: Option<Point<Pixels>>,
    },
    HeaderPress {
        column: VisibleCol,
        origin: Point<Pixels>,
        multiple: bool,
    },
    Reorder {
        column: VisibleCol,
        at: Point<Pixels>,
    },
    Resize {
        column: VisibleCol,
        start_x: f32,
        start_width: f32,
    },
    Scrollbar {
        axis: Axis,
        grab: Pixels,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeaderHover {
    Column(VisibleCol),
    Divider(VisibleCol),
}

impl From<HeaderPart> for HeaderHover {
    fn from(part: HeaderPart) -> Self {
        match part {
            HeaderPart::Divider(column) => Self::Divider(column),
            HeaderPart::Title(column) | HeaderPart::Funnel(column) => Self::Column(column),
        }
    }
}

/// Where a pointer position falls in the committed layout.
#[derive(Clone, Copy, Debug)]
pub(super) enum GridHit {
    Scrollbar(Axis, Scrollbar),
    Header(HeaderPart),
    Cell(Cell),
    Outside,
}

/// Work a pointer press asks of the table.
#[derive(Debug, PartialEq)]
pub(super) enum GridEffect {
    EditFilter(VisibleCol),
    Autofit(VisibleCol),
    ShowCell(Cell),
}

/// A title press sorts only on release. A drag never falls back to a click.
#[derive(Debug, PartialEq)]
pub(super) enum HeaderAction {
    CycleSort { column: VisibleCol, multiple: bool },
    Reorder { from: VisibleCol, to: VisibleCol },
}

fn edge_delta(coord: f32, min: f32, max: f32) -> f32 {
    let margin = EDGE_MARGIN.min(((max - min) / 2.).max(0.));
    if coord < min + margin {
        (coord - min - margin).max(-EDGE_SCROLL_LIMIT)
    } else if coord > max - margin {
        (coord - max + margin).min(EDGE_SCROLL_LIMIT)
    } else {
        0.
    }
}

fn dragged(origin: Point<Pixels>, at: Point<Pixels>) -> bool {
    let delta = at - origin;
    delta.x.as_f32().abs().max(delta.y.as_f32().abs()) >= HEADER_DRAG_THRESHOLD
}

fn header_target(layout: &Layout, point: Point<Pixels>) -> Option<VisibleCol> {
    if !(0.0..HEADER_HEIGHT).contains(&point.y.as_f32()) {
        return None;
    }
    layout.column_at(point.x.as_f32())
}

/// What a pointer motion with the button held did.
#[derive(Debug, PartialEq)]
pub(super) enum DragUpdate {
    /// The selection or a scrollbar followed the pointer.
    Moved,
    /// The pointer rests past the body edge: keep extending the selection every frame.
    EdgeScrolling,
    Resize {
        column: VisibleCol,
        width: f32,
    },
}

/// The geometry a drag resolves against: the committed layout, the column widths and the
/// scrollbar policy, to lay out the grid again after it scrolls.
pub(super) struct Geometry<'a> {
    pub layout: &'a Layout,
    pub columns: &'a TableColumns<'a>,
    pub auto_hide_scrollbars: bool,
}

pub(super) struct GridModel {
    selection: Option<Selection>,
    /// The requested vertical position; the committed layout holds the drawn one.
    scroll: VerticalScroll,
    /// The requested horizontal position, resolved by the next layout.
    horizontal: HorizontalScroll,
    drag: Drag,
    header_hover: Option<HeaderHover>,
    thumb_hover: Option<Axis>,
    /// The pointer over the body. The hovered row follows scrolling under a still pointer.
    body_pointer: Option<Point<Pixels>>,
}

impl GridModel {
    pub(super) fn new(scroll: VerticalScroll) -> Self {
        Self {
            selection: None,
            scroll,
            horizontal: HorizontalScroll::Offset(0.),
            drag: Drag::None,
            header_hover: None,
            thumb_hover: None,
            body_pointer: None,
        }
    }

    pub(super) fn selection(&self) -> Option<&Selection> {
        self.selection.as_ref()
    }

    pub(super) fn scroll(&self) -> &VerticalScroll {
        &self.scroll
    }

    pub(super) fn horizontal(&self) -> HorizontalScroll {
        self.horizontal
    }

    pub(super) fn is_dragging(&self) -> bool {
        self.drag != Drag::None
    }

    /// The thumb drawn as active: the dragged one, else the hovered one.
    pub(super) fn active_thumb(&self) -> Option<Axis> {
        match self.drag {
            Drag::Scrollbar { axis, .. } => Some(axis),
            _ => self.thumb_hover,
        }
    }

    pub(super) fn header_hover(&self) -> Option<HeaderHover> {
        self.header_hover
    }

    /// The body cell under the pointer in `layout`.
    pub(super) fn hovered_cell(&self, layout: &Layout) -> Option<Cell> {
        let point = self.body_pointer?;
        layout.cell_at(point.x.as_f32(), point.y.as_f32())
    }

    /// Returns whether the selection changed.
    pub(super) fn select(&mut self, selection: Option<Selection>) -> bool {
        let changed = self.selection != selection;
        self.selection = selection;
        changed
    }

    /// A new row order invalidates every selected display row.
    pub(super) fn replace_rows(&mut self, rows: u64) {
        self.scroll.set_rows(rows);
        self.selection = None;
        self.reset_interaction();
    }

    /// Keep the same cells through a column edit. A hidden endpoint falls back
    /// to the first remaining column.
    pub(super) fn remap_columns(&mut self, old: &TableColumns, new: &TableColumns) {
        if new.is_empty() {
            self.selection = None;
        } else if let Some(selection) = &mut self.selection {
            let remap = |col| new.position(old[col].id).unwrap_or(VisibleCol::FIRST);
            selection.anchor.column = remap(selection.anchor.column);
            selection.head.column = remap(selection.head.column);
        }
        self.reset_interaction();
    }

    fn reset_interaction(&mut self) {
        self.drag = Drag::None;
        self.header_hover = None;
        self.thumb_hover = None;
        self.body_pointer = None;
    }

    pub(super) fn set_row_height(&mut self, height: f64) {
        self.scroll.set_row_height(height);
    }

    #[cfg(any(test, feature = "dev-tools"))]
    pub(super) fn scroll_to_row(&mut self, row: u64) {
        self.scroll
            .set_anchor(super::scroll::Anchor { row, offset: 0.0 });
    }

    /// Give a distant record context when navigating to it from elsewhere.
    pub(super) fn center_if_outside(&mut self, row: u64) {
        self.scroll.center_if_outside(row);
    }

    /// Accept a drawn frame's geometry: its viewport, and the horizontal position it resolved
    /// unless a newer request arrived after the frame was laid out.
    pub(super) fn commit(&mut self, layout: &Layout, requested: HorizontalScroll) {
        self.scroll.set_viewport(layout.vertical.viewport());
        if self.horizontal == requested {
            self.horizontal = HorizontalScroll::Offset(layout.scroll_x);
        }
    }

    /// Scroll the least to show `cell` entirely. The column stays the target while layout
    /// measures the columns around it.
    pub(super) fn reveal(&mut self, cell: Cell, columns: &TableColumns, layout: &Layout) {
        self.scroll.reveal(cell.row.0);
        self.reveal_column(cell.column, columns, layout);
    }

    pub(super) fn reveal_column(
        &mut self,
        column: VisibleCol,
        columns: &TableColumns,
        layout: &Layout,
    ) {
        self.horizontal = HorizontalScroll::Reveal {
            from: self.scroll_x(columns, layout),
            column: columns[column].id,
        };
    }

    fn scroll_x(&self, columns: &TableColumns, layout: &Layout) -> f32 {
        self.horizontal
            .offset(columns, (layout.body_right() - layout.gutter).max(0.))
    }

    /// Hidden overlay tracks pass the pointer through to the cell underneath, except the
    /// hovered one.
    fn scrollbar_at(
        &self,
        point: Point<Pixels>,
        layout: &Layout,
        show_scrollbars: bool,
    ) -> Option<(Axis, Scrollbar)> {
        [Axis::Vertical, Axis::Horizontal]
            .into_iter()
            .find_map(|axis| {
                if !show_scrollbars && self.thumb_hover != Some(axis) {
                    return None;
                }
                let bar = layout.scrollbar(axis)?;
                bar.track.contains(&point).then_some((axis, bar))
            })
    }

    pub(super) fn hit(
        &self,
        point: Point<Pixels>,
        layout: &Layout,
        show_scrollbars: bool,
    ) -> GridHit {
        if let Some((axis, bar)) = self.scrollbar_at(point, layout, show_scrollbars) {
            return GridHit::Scrollbar(axis, bar);
        }
        let (x, y) = (point.x.as_f32(), point.y.as_f32());
        let part = (0.0..HEADER_HEIGHT)
            .contains(&y)
            .then(|| layout.header_part_at(x))
            .flatten();
        match (part, layout.cell_at(x, y)) {
            (Some(part), _) => GridHit::Header(part),
            (None, Some(cell)) => GridHit::Cell(cell),
            (None, None) => GridHit::Outside,
        }
    }

    pub(super) fn pointer_down(
        &mut self,
        point: Point<Pixels>,
        modifiers: PressModifiers,
        clicks: usize,
        geometry: &Geometry,
        show_scrollbars: bool,
    ) -> Option<GridEffect> {
        let layout = geometry.layout;
        match self.hit(point, layout, show_scrollbars) {
            GridHit::Scrollbar(axis, bar) => {
                let at = point.along(axis);
                let grab = if bar.thumb.contains(&point) {
                    at - bar.thumb.origin.along(axis)
                } else {
                    // A press on the track centers the thumb under the pointer.
                    let half = bar.thumb.size.along(axis) / 2.;
                    self.move_scrollbar(axis, &bar, at - half, layout);
                    half
                };
                self.drag = Drag::Scrollbar { axis, grab };
                None
            }
            GridHit::Header(HeaderPart::Divider(column)) if clicks == 2 => {
                Some(GridEffect::Autofit(column))
            }
            GridHit::Header(HeaderPart::Divider(column)) => {
                self.drag = Drag::Resize {
                    column,
                    start_x: point.x.as_f32(),
                    start_width: geometry.columns.width(column),
                };
                None
            }
            GridHit::Header(HeaderPart::Funnel(column)) => Some(GridEffect::EditFilter(column)),
            GridHit::Header(HeaderPart::Title(column)) => {
                self.drag = Drag::HeaderPress {
                    column,
                    origin: point,
                    multiple: modifiers.extend,
                };
                None
            }
            GridHit::Cell(cell) => {
                if modifiers.toggle {
                    self.selection = match &self.selection {
                        Some(selection) => selection.toggle_row(cell),
                        None => Some(Selection::single(cell)),
                    };
                    return None;
                }
                self.selection = Some(match &self.selection {
                    Some(selection) if modifiers.extend => selection.extended(cell),
                    _ => Selection::single(cell),
                });
                if clicks == 2 {
                    return Some(GridEffect::ShowCell(cell));
                }
                self.drag = Drag::Select { edge: None };
                None
            }
            GridHit::Outside => None,
        }
    }

    fn move_scrollbar(&mut self, axis: Axis, bar: &Scrollbar, start: Pixels, layout: &Layout) {
        let travel = bar.track.size.along(axis) - bar.thumb.size.along(axis);
        if travel <= Pixels::ZERO {
            return;
        }
        let fraction = ((start - bar.track.origin.along(axis)) / travel).clamp(0., 1.);
        match axis {
            Axis::Vertical => self.scroll.set_fraction(f64::from(fraction)),
            Axis::Horizontal => {
                self.horizontal = HorizontalScroll::Offset(fraction * layout.horizontal_overflow())
            }
        }
    }

    /// Pointer motion with no button held. Returns whether the hover changed what is drawn.
    pub(super) fn pointer_hover(
        &mut self,
        point: Point<Pixels>,
        layout: &Layout,
        show_scrollbars: bool,
    ) -> bool {
        let (x, y) = (point.x.as_f32(), point.y.as_f32());
        let header = (0.0..HEADER_HEIGHT)
            .contains(&y)
            .then(|| layout.header_part_at(x).map(HeaderHover::from))
            .flatten();
        let thumb = self
            .scrollbar_at(point, layout, show_scrollbars)
            .map(|(axis, _)| axis);
        let body = if thumb.is_none() {
            layout.cell_at(x, y)
        } else {
            None
        };
        let previous = self.hovered_cell(layout);
        self.body_pointer = body.map(|_| point);
        let changed = self.header_hover != header
            || self.thumb_hover != thumb
            || previous.map(|cell| cell.row) != body.map(|cell| cell.row);
        self.header_hover = header;
        self.thumb_hover = thumb;
        changed
    }

    /// The pointer left the grid. Returns whether a hover was cleared.
    pub(super) fn pointer_left(&mut self) -> bool {
        let hovering = self.header_hover.is_some()
            || self.thumb_hover.is_some()
            || self.body_pointer.is_some();
        self.header_hover = None;
        self.thumb_hover = None;
        self.body_pointer = None;
        hovering
    }

    /// Pointer motion with the button held. `None` when no drag is in progress.
    pub(super) fn pointer_drag(
        &mut self,
        point: Point<Pixels>,
        geometry: &Geometry,
    ) -> Option<DragUpdate> {
        match self.drag {
            Drag::None => None,
            Drag::HeaderPress { origin, .. } if !dragged(origin, point) => None,
            Drag::HeaderPress { column, .. } | Drag::Reorder { column, .. } => {
                self.drag = Drag::Reorder { column, at: point };
                Some(self.scroll_header(point, geometry))
            }
            Drag::Scrollbar { axis, grab } => {
                if let Some(bar) = geometry.layout.scrollbar(axis) {
                    self.move_scrollbar(axis, &bar, point.along(axis) - grab, geometry.layout);
                }
                Some(DragUpdate::Moved)
            }
            Drag::Resize {
                column,
                start_x,
                start_width,
            } => Some(DragUpdate::Resize {
                column,
                width: (start_width + point.x.as_f32() - start_x).max(MIN_COLUMN),
            }),
            Drag::Select { .. } => Some(self.extend_selection(point, geometry)),
        }
    }

    /// Continue a drag resting at the viewport edge, one frame later.
    pub(super) fn edge_scroll(&mut self, geometry: &Geometry) -> Option<DragUpdate> {
        match self.drag {
            Drag::Select { edge: Some(point) } => Some(self.extend_selection(point, geometry)),
            Drag::Reorder { at, .. } => Some(self.scroll_header(at, geometry)),
            _ => None,
        }
    }

    fn scroll_header(&mut self, point: Point<Pixels>, geometry: &Geometry) -> DragUpdate {
        let layout = geometry.layout;
        if header_target(layout, point).is_none() {
            return DragUpdate::Moved;
        }
        let delta = edge_delta(point.x.as_f32(), layout.gutter, layout.body_right());
        let before = self.scroll_x(geometry.columns, layout);
        let next = (before + delta).clamp(0., layout.horizontal_overflow());
        if next == before {
            return DragUpdate::Moved;
        }
        self.horizontal = HorizontalScroll::Offset(next);
        DragUpdate::EdgeScrolling
    }

    /// The insertion edge of the target header in this frame.
    pub(super) fn insertion_x(&self, layout: &Layout) -> Option<f32> {
        let Drag::Reorder { column, at } = self.drag else {
            return None;
        };
        let to = header_target(layout, at)?;
        let target = layout.laid(to)?;
        match column.cmp(&to) {
            std::cmp::Ordering::Less => Some(target.right().min(layout.body_right())),
            std::cmp::Ordering::Greater => Some(target.x.max(layout.gutter)),
            std::cmp::Ordering::Equal => None,
        }
    }

    fn extend_selection(&mut self, point: Point<Pixels>, geometry: &Geometry) -> DragUpdate {
        let layout = geometry.layout;
        let (x, y) = (point.x.as_f32(), point.y.as_f32());
        let dx = edge_delta(x, layout.gutter, layout.body_right());
        let dy = edge_delta(y, HEADER_HEIGHT, layout.body_bottom());
        let before = (
            self.scroll.anchor(),
            self.scroll_x(geometry.columns, layout),
        );
        self.scroll.scroll_by(f64::from(dy));
        // Lay the grid out again to find the cell under the pointer after it scrolled. The
        // layout also clamps the horizontal request to the content.
        let scrolled = Layout::new(
            layout.bounds,
            layout.gutter,
            geometry.columns,
            &self.scroll,
            HorizontalScroll::Offset((before.1 + dx).max(0.)),
            geometry.auto_hide_scrollbars,
        );
        self.horizontal = HorizontalScroll::Offset(scrolled.scroll_x);
        if let (Some(selection), Some(head)) = (&self.selection, scrolled.drag_cell_at(x, y)) {
            self.selection = Some(selection.extended(head));
        }
        let moved = before != (self.scroll.anchor(), scrolled.scroll_x);
        self.drag = Drag::Select {
            edge: moved.then_some(point),
        };
        if moved {
            DragUpdate::EdgeScrolling
        } else {
            DragUpdate::Moved
        }
    }

    pub(super) fn pointer_up(
        &mut self,
        point: Point<Pixels>,
        layout: &Layout,
    ) -> Option<HeaderAction> {
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        let to = header_target(layout, point)?;
        match drag {
            Drag::HeaderPress {
                column,
                origin,
                multiple,
            } if !dragged(origin, point) => {
                (column == to).then_some(HeaderAction::CycleSort { column, multiple })
            }
            Drag::HeaderPress { column, .. } | Drag::Reorder { column, .. } => {
                (column != to).then_some(HeaderAction::Reorder { from: column, to })
            }
            _ => None,
        }
    }

    /// Scroll by a wheel or trackpad delta in points. Shift turns a vertical wheel horizontal.
    pub(super) fn wheel(
        &mut self,
        mut dx: f64,
        mut dy: f64,
        shift: bool,
        columns: &TableColumns,
        layout: &Layout,
    ) {
        if shift && dx == 0.0 {
            (dx, dy) = (dy, 0.0);
        }
        self.scroll.scroll_by(-dy);
        if dx != 0. {
            self.horizontal =
                HorizontalScroll::Offset((self.scroll_x(columns, layout) - dx as f32).max(0.));
        }
    }

    /// Move the selection head and reveal it. Returns whether the grid scrolled.
    pub(super) fn navigate(
        &mut self,
        motion: Motion,
        extend: bool,
        rows: u64,
        columns: &TableColumns,
        layout: &Layout,
    ) -> bool {
        if rows == 0 || columns.is_empty() {
            return false;
        }
        let first = Selection::single(Cell {
            row: gewu_core::ViewRow(0),
            column: VisibleCol::FIRST,
        });
        let current = self.selection.as_ref().unwrap_or(&first);
        let page = self.scroll.page_rows() as i64;
        let far = i64::MAX / 2;
        let (dr, dc) = match motion {
            Motion::Up => (-1, 0),
            Motion::Down => (1, 0),
            Motion::Left => (0, -1),
            Motion::Right => (0, 1),
            Motion::FirstRow => (-far, 0),
            Motion::LastRow => (far, 0),
            Motion::FirstColumn => (0, -far),
            Motion::LastColumn => (0, far),
            Motion::PageUp => (-page, 0),
            Motion::PageDown => (page, 0),
        };
        let next = current.moved(dr, dc, extend, rows, columns.len());
        let before = (self.scroll.anchor(), self.scroll_x(columns, layout));
        self.reveal(next.head, columns, layout);
        self.selection = Some(next);
        before != (self.scroll.anchor(), self.scroll_x(columns, layout))
    }
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
