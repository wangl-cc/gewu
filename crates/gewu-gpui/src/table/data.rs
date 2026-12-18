//! Translate query changes into grid coordinates and keep cell content scoped to the dataset.
use std::sync::Arc;

use gewu_app::{
    AppliedView, Hide, QueryCompletion, QueryJob, QueryResult, QuerySession, TableQuery,
};
use gewu_core::{ColumnId, Dataset, OrderedView, ValueCategory};

use super::{
    cache::{CellValue, DisplayCache},
    columns::{
        ColumnChange, ColumnEdit, ColumnPresentation, ColumnUpdate, ColumnWidth, SelectedColumns,
        TableColumns, VisibleCol,
    },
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
    pub(super) visible: crate::columns::VisibleColumns,
    pub(super) presentation: ColumnPresentation,
    pub(super) cache: DisplayCache,
}

impl TableData {
    pub(super) fn from_dataset(dataset: Arc<Dataset>) -> Self {
        let visible = dataset.column_infos().into();
        let displayed = AppliedView::new(dataset);
        Self {
            cache: DisplayCache::default(),
            queries: QuerySession::new(displayed),
            presentation: ColumnPresentation::new(&visible),
            visible,
        }
    }

    pub(super) fn columns(&self) -> TableColumns<'_> {
        self.presentation.columns(&self.visible)
    }

    pub(super) fn set_width(&mut self, column: VisibleCol, width: ColumnWidth) {
        self.presentation
            .set_width(self.visible.slots()[column.index()], width);
    }

    pub(super) fn display_cell(&self, row: gewu_core::ViewRow, id: ColumnId) -> Option<Cell> {
        let column = self.columns().position(id)?;
        (row.0 < self.row_count()).then_some(Cell { row, column })
    }

    pub(super) fn source_row_count(&self) -> usize {
        self.queries.displayed().dataset().n_rows()
    }

    pub(super) fn row_count(&self) -> u64 {
        self.view().row_count()
    }

    pub(super) fn is_number(&self, column: VisibleCol) -> bool {
        self.columns()[column].value_category == ValueCategory::Number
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
        self.apply_edit(edit, selection)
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
        self.apply_edit(ColumnEdit::Hide(hide), selection)
    }

    fn apply_edit(
        &mut self,
        edit: ColumnEdit,
        selection: Option<&Selection>,
    ) -> Option<ColumnUpdate> {
        let selected = selection.map(|s| SelectedColumns::capture(s, &self.columns()));
        let change = match edit {
            ColumnEdit::Move { from, to } => self
                .visible
                .move_to(from.index(), to.index())
                .then_some(ColumnChange::Reordered)?,
            ColumnEdit::RestoreOrder => self
                .visible
                .restore_source_order()
                .then_some(ColumnChange::Reordered)?,
            ColumnEdit::Show(ids) => self.visible.show(ids).then_some(ColumnChange::Visibility)?,
            ColumnEdit::Hide(ids) => self
                .visible
                .hide(&ids)
                .then_some(ColumnChange::Visibility)?,
        };
        let selection = selected.and_then(|s| s.remap(&self.columns()));
        Some(ColumnUpdate { change, selection })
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
