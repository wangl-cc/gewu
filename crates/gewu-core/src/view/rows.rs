use super::OrderedView;
use crate::row_ids::RowIds;

/// A zero-based row in the original dataset, independent of filtering or sorting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SourceRow(pub u64);

/// A zero-based row position in one particular ordered view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ViewRow(pub u64);

impl OrderedView {
    /// Resolve a displayed position back to the original dataset.
    pub fn source_row_at(&self, row: ViewRow) -> Option<SourceRow> {
        self.rows.as_slice().get(row.0).map(|i| SourceRow(i as u64))
    }

    /// Find a zero-based source row in this display order without building a reverse index.
    pub fn display_row_for_source(&self, SourceRow(source_row): SourceRow) -> Option<ViewRow> {
        match &self.rows {
            RowIds::All(count) => (source_row < *count as u64).then_some(ViewRow(source_row)),
            RowIds::Selected(rows) => {
                let source = u32::try_from(source_row).ok()?;
                rows.iter()
                    .position(|&row| row == source)
                    .map(|i| ViewRow(i as u64))
            }
        }
    }

    /// The source rows of display rows `start..start + count` in display
    /// order, clipped to the available rows, without copying the indices.
    pub fn source_rows(
        &self,
        start: ViewRow,
        count: u32,
    ) -> impl ExactSizeIterator<Item = SourceRow> + '_ {
        let rows = self.rows.as_slice();
        let first = start.0.min(self.row_count()) as usize;
        rows.window(first, first.saturating_add(count as usize))
            .iter()
            .map(|row| SourceRow(row as u64))
    }
}
