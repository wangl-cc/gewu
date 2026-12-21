//! Immutable filtered and ordered views over shared source data.

use std::{collections::HashSet, sync::Arc};

use arrow::{array::ArrayRef, buffer::BooleanBuffer};

use crate::{
    ColumnError, ColumnId, ColumnOperation, ColumnSort, Dataset, Result,
    col_view::ColView,
    column::Column,
    execution::sort::{SortKey, codes_match_arrow_order, sort_source_rows},
    row_ids::RowIds,
};

mod analysis;
mod export;
mod filter;
mod find;
mod reader;
mod rows;
mod selection;
pub use reader::{ColumnReader, Preview};
pub use rows::{SourceRow, ViewRow};

/// Immutable snapshot of filters applied to a [`Dataset`].
/// Owns the selected rows and the information needed to derive facets.
/// Provides column analysis, filter metadata, and sorting.
pub struct FilteredView {
    dataset: Arc<Dataset>,
    /// Source order, both for the full dataset and rows materialized from a filter bitmap.
    rows: RowIds,
    /// One source-row bitmap per filtered column, including conditions that pass every row.
    conditions: Vec<(ColumnId, BooleanBuffer)>,
    /// Their intersection for column scans. None when every source row passes.
    mask: Option<BooleanBuffer>,
}

/// One display order of a fixed selection. Reordering preserves the selection
/// and its dataset. Find and export capture just the rows and columns they need.
pub struct OrderedView {
    filtered: Arc<FilteredView>,
    rows: RowIds,
}

impl FilteredView {
    /// The source shared by this selection and all its orderings.
    pub fn dataset(&self) -> &Arc<Dataset> {
        &self.dataset
    }

    pub fn row_count(&self) -> u64 {
        self.rows.len() as u64
    }

    /// Produce an [`OrderedView`] preserving this view's row order in O(1).
    pub fn unsorted(self: &Arc<Self>) -> Arc<OrderedView> {
        Arc::new(OrderedView {
            filtered: self.clone(),
            rows: self.rows.clone(),
        })
    }

    /// Sort this view's rows independently, leaving `self` unchanged.
    /// Earlier keys take priority. Nulls come last in either direction and
    /// rows tied on every key keep source order. Unknown or repeated columns
    /// return a [`crate::ColumnError`].
    /// Empty sort keys return [`Self::unsorted`] sharing the same row selection.
    pub fn sort(self: &Arc<Self>, sorts: &[ColumnSort]) -> Result<Arc<OrderedView>> {
        let mut seen = HashSet::with_capacity(sorts.len());
        for sort in sorts {
            self.dataset.column(sort.column)?;
            if !seen.insert(sort.column) {
                return Err(crate::ColumnError::Duplicate {
                    operation: crate::ColumnOperation::Sort,
                    column: sort.column,
                }
                .into());
            }
        }
        if sorts.is_empty() {
            return Ok(self.unsorted());
        }

        let mut keys = Vec::with_capacity(sorts.len());
        for sort in sorts {
            let column = self.column(sort.column)?;
            let codes = if codes_match_arrow_order(column.array().data_type()) {
                column.dictionary()?.map(|dictionary| dictionary.as_ref())
            } else {
                None
            };
            keys.push(SortKey {
                array: column.array(),
                descending: sort.descending,
                codes,
            });
        }
        let sorted = sort_source_rows(self.rows.as_slice(), &keys)?;
        Ok(Arc::new(OrderedView {
            filtered: self.clone(),
            rows: RowIds::Selected(sorted.into()),
        }))
    }

    pub(crate) fn column(&self, column: ColumnId) -> Result<&Column, crate::ColumnError> {
        self.dataset.column(column)
    }

    pub(crate) fn column_array(&self, column: ColumnId) -> Result<&ArrayRef, crate::ColumnError> {
        Ok(self.column(column)?.array())
    }

    pub(crate) fn col(&self, column: ColumnId) -> Result<ColView<'_>, crate::ColumnError> {
        Ok(ColView::from_mask(self.column(column)?, self.mask.as_ref()))
    }
}

impl OrderedView {
    /// The selection before sorting, including the conditions used to compute facets.
    pub fn filtered(&self) -> &Arc<FilteredView> {
        &self.filtered
    }

    pub fn row_count(&self) -> u64 {
        self.rows.len() as u64
    }

    /// Validate source IDs and capture their arrays in the caller's display order.
    fn project<T>(
        &self,
        columns: &[ColumnId],
        operation: ColumnOperation,
        capture: impl Fn(ColumnId, ArrayRef) -> T,
    ) -> Result<Vec<T>, ColumnError> {
        let mut seen = HashSet::with_capacity(columns.len());
        columns
            .iter()
            .map(|&column| {
                if !seen.insert(column) {
                    return Err(ColumnError::Duplicate { operation, column });
                }
                Ok(capture(column, self.column_array(column)?.clone()))
            })
            .collect()
    }

    pub(crate) fn column(&self, column: ColumnId) -> Result<&Column, crate::ColumnError> {
        self.filtered.column(column)
    }

    pub(crate) fn column_array(&self, column: ColumnId) -> Result<&ArrayRef, crate::ColumnError> {
        Ok(self.column(column)?.array())
    }
}

#[cfg(test)]
mod analysis_tests;
#[cfg(test)]
mod facets_tests;
#[cfg(test)]
mod numeric_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod workflow_tests;
