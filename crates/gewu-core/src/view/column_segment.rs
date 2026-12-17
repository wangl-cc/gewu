//! Per-column display text and source row indices.

use std::{
    fmt::{self, Write},
    ops::Range,
};

use super::OrderedView;
use crate::{ColumnId, InternalError, Result, format, row_ids::RowIds};

/// Display text for one column packed into one UTF-8 buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormattedColumnSegment {
    text: String,
    /// One offset per row plus the final end offset.
    offsets: Vec<u32>,
    /// One bit per row, starting with the low bit; unset is null.
    validity: Vec<u8>,
    truncated: Vec<bool>,
}

impl FormattedColumnSegment {
    pub fn row_count(&self) -> u32 {
        (self.offsets.len() - 1) as u32
    }

    /// Size of the packed UTF-8 text, excluding offsets and validity bits.
    pub fn text_bytes(&self) -> usize {
        self.text.len()
    }

    /// Whether the byte limit omitted any part of this value. Null and absent rows return false.
    pub fn is_truncated(&self, row: u32) -> bool {
        self.truncated.get(row as usize).copied().unwrap_or(false)
    }

    /// Text of a row relative to the segment start; `None` for null or out of range.
    pub fn cell(&self, row: u32) -> Option<&str> {
        if row >= self.row_count() {
            return None;
        }
        let row = row as usize;
        if self.validity[row / 8] & (1 << (row % 8)) == 0 {
            return None;
        }
        Some(&self.text[self.offsets[row] as usize..self.offsets[row + 1] as usize])
    }
}

// Stop Arrow's formatter on the first write beyond the limit, including inside nested values.
struct Prefix<'a> {
    text: &'a mut String,
    remaining: usize,
    truncated: bool,
}

impl Write for Prefix<'_> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        if value.len() > self.remaining {
            self.text
                .push_str(&value[..value.floor_char_boundary(self.remaining)]);
            self.truncated = true;
            return Err(fmt::Error);
        }
        self.text.push_str(value);
        self.remaining -= value.len();
        Ok(())
    }
}

/// A zero-based row in the original dataset, independent of filtering or sorting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SourceRow(pub u64);

/// A zero-based row position in one particular ordered view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ViewRow(pub u64);

impl OrderedView {
    /// Format one column at display rows `start..start + count`, clipped to
    /// the available rows. Fails for an unknown column, and if the segment's
    /// text exceeds the 4 GiB its 32-bit offsets can address.
    pub fn format_column(
        &self,
        column: ColumnId,
        start: ViewRow,
        count: u32,
    ) -> Result<FormattedColumnSegment> {
        self.preview_column(column, start, count, usize::MAX)
    }

    /// Format at most `max_bytes` per value in display order, stopping at a UTF-8 boundary.
    /// No marker is added. Check [`FormattedColumnSegment::is_truncated`] to distinguish an
    /// exact fit from a prefix. Row bounds and errors follow [`Self::format_column`].
    pub fn preview_column(
        &self,
        column: ColumnId,
        start: ViewRow,
        count: u32,
        max_bytes: usize,
    ) -> Result<FormattedColumnSegment> {
        let array = self.column(column)?.array();
        let formatter = format::formatter(array.as_ref())?;
        let window = self.row_window(displayed(start, count));
        let mut text = String::new();
        let mut offsets = Vec::with_capacity(window.len() + 1);
        let mut validity = vec![0; window.len().div_ceil(8)];
        let mut truncated = vec![false; window.len()];
        offsets.push(0);
        for (index, row) in window.iter().enumerate() {
            if !crate::column::is_null_at(array.as_ref(), row) {
                // Keep the same display formatting, including inline Arrow errors.
                let mut prefix = Prefix {
                    text: &mut text,
                    remaining: max_bytes,
                    truncated: false,
                };
                if write!(prefix, "{}", formatter.value(row)).is_err() && !prefix.truncated {
                    return Err(InternalError::Invariant(
                        "failed to format a display value".into(),
                    )
                    .into());
                }
                truncated[index] = prefix.truncated;
                validity[index / 8] |= 1 << (index % 8);
            }
            let end = u32::try_from(text.len()).map_err(|_| {
                InternalError::Invariant("formatted column text exceeds 4 GiB".into())
            })?;
            offsets.push(end);
        }
        Ok(FormattedColumnSegment {
            text,
            offsets,
            validity,
            truncated,
        })
    }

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
        self.row_window(displayed(start, count))
            .iter()
            .map(|row| SourceRow(row as u64))
    }

    /// The rows at display positions `displayed`, clipped to the available rows.
    pub(super) fn row_window(&self, displayed: Range<u64>) -> crate::row_ids::RowSlice<'_> {
        self.rows.as_slice().window(
            usize::try_from(displayed.start).unwrap_or(usize::MAX),
            usize::try_from(displayed.end).unwrap_or(usize::MAX),
        )
    }
}

fn displayed(ViewRow(start): ViewRow, count: u32) -> Range<u64> {
    start..start.saturating_add(u64::from(count))
}

#[cfg(test)]
#[path = "column_segment_tests.rs"]
mod tests;
