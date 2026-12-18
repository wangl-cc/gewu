//! Borrow a column in display order. Only formatted values need scratch space.
use std::fmt::{self, Write};

use arrow::{
    array::{Array, AsArray},
    datatypes::DataType,
    util::display::ArrayFormatter,
};

use super::{OrderedView, ViewRow};
use crate::{
    ColumnError, ColumnId, InternalError, Result, column::logical_value_at, format,
    row_ids::RowSlice,
};

/// A reusable formatter over one immutable display order. Text is valid until
/// the next read. String columns borrow their original bytes, including through
/// dictionaries. Other values share one scratch buffer per reader.
pub struct ColumnReader<'a> {
    array: &'a dyn Array,
    rows: RowSlice<'a>,
    formatter: ArrayFormatter<'a>,
    scratch: String,
}

/// A UTF-8 prefix without an ellipsis. Only null values have no text.
#[derive(Debug, PartialEq, Eq)]
pub struct Preview<'a> {
    pub text: Option<&'a str>,
    pub truncated: bool,
}

impl OrderedView {
    /// Prepare one column for repeated random or sequential access. Rejects
    /// unknown columns and invalid formatting metadata.
    pub fn reader(&self, column: ColumnId) -> Result<ColumnReader<'_>> {
        let array = self.column_array(column)?.as_ref();
        Ok(ColumnReader {
            array,
            rows: self.rows.as_slice(),
            formatter: format::formatter(array)?,
            scratch: String::new(),
        })
    }
}

impl ColumnReader<'_> {
    /// Complete display text, or `None` for null. A row outside this order is an error.
    pub fn text(&mut self, row: ViewRow) -> Result<Option<&str>> {
        Ok(self.preview(row, usize::MAX)?.text)
    }

    /// Stop formatting at the byte limit, including inside nested values.
    /// Returns an error if the row is outside this order or formatting fails.
    pub fn preview(&mut self, row: ViewRow, max_bytes: usize) -> Result<Preview<'_>> {
        let index = self.rows.get(row.0).ok_or(ColumnError::RowOutOfBounds {
            row,
            row_count: self.rows.len() as u64,
        })?;
        let Some((value, offset)) = logical_value_at(self.array, index) else {
            return Ok(Preview {
                text: None,
                truncated: false,
            });
        };
        let string = match value.data_type() {
            DataType::Utf8 => Some(value.as_string::<i32>().value(offset)),
            DataType::LargeUtf8 => Some(value.as_string::<i64>().value(offset)),
            DataType::Utf8View => Some(value.as_string_view().value(offset)),
            _ => None,
        };
        if let Some(text) = string {
            let end = text.floor_char_boundary(max_bytes.min(text.len()));
            return Ok(Preview {
                text: Some(&text[..end]),
                truncated: end < text.len(),
            });
        }
        self.scratch.clear();
        let mut prefix = Prefix {
            text: &mut self.scratch,
            remaining: max_bytes,
            truncated: false,
        };
        if write!(prefix, "{}", self.formatter.value(index)).is_err() && !prefix.truncated {
            return Err(InternalError::Invariant("failed to format a display value".into()).into());
        }
        Ok(Preview {
            text: Some(prefix.text),
            truncated: prefix.truncated,
        })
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

#[cfg(test)]
#[path = "reader_tests.rs"]
mod tests;
