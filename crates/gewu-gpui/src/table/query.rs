//! Run query jobs and publish row and column changes to the grid, Find and document.
//! TableData decides when a pending hide takes effect.
use gewu_app::{QueryCompletion, QueryJob, QueryResult};
use gewu_core::{ColumnFilter, ColumnId, Filter};

use super::{
    columns::{ColumnEdit, ColumnUpdate},
    data::ColumnOutcome,
    sort::SortEdit,
    *,
};

/// The status bar's report of the last table operation. One slot: a newer report replaces
/// an older one, and an operation that succeeds clears its own kind of failure.
pub(super) enum Notice {
    SelectCellToFilter,
    FilterFailed(gewu_core::Error),
    CopyFailed(CopyFailure),
}

impl TableView {
    /// Advance the requested ordering even while an earlier sort is running.
    pub(super) fn cycle_sort(
        &mut self,
        column: columns::VisibleCol,
        multiple: bool,
        cx: &mut Context<Self>,
    ) {
        let column = self.data.columns[column].id;
        self.edit_sort(SortEdit::Cycle { column, multiple }, cx);
    }

    pub(super) fn edit_sort(&mut self, edit: SortEdit, cx: &mut Context<Self>) {
        self.edit_query(cx, |query| edit.apply(&mut query.sorts));
    }

    pub(crate) fn filter_selected(&mut self, cx: &mut Context<Self>) {
        let Some(cell) = self.grid.selection().map(|s| s.head) else {
            self.notice = Some(Notice::SelectCellToFilter);
            cx.notify();
            return;
        };
        if matches!(
            self.notice,
            Some(Notice::SelectCellToFilter | Notice::FilterFailed(_))
        ) {
            self.notice = None;
            cx.notify();
        }
        let id = self.data.columns[cell.column].id;
        match self.data.view().exact_filter_for_cell(id, cell.row) {
            Ok(Some(filter)) => self.set_filter(filter.column, Some(filter.filter), cx),
            Ok(None) => (),
            Err(error) => {
                self.notice = Some(Notice::FilterFailed(error));
                cx.notify();
            }
        }
    }

    pub(super) fn set_filter(
        &mut self,
        id: ColumnId,
        filter: Option<Filter>,
        cx: &mut Context<Self>,
    ) {
        self.edit_query(cx, |query| {
            query.filters.retain(|f| f.column != id);
            if let Some(filter) = filter {
                query.filters.push(ColumnFilter { column: id, filter });
            }
        });
    }

    pub(crate) fn clear_filters(&mut self, cx: &mut Context<Self>) {
        self.edit_query(cx, |q| q.filters.clear());
    }

    pub(super) fn edit_query(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut TableQuery),
    ) {
        let job = self.data.edit_query(edit);
        self.run_query(job, cx);
    }

    /// Returns true when the visible order changed immediately.
    pub(super) fn edit_columns(&mut self, edit: ColumnEdit, cx: &mut Context<Self>) -> bool {
        match self.data.edit_columns(edit, self.grid.selection()) {
            ColumnOutcome::Waiting(job) => self.run_query(job, cx),
            ColumnOutcome::Changed(update) => {
                self.publish_grid_change(Some(update), cx);
                cx.notify();
                return true;
            }
            ColumnOutcome::Unchanged => {}
        }
        false
    }

    fn run_query(&mut self, job: Option<QueryJob>, cx: &mut Context<Self>) {
        if let Some(mut job) = job {
            self.find.update(cx, |find, cx| find.set_view(None, cx));
            self.query_task = Some(cx.spawn(async move |this, cx| {
                loop {
                    let result = cx.background_spawn(async move { job.run() }).await;
                    let next = this.update(cx, |table, cx| table.finish_query(result, cx));
                    match next {
                        Ok(Some(next)) => job = next,
                        _ => break,
                    }
                }
            }));
        }
        cx.notify();
    }

    fn finish_query(&mut self, result: QueryResult, cx: &mut Context<Self>) -> Option<QueryJob> {
        let (completion, columns) = self.data.finish_query(result, self.grid.selection());
        match completion {
            QueryCompletion::Run(next) => return Some(next),
            QueryCompletion::Ignored => return None,
            QueryCompletion::Installed => {
                self.grid.set_rows(self.data.row_count());
                self.publish_grid_change(columns, cx);
                self.refresh_query_panel(cx);
            }
            QueryCompletion::Reverted if columns.is_some() => self.publish_grid_change(columns, cx),
            QueryCompletion::Reverted | QueryCompletion::Failed => {}
        }
        self.query_task = None;
        self.find.update(cx, |find, cx| {
            find.set_view(Some(self.data.view().clone()), cx)
        });
        cx.notify();
        None
    }

    /// Publish one context change even when new rows and a deferred hide arrive together.
    fn publish_grid_change(&mut self, columns: Option<ColumnUpdate>, cx: &mut Context<Self>) {
        self.layouts = layout::GridLayouts::unpainted(self.grid.scroll());
        self.grid.reset_interaction();
        // Only a column edit within the same row order can carry selection forward.
        match columns {
            Some(update) => {
                self.set_selection(update.selection, cx);
                self.sync_find_columns(update.change, cx);
            }
            None => self.set_selection(None, cx),
        }
        self.dismiss_stale_overlays();
        cx.emit(TableEvent::ContextChanged);
    }
}
