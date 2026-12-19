//! Visible columns and cells for pure layout and interaction tests.
use gewu_app::VisibleColumns;
use gewu_core::ViewRow;

use super::{ColumnPresentation, ColumnWidth, TableColumns, VisibleCol};
use crate::table::selection::Cell;

pub(in crate::table) struct FixtureColumns {
    order: VisibleColumns,
    presentation: ColumnPresentation,
}

impl FixtureColumns {
    pub(in crate::table) fn view(&self) -> TableColumns<'_> {
        self.presentation.columns(&self.order)
    }

    pub(in crate::table) fn set_width(&mut self, column: VisibleCol, width: ColumnWidth) {
        self.presentation
            .set_width(self.order.slots()[column.index()], width);
    }
}

/// `count` columns of `width` points each.
pub(in crate::table) fn columns(count: usize, width: f32) -> FixtureColumns {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("columns.csv");
    let header = (0..count).map(|c| format!("c{c}")).collect::<Vec<_>>();
    std::fs::write(&path, format!("{}\n", header.join(","))).unwrap();
    let dataset = gewu_core::Dataset::open(&path).unwrap();
    let order = VisibleColumns::new(&dataset);
    let mut columns = FixtureColumns {
        presentation: ColumnPresentation::new(&order),
        order,
    };
    for column in columns.view().positions() {
        columns.set_width(column, ColumnWidth::Manual(width));
    }
    columns
}

/// The visible column at `index`, as a test names it.
pub(in crate::table) fn col(index: usize) -> VisibleCol {
    VisibleCol(index)
}

/// The cell at display `row` in the visible column at `column`.
pub(in crate::table) fn cell(row: u64, column: usize) -> Cell {
    Cell {
        row: ViewRow(row),
        column: col(column),
    }
}
