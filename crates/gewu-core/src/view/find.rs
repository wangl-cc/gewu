//! Capture cell-level Find snapshots without changing the current view.

use super::OrderedView;
use crate::{ColumnId, ColumnOperation, Find, Result};

impl OrderedView {
    /// Capture a view, query and ordered visible-column scope for cell Find.
    /// Preparation is cheap and does not scan rows. The returned session remains
    /// valid after later view changes. Matches follow display row order, then
    /// the supplied column order. An empty scope has no matches.
    ///
    /// Rejects unknown or repeated columns and queries empty after trimming.
    pub fn find(&self, query: &str, columns: &[ColumnId]) -> Result<Find> {
        let columns = self.project(columns, ColumnOperation::Find, |id, array| (id, array))?;
        Ok(Find::new(columns, self.rows.clone(), query)?)
    }
}
