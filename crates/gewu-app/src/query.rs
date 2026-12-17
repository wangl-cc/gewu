//! Coalesce edits against the displayed table while one query is executing.
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gewu_core::{Error, Result};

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

/// The change to the displayed table after delivering a completed query.
pub enum QueryCompletion {
    /// This result does not belong to the active job.
    Ignored,
    /// Later edits returned to the already displayed query.
    Reverted,
    /// The current job failed. The displayed view is still usable.
    Failed,
    Installed,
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
            return self
                .start(completed.result.ok())
                .map_or(QueryCompletion::Reverted, QueryCompletion::Run);
        }
        if &self.requested == self.displayed.query() {
            self.phase = Phase::Idle;
            return QueryCompletion::Reverted;
        }
        match completed.result {
            Ok(view) => {
                self.requested = view.query().clone();
                self.displayed = view;
                self.phase = Phase::Idle;
                QueryCompletion::Installed
            }
            Err(error) => {
                self.requested = self.displayed.query().clone();
                self.phase = Phase::Failed(error);
                QueryCompletion::Failed
            }
        }
    }
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;
