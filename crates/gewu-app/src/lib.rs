//! Immutable application snapshots shared by queries, analyses and table windows.
#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use std::sync::Arc;

use gewu_core::{Dataset, FilteredView, OrderedView, Result};

mod analysis;
mod columns;
pub mod find;
pub mod import;
mod sort;
mod table;
mod table_query;
pub use analysis::Analyses;
pub use columns::{ColumnEdit, SOURCE_ROW_LABEL, VisibleColumns};
pub use sort::SortEdit;
pub use table::{
    Conditions, DisplayChange, QueryJob, QueryResult, TableSession, TableSnapshot, TableTransition,
};
pub use table_query::TableQuery;

/// One displayed result. Cloning preserves the identity of its dataset, rows and analyses.
#[derive(Clone)]
pub struct AppliedView {
    query: Arc<TableQuery>,
    analyses: Arc<Analyses>,
    view: Arc<OrderedView>,
}

impl AppliedView {
    pub fn new(dataset: Arc<Dataset>) -> Self {
        let filtered = dataset.unfiltered();
        let view = filtered.unsorted();
        Self {
            query: Arc::default(),
            analyses: Arc::new(Analyses::new(filtered)),
            view,
        }
    }

    /// Apply to the full dataset. An unchanged query retains the ordered view; changing
    /// only the sort retains the filter result and all its cached analyses.
    pub fn applying(&self, query: Arc<TableQuery>) -> Result<Self> {
        if query == self.query {
            return Ok(self.clone());
        }
        let analyses = if query.filters() == self.query.filters() {
            self.analyses.clone()
        } else {
            Arc::new(Analyses::new(self.dataset().filter(query.filters())?))
        };
        let view = analyses.rows.sort(query.sorts())?;
        Ok(Self {
            query,
            analyses,
            view,
        })
    }

    pub fn dataset(&self) -> &Arc<Dataset> {
        self.filtered().dataset()
    }

    pub fn query(&self) -> &Arc<TableQuery> {
        &self.query
    }

    pub fn filtered(&self) -> &Arc<FilteredView> {
        self.view.filtered()
    }

    pub fn view(&self) -> &Arc<OrderedView> {
        &self.view
    }

    /// Shared per filtered result. Holding this handle does not retain any row order.
    pub fn analyses(&self) -> &Arc<Analyses> {
        &self.analyses
    }
}

#[cfg(test)]
#[path = "snapshot_tests.rs"]
mod tests;
