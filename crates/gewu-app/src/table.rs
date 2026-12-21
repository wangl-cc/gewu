//! Coalesce edits against the displayed table while one query is executing.
use std::{
    collections::HashSet,
    ops::Range,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use gewu_core::{ColumnId, Error, Export, ExportData, Filter, Find, Result};

use crate::{AppliedView, ColumnEdit, SortEdit, TableQuery, VisibleColumns};

enum Phase {
    Idle,
    Running(Arc<Dispatch>),
    Failed(Error),
}

/// The rows and column projection published together to the grid and its consumers.
#[derive(Clone)]
pub struct TableSnapshot {
    applied: AppliedView,
    columns: VisibleColumns,
}

impl TableSnapshot {
    pub fn applied(&self) -> &AppliedView {
        &self.applied
    }

    pub fn columns(&self) -> &VisibleColumns {
        &self.columns
    }

    /// Freeze the displayed rows and visible columns for a file export.
    /// An empty projection cannot be exported.
    pub fn export(&self) -> Result<Export> {
        self.applied.view().export(self.columns.ids())
    }

    /// Capture displayed row ranges for copying, in the same column order as export.
    /// Ranges are clipped to this snapshot. An empty projection is rejected.
    pub fn select_rows(&self, ranges: &[Range<u64>]) -> Result<ExportData> {
        self.applied.view().select_rows(ranges, self.columns.ids())
    }

    pub(crate) fn find(&self, text: &str) -> Result<Find> {
        self.applied.view().find(text, self.columns.ids())
    }
}

/// Owns one table's edits. Only the foreground session writes the column order.
pub struct TableSession {
    displayed: TableSnapshot,
    requested: Arc<TableQuery>,
    phase: Phase,
    pending_hides: HashSet<ColumnId>,
}

// One identity per dispatch. The worker snapshots the latest edits under a short lock.
// Neither executing a query nor applying an edit holds the lock.
struct Dispatch(Mutex<Arc<TableQuery>>);

impl Dispatch {
    fn latest(&self) -> MutexGuard<'_, Arc<TableQuery>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Work to run away from the UI thread. Edits coalesce until the worker starts.
pub struct QueryJob {
    dispatch: Arc<Dispatch>,
    displayed: AppliedView,
    reusable: Option<AppliedView>,
}

/// The result and identity of a single query job.
pub struct QueryResult {
    dispatch: Arc<Dispatch>,
    requested: Arc<TableQuery>,
    result: Result<AppliedView>,
}

/// Conditions a hide would remove from either the displayed result or the latest request.
pub struct Conditions {
    pub filtered: HashSet<ColumnId>,
    pub sorted: HashSet<ColumnId>,
}

impl Conditions {
    pub fn any(&self) -> bool {
        !self.filtered.is_empty() || !self.sorted.is_empty()
    }
}

/// An edit or a delivered result advances the table exactly once.
#[must_use]
pub enum TableTransition {
    /// A stale command, a no-op column edit or another dispatch's result.
    Ignored,
    /// Refresh requested conditions without starting another worker.
    Requested,
    Start(QueryJob),
    Continue(QueryJob),
    /// An immediate column edit or the final result of a query.
    Publish(DisplayChange),
}

/// What the grid must update. A new row order supersedes any simultaneous column change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayChange {
    /// Suspend or resume Find without invalidating the grid.
    Unchanged,
    Reordered,
    Visibility,
    Rows,
}

impl QueryJob {
    pub fn run(self) -> QueryResult {
        let requested = self.dispatch.latest().clone();
        let base = self
            .reusable
            .filter(|view| view.query().filters() == requested.filters())
            .unwrap_or(self.displayed);
        QueryResult {
            dispatch: self.dispatch,
            result: base.applying(requested.clone()),
            requested,
        }
    }
}

impl TableSession {
    pub fn new(displayed: AppliedView) -> Self {
        Self {
            requested: displayed.query().clone(),
            displayed: TableSnapshot {
                columns: VisibleColumns::new(displayed.dataset()),
                applied: displayed,
            },
            phase: Phase::Idle,
            pending_hides: HashSet::new(),
        }
    }

    pub fn snapshot(&self) -> &TableSnapshot {
        &self.displayed
    }

    pub fn requested(&self) -> &TableQuery {
        &self.requested
    }

    pub fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Running(_))
    }

    pub fn error(&self) -> Option<&Error> {
        match &self.phase {
            Phase::Failed(error) => Some(error),
            _ => None,
        }
    }

    pub fn conditions_on(&self, ids: &HashSet<ColumnId>) -> Conditions {
        let queries = [self.displayed.applied.query().as_ref(), self.requested()];
        Conditions {
            filtered: queries
                .iter()
                .flat_map(|q| q.filters().iter().map(|f| f.column))
                .filter(|id| ids.contains(id))
                .collect(),
            sorted: queries
                .iter()
                .flat_map(|q| q.sorts().iter().map(|s| s.column))
                .filter(|id| ids.contains(id))
                .collect(),
        }
    }

    /// A stale command must not add a rule for a hidden column or clear other rules.
    pub fn edit_sort(&mut self, edit: SortEdit) -> TableTransition {
        let column = match &edit {
            SortEdit::Cycle { column, .. } | SortEdit::Choose { column, .. } => Some(*column),
            SortEdit::SetDirection(sort) => Some(sort.column),
            SortEdit::MoveBy { .. }
            | SortEdit::MoveTo { .. }
            | SortEdit::Remove(_)
            | SortEdit::Clear => None,
        };
        if column.is_some_and(|id| !self.displayed.columns.contains(id)) {
            return TableTransition::Ignored;
        }
        self.edit(|q| q.edit_sort(edit))
    }

    pub fn set_filter(&mut self, id: ColumnId, filter: Option<Filter>) -> TableTransition {
        if !self.displayed.columns.contains(id) {
            return TableTransition::Ignored;
        }
        self.edit(|q| match filter {
            Some(filter) => q.set_filter(id, filter),
            None => q.remove_filter(id),
        })
    }

    pub fn clear_filters(&mut self) -> TableTransition {
        self.edit(TableQuery::clear_filters)
    }

    pub fn edit_columns(&mut self, edit: ColumnEdit) -> TableTransition {
        use DisplayChange::{Reordered, Visibility};

        let change = match edit {
            ColumnEdit::Hide(ids) => {
                // If any member has a condition, the whole batch waits for the query.
                if !ids.is_disjoint(&self.pending_hides) || self.conditions_on(&ids).any() {
                    self.pending_hides.extend(&ids);
                    return self.edit(|query| query.remove_conditions(&ids));
                }
                self.displayed.columns.hide(&ids).then_some(Visibility)
            }
            ColumnEdit::Show(ids) => {
                // Showing a still-visible column withdraws its pending hide.
                self.pending_hides.retain(|id| !ids.contains(id));
                self.displayed.columns.show(ids).then_some(Visibility)
            }
            ColumnEdit::Move { from, to } => self
                .displayed
                .columns
                .move_to(from, to)
                .then_some(Reordered),
            ColumnEdit::RestoreOrder => self
                .displayed
                .columns
                .restore_source_order()
                .then_some(Reordered),
        };
        change.map_or(TableTransition::Ignored, TableTransition::Publish)
    }

    /// A restored condition keeps its column visible. Resolve against the latest column order.
    fn settle(&mut self, rows_changed: bool) -> TableTransition {
        self.phase = Phase::Idle;
        let mut hides = std::mem::take(&mut self.pending_hides);
        if !hides.is_empty() {
            let query = self.displayed.applied.query();
            for filter in query.filters() {
                hides.remove(&filter.column);
            }
            for sort in query.sorts() {
                hides.remove(&sort.column);
            }
        }
        let hidden = !hides.is_empty() && self.displayed.columns.hide(&hides);
        TableTransition::Publish(if rows_changed {
            DisplayChange::Rows
        } else if hidden {
            DisplayChange::Visibility
        } else {
            DisplayChange::Unchanged
        })
    }

    /// Apply an edit to the latest request. An active job always finishes before a new one starts.
    fn edit(&mut self, edit: impl FnOnce(&mut TableQuery)) -> TableTransition {
        edit(Arc::make_mut(&mut self.requested));
        if let Phase::Running(dispatch) = &self.phase {
            *dispatch.latest() = self.requested.clone();
            return TableTransition::Requested;
        }
        if &self.requested == self.displayed.applied.query() {
            self.phase = Phase::Idle;
            return TableTransition::Requested;
        }
        TableTransition::Start(self.start(None))
    }

    fn start(&mut self, previous: Option<AppliedView>) -> QueryJob {
        let dispatch = Arc::new(Dispatch(Mutex::new(self.requested.clone())));
        self.phase = Phase::Running(dispatch.clone());
        QueryJob {
            dispatch,
            displayed: self.displayed.applied.clone(),
            reusable: previous.filter(|view| {
                view.query().filters() == self.requested.filters()
                    && view.query().filters() != self.displayed.applied.query().filters()
            }),
        }
    }

    /// Publish only a current result. A failed current edit restores the displayed query as
    /// the starting point for the next edit. An obsolete success can supply filtered rows to the
    /// next sort.
    pub fn finish(&mut self, completed: QueryResult) -> TableTransition {
        if !matches!(&self.phase, Phase::Running(active) if Arc::ptr_eq(active, &completed.dispatch))
        {
            return TableTransition::Ignored;
        }
        if &self.requested == self.displayed.applied.query() {
            return self.settle(false);
        }
        if completed.requested != self.requested {
            return TableTransition::Continue(self.start(completed.result.ok()));
        }
        match completed.result {
            Ok(view) => {
                self.requested = view.query().clone();
                self.displayed.applied = view;
                self.settle(true)
            }
            Err(error) => {
                self.requested = self.displayed.applied.query().clone();
                self.pending_hides.clear();
                self.phase = Phase::Failed(error);
                TableTransition::Publish(DisplayChange::Unchanged)
            }
        }
    }
}

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;
