//! Immutable filtered and ordered views over shared source data.

use std::{collections::HashSet, sync::Arc};

use arrow::array::ArrayRef;

use crate::{
    ColumnId, ColumnSort, Dataset, Result,
    col_view::ColView,
    column::Column,
    execution::sort::{SortKey, codes_match_arrow_order, sort_source_rows},
    row_ids::RowIds,
};

mod analysis;
mod column_segment;
mod export;
mod filter;
mod find;
mod reader;
mod selection;
pub use column_segment::{FormattedColumnSegment, SourceRow, ViewRow};
pub use reader::{ColumnReader, Preview};
pub(crate) use selection::FilterSelection;

/// Immutable snapshot of filters applied to a [`Dataset`].
/// Owns the selected rows and the information needed to derive facets.
/// Provides column analysis, filter metadata, and sorting.
pub struct FilteredView {
    dataset: Arc<Dataset>,
    /// Source order, both for the full dataset and rows materialized from a filter bitmap.
    rows: RowIds,
    /// Filter bitmaps behind `rows`; empty for an unfiltered view.
    selection: FilterSelection,
}

/// One display order of a fixed selection. Reordering preserves the selection
/// and its dataset. Find and export capture just the rows and columns they need.
pub struct OrderedView {
    filtered: Arc<FilteredView>,
    rows: RowIds,
}

impl FilteredView {
    pub(crate) fn all(dataset: Arc<Dataset>) -> Arc<Self> {
        let n_rows = dataset.n_rows();
        Arc::new(Self {
            dataset,
            rows: RowIds::All(n_rows),
            selection: FilterSelection::default(),
        })
    }

    /// A view of the rows selected by `selection`'s bitmaps, materializing their row IDs once.
    pub(crate) fn selected(dataset: Arc<Dataset>, selection: FilterSelection) -> Arc<Self> {
        let Some(mask) = selection.mask() else {
            return Self::all(dataset);
        };
        let count = mask.count_set_bits();
        let rows = if count == dataset.n_rows() {
            RowIds::All(dataset.n_rows())
        } else {
            let mut ids = Vec::with_capacity(count);
            ids.extend(mask.set_indices_u32());
            RowIds::Selected(ids.into())
        };
        Arc::new(Self {
            dataset,
            rows,
            selection,
        })
    }

    /// Derive a view of the source rows matching all filters in this snapshot
    /// except the one on `column`. The result may include rows absent from `self`.
    /// Returns the same view if `column` has no filter. Calling `facet` on the
    /// derived view removes another filter without restoring the first.
    pub fn facet(self: &Arc<Self>, column: ColumnId) -> Result<Arc<Self>> {
        self.dataset.column(column)?;
        if !self.selection.constrains(column) {
            return Ok(self.clone());
        }
        Ok(Self::selected(
            self.dataset.clone(),
            self.selection.without(column),
        ))
    }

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
        let mut sorted: Vec<_> = self.rows.as_slice().iter_u32().collect();
        sort_source_rows(&mut sorted, &keys)?;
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
        let mask = if self.rows.len() == self.dataset.n_rows() {
            None
        } else {
            self.selection.mask()
        };
        Ok(ColView::from_mask(self.column(column)?, mask))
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
