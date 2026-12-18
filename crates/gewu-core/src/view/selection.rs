//! Filtered views own the condition bitmaps. Editors borrow them to compute membership.

use std::sync::Arc;

use arrow::buffer::BooleanBuffer;

use super::FilteredView;
use crate::{ColumnId, Dataset, Result, row_ids::RowIds};

impl FilteredView {
    pub(crate) fn from_conditions(
        dataset: Arc<Dataset>,
        conditions: Vec<(ColumnId, BooleanBuffer)>,
    ) -> Arc<Self> {
        let mut rows = RowIds::All(dataset.n_rows());
        let mut mask = None;
        if let Some(bits) = intersect(conditions.iter()) {
            let count = bits.count_set_bits();
            if count != dataset.n_rows() {
                let mut ids = Vec::with_capacity(count);
                ids.extend(bits.set_indices_u32());
                rows = RowIds::Selected(ids.into());
                mask = Some(bits);
            }
        }
        Arc::new(Self {
            dataset,
            rows,
            conditions,
            mask,
        })
    }

    /// Derive a view of the source rows matching all filters in this snapshot
    /// except the one on `column`. The result may include rows absent from `self`.
    /// Returns the same view if `column` has no filter. Calling `facet` on the
    /// derived view removes another filter without restoring the first.
    ///
    /// This can allocate a row index for the result. For a filter editor use
    /// [`Self::filter_choices`] or [`Self::filter_distribution`] to scan the masks directly.
    pub fn facet(self: &Arc<Self>, column: ColumnId) -> Result<Arc<Self>> {
        self.dataset.column(column)?;
        let Some(others) = self.excluding(column) else {
            return Ok(self.clone());
        };
        Ok(Self::from_conditions(
            self.dataset.clone(),
            others.cloned().collect(),
        ))
    }

    /// Editors only need membership, so skip building a view and its row IDs.
    pub(super) fn facet_mask(&self, column: ColumnId) -> Option<BooleanBuffer> {
        match self.excluding(column) {
            Some(others) => intersect(others),
            None => self.mask.clone(),
        }
    }

    /// Each filtered column occurs once. None means the current selection already applies.
    fn excluding(
        &self,
        column: ColumnId,
    ) -> Option<impl Iterator<Item = &(ColumnId, BooleanBuffer)>> {
        let i = self.conditions.iter().position(|(id, _)| *id == column)?;
        Some(self.conditions[..i].iter().chain(&self.conditions[i + 1..]))
    }
}

fn intersect<'a>(
    conditions: impl Iterator<Item = &'a (ColumnId, BooleanBuffer)>,
) -> Option<BooleanBuffer> {
    let mut masks = conditions.map(|(_, bits)| bits);
    let first = masks.next()?.clone();
    Some(masks.fold(first, |acc, bits| &acc & bits))
}

#[cfg(test)]
mod tests {
    use crate::{ColumnFilter, Filter, row_ids::RowIds};

    #[test]
    fn all_passing_conditions_preserve_facets_without_materializing_row_ids() {
        let data = crate::dataset::fixture::sample();
        let id = data.column_id("id").unwrap();
        let selected = data
            .filter(&[ColumnFilter {
                column: id,
                filter: Filter::NotNull,
            }])
            .unwrap();
        assert!(matches!(selected.rows, RowIds::All(6)));
        assert!(!std::sync::Arc::ptr_eq(
            &selected,
            &selected.facet(id).unwrap()
        ));
        let ordered = selected.unsorted();
        assert!(std::sync::Arc::ptr_eq(ordered.filtered(), &selected));
        assert!(std::sync::Arc::ptr_eq(ordered.filtered().dataset(), &data));
    }
}
