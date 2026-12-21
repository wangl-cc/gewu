//! Column identity within a [`crate::Dataset`] schema.

use std::fmt;

/// Stable identity within one [`crate::Dataset`], independent of display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColumnId(u32);

impl ColumnId {
    pub(crate) const fn new(index: u32) -> Self {
        Self(index)
    }

    /// Zero-based position in the originating dataset's source schema.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    pub const fn into_raw(self) -> u32 {
        self.0
    }

    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }
}

impl fmt::Display for ColumnId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
