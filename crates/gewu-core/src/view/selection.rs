//! Filtered views own the condition bitmaps. Editors borrow them to compute membership.

use std::sync::Arc;

use arrow::buffer::BooleanBuffer;

use super::FilteredView;
use crate::{ColumnId, Dataset, row_ids::RowIds};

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

    /// Reuse the displayed mask unless this column has a condition to omit.
    pub(super) fn facet_mask(&self, column: ColumnId) -> Option<BooleanBuffer> {
        let Some(i) = self.conditions.iter().position(|(id, _)| *id == column) else {
            return self.mask.clone();
        };
        intersect(self.conditions[..i].iter().chain(&self.conditions[i + 1..]))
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
    fn all_passing_conditions_share_all_rows() {
        let data = crate::dataset::fixture::sample();
        let id = data.column_id("id").unwrap();
        let selected = data
            .filter(&[ColumnFilter {
                column: id,
                filter: Filter::NotNull,
            }])
            .unwrap();
        assert!(matches!(selected.rows, RowIds::All(6)));
        assert!(selected.mask.is_none());
        let ordered = selected.unsorted();
        assert!(std::sync::Arc::ptr_eq(ordered.filtered(), &selected));
        assert!(std::sync::Arc::ptr_eq(ordered.filtered().dataset(), &data));
    }
}
