//! Run query jobs and publish row and column changes to the grid, Find and document.
use gewu_app::{ColumnEdit, DisplayChange, QueryJob, SortEdit, TableTransition};
use gewu_core::{ColumnId, Filter};

use super::*;

/// The status bar's report of the last table operation. One slot: a newer report replaces
/// an older one, and an operation that succeeds clears its own kind of failure.
pub(super) enum Notice {
    SelectCellToFilter,
    FilterFailed(gewu_core::Error),
    ReadFailed(gewu_core::Error),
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
        let column = self.columns()[column].id;
        self.edit_sort(SortEdit::Cycle { column, multiple }, cx);
    }

    pub(super) fn edit_sort(&mut self, edit: SortEdit, cx: &mut Context<Self>) {
        self.update_session(cx, |session| session.edit_sort(edit));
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
        let id = self.columns()[cell.column].id;
        match self.view().exact_filter_for_cell(id, cell.row) {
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
        self.update_session(cx, |session| session.set_filter(id, filter));
    }

    pub(crate) fn clear_filters(&mut self, cx: &mut Context<Self>) {
        self.update_session(cx, TableSession::clear_filters);
    }

    /// Returns true when the visible order changed immediately.
    pub(super) fn edit_columns(&mut self, edit: ColumnEdit, cx: &mut Context<Self>) -> bool {
        self.update_session(cx, |session| session.edit_columns(edit))
    }

    fn run_query(&mut self, job: QueryJob, cx: &mut Context<Self>) {
        self.query_task = Some(cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { job.run() }).await;
            let _ = this.update(cx, |table, cx| {
                table.update_session(cx, |session| session.finish(result))
            });
        }));
    }

    /// Resolve the grid against the projection immediately before this edit or completion.
    /// Return whether the displayed table changed.
    fn update_session(
        &mut self,
        cx: &mut Context<Self>,
        update: impl FnOnce(&mut TableSession) -> TableTransition,
    ) -> bool {
        let previous = self.session.snapshot().columns().clone();
        let change = match update(&mut self.session) {
            TableTransition::Ignored => return false,
            TableTransition::Requested => {
                cx.notify();
                return false;
            }
            TableTransition::Start(job) => {
                self.run_query(job, cx);
                DisplayChange::Unchanged
            }
            TableTransition::Continue(job) => {
                self.run_query(job, cx);
                return false;
            }
            TableTransition::Publish(change) => {
                if !self.session.is_running() {
                    self.query_task = None;
                }
                change
            }
        };
        let changed = change != DisplayChange::Unchanged;
        if changed {
            if change == DisplayChange::Rows {
                self.grid.replace_rows(self.row_count());
            } else {
                self.grid.remap_columns(
                    &self.presentation.columns(&previous),
                    &self.presentation.columns(self.session.snapshot().columns()),
                );
            }
            self.layouts = layout::GridLayouts::unpainted(self.grid.scroll());
            self.dismiss_stale_overlays(cx);
            if change == DisplayChange::Rows {
                self.refresh_query_panel(cx);
            }
        }
        self.follow_find = false;
        self.find
            .update(cx, |find, cx| find.set_scope(&self.session, change, cx));
        if changed {
            cx.emit(TableEvent::ContextChanged);
        }
        cx.notify();
        changed
    }
}
