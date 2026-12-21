//! Capture validated export snapshots from an [`OrderedView`].

use std::{collections::BTreeSet, ops::Range, sync::Arc};

use super::OrderedView;
use crate::{ColumnId, Export, ExportData, Result, file::export::ExportRows};

impl OrderedView {
    /// Freeze all displayed rows and the requested columns for file export.
    /// The source identity stays pinned even if the table is closed or reloaded.
    pub fn export(&self, columns: &[ColumnId]) -> Result<Export> {
        let data = self.select_rows(std::slice::from_ref(&(0..self.row_count())), columns)?;
        Ok(Export::new(self.filtered.dataset.source.clone(), data))
    }

    /// Share the selected columns and row order without copying cells or row IDs.
    /// Ranges are clipped to the view and visited in order, including overlaps.
    /// Rejects empty column lists, duplicates and unknown columns.
    pub fn select_rows(&self, ranges: &[Range<u64>], columns: &[ColumnId]) -> Result<ExportData> {
        if columns.is_empty() {
            return Err(crate::ColumnError::EmptySelection {
                operation: crate::ColumnOperation::Export,
            }
            .into());
        }
        let mut seen = BTreeSet::new();
        let arrays = columns
            .iter()
            .map(|&column| {
                if !seen.insert(column) {
                    return Err(crate::ColumnError::Duplicate {
                        operation: crate::ColumnOperation::Export,
                        column,
                    });
                }
                self.column_array(column).cloned()
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let indices = columns.iter().map(|c| c.index()).collect::<Vec<_>>();
        let schema = Arc::new(self.filtered.dataset.schema().project(&indices)?);
        Ok(ExportData {
            schema,
            columns: arrays,
            rows: ExportRows::new(self.rows.clone(), ranges.iter().cloned()),
        })
    }
}
