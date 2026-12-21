//! Read applied cells and borrow the grid presentation in the session's current order.
use std::sync::Arc;

use gewu_app::{TableQuery, TableSnapshot};
use gewu_core::{ColumnId, OrderedView, ValueCategory};

use super::{
    TableView,
    cache::CellValue,
    columns::{ColumnWidth, TableColumns, VisibleCol},
    selection::Cell,
};

impl TableView {
    pub(crate) fn snapshot(&self) -> &TableSnapshot {
        self.session.snapshot()
    }

    pub(crate) fn can_export(&self) -> bool {
        !self.session.is_running() && !self.columns().is_empty()
    }

    pub(super) fn columns(&self) -> TableColumns<'_> {
        self.presentation.columns(self.session.snapshot().columns())
    }

    pub(super) fn set_width(&mut self, column: VisibleCol, width: ColumnWidth) {
        self.presentation.set_width(
            self.session.snapshot().columns().slots()[column.index()],
            width,
        );
    }

    pub(super) fn display_cell(&self, row: gewu_core::ViewRow, id: ColumnId) -> Option<Cell> {
        let column = self.columns().position(id)?;
        (row.0 < self.row_count()).then_some(Cell { row, column })
    }

    pub(super) fn source_row_count(&self) -> usize {
        self.snapshot().applied().dataset().n_rows()
    }

    pub(super) fn row_count(&self) -> u64 {
        self.view().row_count()
    }

    pub(super) fn is_number(&self, column: VisibleCol) -> bool {
        self.columns()[column].value_category == ValueCategory::Number
    }

    /// Query that produced the currently displayed rows.
    pub(super) fn applied_query(&self) -> &TableQuery {
        self.snapshot().applied().query()
    }

    pub(super) fn view(&self) -> &Arc<OrderedView> {
        self.snapshot().applied().view()
    }

    /// Read a complete cell, even before its first paint or after eviction.
    pub(super) fn cell(&self, cell: Cell) -> gewu_core::Result<CellValue> {
        self.cache
            .complete(self.view(), self.columns()[cell.column].id, cell.row)
    }
}

#[cfg(test)]
#[path = "data_tests.rs"]
mod tests;
