//! A rectangular cell selection or a set of rows toggled with Command-click.

use std::{ops::Range, rc::Rc};

use gewu_core::ViewRow;

use super::columns::VisibleCol;

/// A displayed cell: a row of the displayed view and a visible column position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub row: ViewRow,
    pub column: VisibleCol,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Cell,
    pub head: Cell,
    // Command-click keeps the active cell as both endpoints. These sorted, coalesced
    // row ranges replace the rectangle until the next ordinary selection gesture.
    toggled: Option<Rc<[Range<u64>]>>,
}

impl Selection {
    pub fn single(cell: Cell) -> Self {
        Self {
            anchor: cell,
            head: cell,
            toggled: None,
        }
    }

    pub fn extended(&self, head: Cell) -> Self {
        Self {
            anchor: self.anchor,
            head,
            toggled: None,
        }
    }

    pub fn is_single(&self) -> bool {
        self.toggled.is_none() && self.anchor == self.head
    }

    pub fn rectangle_rows(&self) -> Range<u64> {
        let (a, b) = (self.anchor.row.0, self.head.row.0);
        a.min(b)..a.max(b) + 1
    }

    pub fn contains_row(&self, row: ViewRow) -> bool {
        let Some(ranges) = &self.toggled else {
            return self.rectangle_rows().contains(&row.0);
        };
        let index = ranges.partition_point(|range| range.end <= row.0);
        ranges.get(index).is_some_and(|range| range.start <= row.0)
    }

    pub fn row_count(&self) -> u64 {
        if let Some(ranges) = &self.toggled {
            return ranges.iter().map(|range| range.end - range.start).sum();
        }
        self.head.row.0.abs_diff(self.anchor.row.0) + 1
    }

    pub fn row_ranges(&self) -> Vec<Range<u64>> {
        self.toggled.as_ref().map_or_else(
            || Vec::from([self.rectangle_rows()]),
            |ranges| ranges.to_vec(),
        )
    }

    /// Toggle a display row without expanding a selection of millions of rows into cells.
    pub fn toggle_row(&self, cell: Cell) -> Option<Self> {
        let mut ranges = self.row_ranges();
        let row = cell.row.0;
        let i = ranges.partition_point(|range| range.end <= row);
        let head = if ranges.get(i).is_some_and(|r| r.start <= row) {
            let old = ranges.remove(i);
            let parts = [old.start..row, row + 1..old.end];
            ranges.splice(i..i, parts.into_iter().filter(|r| !r.is_empty()));
            if self.head.row != cell.row {
                self.head
            } else {
                // Prefer a remaining neighbour from the split span.
                let next = match ranges.get(i) {
                    Some(range) => row.clamp(range.start, range.end - 1),
                    None => ranges.last()?.end - 1,
                };
                Cell {
                    row: ViewRow(next),
                    ..self.head
                }
            }
        } else {
            let mut range = row..row + 1;
            if ranges.get(i).is_some_and(|r| r.start == row + 1) {
                range.end = ranges.remove(i).end;
            }
            if i > 0 && ranges[i - 1].end == row {
                ranges[i - 1].end = range.end;
            } else {
                ranges.insert(i, range);
            }
            cell
        };
        let mut selection = Self::single(head);
        if ranges.len() > 1 || ranges[0].end - ranges[0].start > 1 {
            selection.toggled = Some(ranges.into());
        }
        Some(selection)
    }

    pub fn columns(&self) -> Range<VisibleCol> {
        let (a, b) = (self.anchor.column, self.head.column);
        a.min(b)..a.max(b).next()
    }

    /// Move the head by `rows` x `columns`, clamped to the table; without
    /// `extend` the selection collapses to the new head.
    pub fn moved(
        &self,
        rows: i64,
        columns: i64,
        extend: bool,
        row_count: u64,
        column_count: usize,
    ) -> Self {
        let row = (i128::from(self.head.row.0) + i128::from(rows))
            .clamp(0, row_count.saturating_sub(1) as i128) as u64;
        let head = Cell {
            row: ViewRow(row),
            column: self.head.column.moved(columns, column_count),
        };
        if extend {
            self.extended(head)
        } else {
            Self::single(head)
        }
    }

    pub fn all(row_count: u64, last_column: Option<VisibleCol>) -> Option<Self> {
        let row = row_count.checked_sub(1)?;
        Some(Self {
            toggled: None,
            anchor: Cell {
                row: ViewRow(0),
                column: VisibleCol::FIRST,
            },
            head: Cell {
                row: ViewRow(row),
                column: last_column?,
            },
        })
    }
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
