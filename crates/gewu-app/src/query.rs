//! Coalesce edits against the displayed table while one query is executing.
use std::{
    collections::HashSet,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use gewu_core::{ColumnId, Error, Result};

use crate::{AppliedView, TableQuery};

enum Phase {
    Idle,
    Running(Arc<Dispatch>),
    Failed(Error),
}

/// A document's displayed snapshot and latest requested sort/filter settings.
pub struct QuerySession {
    displayed: AppliedView,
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

/// Whether a hide needs a change to the query before it can be committed.
pub enum Hide {
    Immediate,
    /// Start the returned job if the session was idle.
    Deferred(Option<QueryJob>),
}

/// The change to the displayed table after delivering a completed query.
pub enum QueryCompletion {
    /// This result does not belong to the active job.
    Ignored,
    /// Later edits returned to the already displayed query.
    Reverted(HashSet<ColumnId>),
    /// The current job failed. The displayed view is still usable.
    Failed,
    /// Replace the rows and hide the returned columns in the same transition.
    Installed(HashSet<ColumnId>),
    Run(QueryJob),
}

impl QueryJob {
    pub fn run(self) -> QueryResult {
        let requested = self.dispatch.latest().clone();
        let base = self
            .reusable
            .filter(|view| view.query().filters == requested.filters)
            .unwrap_or(self.displayed);
        QueryResult {
            dispatch: self.dispatch,
            result: base.apply_ordered_query(requested.clone()),
            requested,
        }
    }
}

impl QuerySession {
    pub fn new(displayed: AppliedView) -> Self {
        Self {
            requested: displayed.query().clone(),
            displayed,
            phase: Phase::Idle,
            pending_hides: HashSet::new(),
        }
    }

    pub fn displayed(&self) -> &AppliedView {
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
        let queries = [self.displayed.query().as_ref(), self.requested()];
        Conditions {
            filtered: queries
                .iter()
                .flat_map(|q| q.filters.iter().map(|f| f.column))
                .filter(|id| ids.contains(id))
                .collect(),
            sorted: queries
                .iter()
                .flat_map(|q| q.sorts.iter().map(|s| s.column))
                .filter(|id| ids.contains(id))
                .collect(),
        }
    }

    /// Keep conditioned columns visible until the removal of their rules has settled.
    pub fn hide(&mut self, ids: &HashSet<ColumnId>) -> Hide {
        if !self.conditions_on(ids).any() {
            return Hide::Immediate;
        }
        self.pending_hides.extend(ids);
        Hide::Deferred(self.edit(|query| {
            query.filters.retain(|f| !ids.contains(&f.column));
            query.sorts.retain(|s| !ids.contains(&s.column));
        }))
    }

    /// Explicitly showing a column withdraws its hide even when it is still visible.
    pub fn withdraw_hide(&mut self, ids: &HashSet<ColumnId>) {
        self.pending_hides.retain(|id| !ids.contains(id));
    }

    fn committed_hides(&mut self) -> HashSet<ColumnId> {
        let mut ids = std::mem::take(&mut self.pending_hides);
        if !ids.is_empty() {
            let query = self.displayed.query();
            for id in query
                .filters
                .iter()
                .map(|f| f.column)
                .chain(query.sorts.iter().map(|s| s.column))
            {
                ids.remove(&id);
            }
        }
        ids
    }

    /// Apply an edit to the latest request. An active job always finishes before a new one starts.
    pub fn edit(&mut self, edit: impl FnOnce(&mut TableQuery)) -> Option<QueryJob> {
        edit(Arc::make_mut(&mut self.requested));
        TableQuery::order_filters(&mut self.requested);
        if let Phase::Running(dispatch) = &self.phase {
            *dispatch.latest() = self.requested.clone();
            return None;
        }
        self.start(None)
    }

    fn start(&mut self, previous: Option<AppliedView>) -> Option<QueryJob> {
        if &self.requested == self.displayed.query() {
            self.phase = Phase::Idle;
            return None;
        }
        let dispatch = Arc::new(Dispatch(Mutex::new(self.requested.clone())));
        self.phase = Phase::Running(dispatch.clone());
        Some(QueryJob {
            dispatch,
            displayed: self.displayed.clone(),
            reusable: previous.filter(|view| {
                view.query().filters == self.requested.filters
                    && view.query().filters != self.displayed.query().filters
            }),
        })
    }

    /// Publish only a current result. A failed current edit restores the displayed query as
    /// the starting point for the next edit. An obsolete success can supply filtered rows to the
    /// next sort.
    pub fn finish(&mut self, completed: QueryResult) -> QueryCompletion {
        if !matches!(&self.phase, Phase::Running(active) if Arc::ptr_eq(active, &completed.dispatch))
        {
            return QueryCompletion::Ignored;
        }
        if completed.requested != self.requested {
            return self.start(completed.result.ok()).map_or_else(
                || QueryCompletion::Reverted(self.committed_hides()),
                QueryCompletion::Run,
            );
        }
        if &self.requested == self.displayed.query() {
            self.phase = Phase::Idle;
            return QueryCompletion::Reverted(self.committed_hides());
        }
        match completed.result {
            Ok(view) => {
                self.requested = view.query().clone();
                self.displayed = view;
                self.phase = Phase::Idle;
                QueryCompletion::Installed(self.committed_hides())
            }
            Err(error) => {
                self.requested = self.displayed.query().clone();
                self.pending_hides.clear();
                self.phase = Phase::Failed(error);
                QueryCompletion::Failed
            }
        }
    }
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;
