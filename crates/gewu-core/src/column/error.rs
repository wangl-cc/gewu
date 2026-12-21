//! Errors of column selection and filtering.
use arrow::datatypes::DataType;
use thiserror::Error;

use crate::ColumnId;

#[derive(Debug, Error)]
pub enum ColumnError {
    #[error("display row {row:?} is outside a view with {row_count} rows")]
    RowOutOfBounds { row: crate::ViewRow, row_count: u64 },
    #[error("column {column} does not exist in a dataset with {column_count} columns")]
    NotFound { column: ColumnId, column_count: u32 },
    #[error("duplicate column {column} in {operation:?}")]
    Duplicate {
        operation: ColumnOperation,
        column: ColumnId,
    },
    #[error("{operation:?} requires at least one selected column")]
    EmptySelection { operation: ColumnOperation },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnOperation {
    Filter,
    Sort,
    Find,
    Export,
}

#[derive(Debug, Error)]
pub enum FilterError {
    #[error("minimum {min:?} must not exceed maximum {max:?}")]
    ReversedRange { min: String, max: String },
    #[error("cannot compile text filter: {source}")]
    PatternCompilationFailed {
        #[source]
        source: regex::Error,
    },
    #[error("{condition:?} filter does not support {data_type}")]
    UnsupportedType {
        condition: FilterKind,
        data_type: DataType,
    },
    #[error("filter value of type {actual} cannot filter {expected}")]
    ValueTypeMismatch {
        expected: DataType,
        actual: DataType,
    },
    #[error(transparent)]
    Bound(#[from] crate::BoundError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueParseError {
    InvalidSyntax,
    OutOfRange,
    NaNNotAllowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    Exact,
    Range,
    Text,
}

impl From<&crate::FilterCondition> for FilterKind {
    fn from(condition: &crate::FilterCondition) -> Self {
        match condition {
            crate::FilterCondition::Exact { .. } => Self::Exact,
            crate::FilterCondition::Range { .. } => Self::Range,
            crate::FilterCondition::Text { .. } => Self::Text,
        }
    }
}
