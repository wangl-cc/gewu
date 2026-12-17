//! Translate query changes into grid coordinates and bind the display cache to its row order.
use std::{ops::Range, sync::Arc};

use gewu_app::{
    AppliedView, Hide, QueryCompletion, QueryJob, QueryResult, QuerySession, TableQuery,
};
use gewu_core::{ColumnId, Dataset, OrderedView, ValueCategory};

use super::{
    cache::{CellValue, DisplayCache},
    columns::{ColumnEdit, ColumnUpdate, VisibleCol},
    selection::{Cell, Selection},
};

/// A hide can require a query before the visible order may change.
pub(super) enum ColumnOutcome {
    Waiting(Option<QueryJob>),
    Changed(ColumnUpdate),
    Unchanged,
}

/// The grid effects of a query transition after applying any committed column changes.
pub(super) enum TableUpdate {
    Ignored,
    Run(QueryJob),
    Rows(Option<ColumnUpdate>),
    Columns(ColumnUpdate),
    Unchanged,
}

pub(super) struct TableData {
    queries: QuerySession,
    pub(super) columns: crate::table::columns::TableColumns,
    cache: DisplayCache,
}

impl TableData {
    pub(super) fn from_dataset(dataset: Arc<Dataset>) -> Self {
        let columns = crate::table::columns::TableColumns::new(dataset.column_infos());
        let displayed = AppliedView::new(dataset);
        Self {
            cache: DisplayCache::new(displayed.view().clone()),
            queries: QuerySession::new(displayed),
            columns,
        }
    }

    pub(super) fn display_cell(&self, row: gewu_core::ViewRow, id: ColumnId) -> Option<Cell> {
        let column = self.columns.position(id)?;
        (row.0 < self.row_count()).then_some(Cell { row, column })
    }

    pub(super) fn source_row_count(&self) -> usize {
        self.queries.displayed().dataset().n_rows()
    }

    pub(super) fn row_count(&self) -> u64 {
        self.view().row_count()
    }

    pub(super) fn is_number(&self, column: VisibleCol) -> bool {
        self.columns[column].value_category == ValueCategory::Number
    }

    pub(super) fn snapshot(&self) -> AppliedView {
        self.queries.displayed().clone()
    }

    /// Query that produced the currently displayed rows.
    pub(super) fn applied_query(&self) -> &TableQuery {
        self.queries.displayed().query()
    }

    /// Latest submitted filters and sorts, including edits still running or queued.
    pub(super) fn requested_query(&self) -> &TableQuery {
        self.queries.requested()
    }

    pub(super) fn view(&self) -> &Arc<OrderedView> {
        self.queries.displayed().view()
    }

    pub(super) fn queries(&self) -> &QuerySession {
        &self.queries
    }

    pub(super) fn edit_query(&mut self, edit: impl FnOnce(&mut TableQuery)) -> Option<QueryJob> {
        self.queries.edit(edit)
    }

    pub(super) fn edit_columns(
        &mut self,
        edit: ColumnEdit,
        selection: Option<&Selection>,
    ) -> ColumnOutcome {
        match &edit {
            ColumnEdit::Show(ids) => self.queries.withdraw_hide(ids),
            ColumnEdit::Hide(ids) => {
                if let Hide::Deferred(job) = self.queries.hide(ids) {
                    return ColumnOutcome::Waiting(job);
                }
            }
            _ => {}
        }
        self.columns
            .edit(edit, selection)
            .map_or(ColumnOutcome::Unchanged, ColumnOutcome::Changed)
    }

    pub(super) fn finish_query(
        &mut self,
        completed: QueryResult,
        selection: Option<&Selection>,
    ) -> TableUpdate {
        match self.queries.finish(completed) {
            QueryCompletion::Run(job) => TableUpdate::Run(job),
            QueryCompletion::Ignored => TableUpdate::Ignored,
            QueryCompletion::Failed => TableUpdate::Unchanged,
            QueryCompletion::Installed(hide) => {
                self.cache = DisplayCache::new(self.view().clone());
                // Selection coordinates belong to the old row order.
                TableUpdate::Rows(self.apply_hides(hide, None))
            }
            QueryCompletion::Reverted(hide) => self
                .apply_hides(hide, selection)
                .map_or(TableUpdate::Unchanged, TableUpdate::Columns),
        }
    }

    fn apply_hides(
        &mut self,
        hide: std::collections::HashSet<ColumnId>,
        selection: Option<&Selection>,
    ) -> Option<ColumnUpdate> {
        if hide.is_empty() {
            return None;
        }
        self.columns.edit(ColumnEdit::Hide(hide), selection)
    }

    pub(super) fn prefetch(
        &mut self,
        columns: impl IntoIterator<Item = VisibleCol>,
        rows: Range<u64>,
    ) -> Option<&gewu_core::Error> {
        self.cache
            .prefetch(columns.into_iter().map(|c| self.columns[c].id), rows)
    }

    pub(super) fn cell(&self, cell: Cell) -> Option<CellValue> {
        self.cache.cell(self.columns.get(cell.column)?.id, cell.row)
    }

    pub(super) fn cached_cell_text(&self, cell: Cell) -> Option<(&str, bool)> {
        self.cache
            .cached_cell_text(self.columns.get(cell.column)?.id, cell.row)
    }

    pub(super) fn cell_preview(&self, cell: Cell) -> Option<CellValue> {
        self.cache
            .cell_preview(self.columns.get(cell.column)?.id, cell.row)
    }
}

#[cfg(test)]
#[path = "data_tests.rs"]
mod tests;
