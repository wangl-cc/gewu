//! Run query jobs and publish row and column changes to the grid, Find and document.
use gewu_app::{ColumnEdit, DisplayChange, QueryJob, SortEdit, TableTransition};
use gewu_core::{ColumnId, Filter};

use super::{columns::SelectedColumns, *};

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
        let transition = self.session.edit_sort(edit);
        self.apply_transition(transition, None, cx);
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
        let transition = self.session.set_filter(id, filter);
        self.apply_transition(transition, None, cx);
    }

    pub(crate) fn clear_filters(&mut self, cx: &mut Context<Self>) {
        let transition = self.session.clear_filters();
        self.apply_transition(transition, None, cx);
    }

    fn selected_columns(&self) -> Option<SelectedColumns> {
        self.grid
            .selection()
            .map(|s| SelectedColumns::capture(s, &self.columns()))
    }

    /// Returns true when the visible order changed immediately.
    pub(super) fn edit_columns(&mut self, edit: ColumnEdit, cx: &mut Context<Self>) -> bool {
        let selected = self.selected_columns();
        let transition = self.session.edit_columns(edit);
        let changed = matches!(transition, TableTransition::Columns(_));
        self.apply_transition(transition, selected, cx);
        changed
    }

    fn run_query(&mut self, mut job: QueryJob, cx: &mut Context<Self>) {
        self.query_task = Some(cx.spawn(async move |this, cx| {
            loop {
                let result = cx.background_spawn(async move { job.run() }).await;
                let next = this.update(cx, |table, cx| {
                    let selected = table.selected_columns();
                    let transition = table.session.finish(result);
                    table.apply_transition(transition, selected, cx)
                });
                match next {
                    Ok(Some(next)) => job = next,
                    _ => break,
                }
            }
        }));
    }

    /// Publish the committed grid once, after its selection and hit targets agree with it.
    fn apply_transition(
        &mut self,
        transition: TableTransition,
        selected: Option<SelectedColumns>,
        cx: &mut Context<Self>,
    ) -> Option<QueryJob> {
        let change = match transition {
            TableTransition::Ignored => return None,
            TableTransition::Requested => {
                cx.notify();
                return None;
            }
            TableTransition::Start(job) => {
                self.run_query(job, cx);
                DisplayChange::Unchanged
            }
            TableTransition::Continue(job) => return Some(job),
            TableTransition::Columns(change) => DisplayChange::Columns(change),
            TableTransition::Settled(change) => {
                self.query_task = None;
                change
            }
        };
        if change != DisplayChange::Unchanged {
            let rows_changed = matches!(change, DisplayChange::Rows { .. });
            let selection = if rows_changed {
                self.grid.set_rows(self.row_count());
                None
            } else {
                selected.and_then(|s| s.remap(&self.columns()))
            };
            self.grid.reset_interaction(selection);
            self.layouts = layout::GridLayouts::unpainted(self.grid.scroll());
            self.dismiss_stale_overlays(cx);
            if rows_changed {
                self.refresh_query_panel(cx);
            }
        }
        self.find
            .update(cx, |find, cx| find.set_scope(&self.session, change, cx));
        if change != DisplayChange::Unchanged {
            cx.emit(TableEvent::ContextChanged);
        }
        cx.notify();
        None
    }
}
