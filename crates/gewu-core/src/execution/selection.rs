//! A predicate can read borrowed source IDs or address nested Arrow children.
//! Child offsets may exceed the dataset's u32 row limit.
use std::ops::Range;

use crate::row_ids::RowSlice;

/// Borrowed, zero-allocation row selection abstraction representing either a contiguous range
/// or a sequence of discrete row indices.
#[derive(Clone)]
pub(crate) enum RowSelection<'a> {
    Range(Range<usize>),
    Rows(&'a [u32]),
    Indices(&'a [usize]),
}

impl<'a> RowSelection<'a> {
    /// Number of rows in this selection.
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Range(rows) => rows.len(),
            Self::Rows(rows) => rows.len(),
            Self::Indices(rows) => rows.len(),
        }
    }

    /// Iterate over row indices in this selection.
    pub(crate) fn iter(&self) -> RowSelectionIter<'_> {
        match self {
            Self::Range(rows) => RowSelectionIter::Range(rows.clone()),
            Self::Rows(rows) => RowSelectionIter::Rows(rows.iter()),
            Self::Indices(rows) => RowSelectionIter::Indices(rows.iter()),
        }
    }

    /// Slice a sub-chunk of this row selection by offset and length.
    pub(crate) fn chunk(&self, offset: usize, len: usize) -> Self {
        match self {
            Self::Range(rows) => Self::Range(rows.start + offset..rows.start + offset + len),
            Self::Rows(rows) => Self::Rows(&rows[offset..offset + len]),
            Self::Indices(rows) => Self::Indices(&rows[offset..offset + len]),
        }
    }
}

impl<'a> From<RowSlice<'a>> for RowSelection<'a> {
    fn from(slice: RowSlice<'a>) -> Self {
        match slice {
            RowSlice::Range { start, end } => Self::Range(start..end),
            RowSlice::Selected(rows) => Self::Rows(rows),
        }
    }
}

impl<'a> From<Range<usize>> for RowSelection<'a> {
    fn from(range: Range<usize>) -> Self {
        Self::Range(range)
    }
}

impl<'a> From<&'a [usize]> for RowSelection<'a> {
    fn from(indices: &'a [usize]) -> Self {
        Self::Indices(indices)
    }
}

impl<'a> From<&'a Vec<usize>> for RowSelection<'a> {
    fn from(indices: &'a Vec<usize>) -> Self {
        Self::Indices(indices.as_slice())
    }
}

/// Iterator over row indices in a `RowSelection`.
pub(crate) enum RowSelectionIter<'a> {
    Range(Range<usize>),
    Rows(std::slice::Iter<'a, u32>),
    Indices(std::slice::Iter<'a, usize>),
}

impl Iterator for RowSelectionIter<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Range(rows) => rows.next(),
            Self::Rows(rows) => rows.next().map(|&r| r as usize),
            Self::Indices(rows) => rows.next().copied(),
        }
    }
}
