//! First-class persistent Column model and column-level operations.
//!
//! Type semantics live in [`crate::types`]; this module owns the column's data,
//! its lazy distinct-value dictionary, and the per-column kernels:
//! - [`dictionary`]: compact distinct-value dictionary encoding
//! - [`predicate`]: Single-column filter and Find predicate compilation

pub(crate) mod dictionary;
mod error;
pub(crate) mod exact;
mod id;
mod metadata;
pub(crate) mod predicate;
use std::sync::{Arc, Mutex, OnceLock};

use arrow::{
    array::{Array, ArrayRef, downcast_dictionary_array},
    datatypes::DataType,
};
pub(crate) use dictionary::Dictionary;
pub use error::{ColumnError, ColumnOperation, FilterError, FilterKind, ValueParseError};
pub use exact::ExactValue;
pub use id::ColumnId;
pub use metadata::{ColumnInfo, ValueCategory};

use crate::{FileError, Filter, execution::predicate::Selector, types};

pub(crate) type Result<T> = std::result::Result<T, ColumnError>;

/// Operations supported by a column's type. Value-list availability
/// additionally depends on cardinality and is reported by `crate::FilterChoices`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnCapabilities {
    /// Text filters: contains and whole-value equality.
    pub text_match: bool,
    pub range: bool,
    pub exact: bool,
    /// Direct numeric and temporal arrays support approximate plot coordinates.
    pub scatter: bool,
    /// Direct numeric values support positive-only logarithmic charts.
    pub logarithmic: bool,
}

/// Complete bounded non-null candidates, or None when no bounded dictionary is available.
#[derive(Debug, Clone, PartialEq)]
pub struct FilterChoices {
    pub values: Option<Vec<ValueChoice>>,
    pub null_count: u64,
}

/// A filter candidate with a display label and an exact selection key.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueChoice {
    pub label: Arc<str>,
    pub value: ExactValue,
    pub count: u64,
}

/// Resolve a source cell to its underlying value and index, without expanding a dictionary.
/// A missing key and a key pointing to a missing value are both logical nulls.
pub(crate) fn logical_value_at(array: &dyn Array, row: usize) -> Option<(&dyn Array, usize)> {
    downcast_dictionary_array!(array =>
        logical_value_at(array.values().as_ref(), array.key(row)?),
        DataType::Null => None,
        _ => (!array.is_null(row)).then_some((array,row))
    )
}

pub(crate) fn is_null_at(array: &dyn Array, row: usize) -> bool {
    logical_value_at(array, row).is_none()
}

/// An immutable, first-class column owned by a [`crate::Dataset`].
pub(crate) struct Column {
    array: ArrayRef,
    /// Lazy compact encoding of the column's distinct values. `None` is
    /// cached when the type cannot be encoded or has too many values.
    dictionary: OnceLock<Option<Arc<Dictionary>>>,
    dictionary_lock: Mutex<()>,
}

impl Column {
    /// Build a column. Fails for Arrow types without Gewu semantics rather
    /// than exposing a column no operation can describe.
    pub(crate) fn new(name: &str, array: ArrayRef) -> std::result::Result<Self, FileError> {
        if !types::is_describable(array.data_type()) {
            return Err(crate::FileError::UnsupportedColumnType {
                column: name.to_owned(),
                data_type: array.data_type().clone(),
            });
        }
        Ok(Self {
            array,
            dictionary: OnceLock::new(),
            dictionary_lock: Mutex::new(()),
        })
    }

    pub(crate) fn dictionary(&self) -> Result<Option<&Arc<Dictionary>>> {
        if let Some(value) = self.dictionary.get() {
            return Ok(value.as_ref());
        }
        let _guard = self
            .dictionary_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(value) = self.dictionary.get() {
            return Ok(value.as_ref());
        }
        let value = Dictionary::build(&self.array)?.map(Arc::new);
        Ok(self.dictionary.get_or_init(|| value).as_ref())
    }

    pub(crate) fn array(&self) -> &ArrayRef {
        &self.array
    }

    pub(crate) fn compile_filter<'a>(&'a self, filter: &Filter) -> predicate::Result<Selector<'a>> {
        predicate::compile_filter(self, filter)
    }
}

#[cfg(test)]
mod tests;
