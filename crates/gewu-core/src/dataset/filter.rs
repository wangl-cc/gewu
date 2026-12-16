//! Filter validation and execution over the full dataset.

use std::{collections::HashSet, sync::Arc};

use super::Dataset;
use crate::{ColumnFilter, FilteredView, Result, view::FilterSelection};

impl Dataset {
    /// Filter the full dataset, producing an independent [`FilteredView`].
    /// Rows must satisfy every condition. Unknown or repeated columns and
    /// conditions that cannot be bound to their column type return an error.
    /// Each condition retains a bitmap over the full dataset so [`FilteredView::facet`]
    /// can omit it without evaluating the other predicates again.
    /// Empty filter lists return [`Self::unfiltered`] with zero row-ID allocation.
    pub fn filter(self: &Arc<Self>, filters: &[ColumnFilter]) -> Result<Arc<FilteredView>> {
        let mut seen = HashSet::with_capacity(filters.len());
        for f in filters {
            self.column(f.column)?;
            if !seen.insert(f.column) {
                return Err(crate::ColumnError::Duplicate {
                    operation: crate::ColumnOperation::Filter,
                    column: f.column,
                }
                .into());
            }
        }
        if filters.is_empty() {
            return Ok(self.unfiltered());
        }

        // Reject invalid conditions before evaluating any full-range selection.
        let predicates = filters
            .iter()
            .map(|f| Ok((f.column, self.column(f.column)?.compile_filter(&f.filter)?)))
            .collect::<Result<Vec<_>>>()?;

        // Keep each condition's full-range bitmap so facets can combine the
        // other columns' bitmaps without re-running predicates.
        let conditions = predicates
            .into_iter()
            .map(|(column, predicate)| (column, predicate.select(0..self.n_rows)))
            .collect();
        Ok(FilteredView::selected(
            self.clone(),
            FilterSelection::new(conditions),
        ))
    }
}
