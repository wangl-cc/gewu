//! Filter conditions as callers submit them. Parsing and physical execution belong to the column.

use std::sync::Arc;

use arrow::datatypes::DataType;

use crate::{ExactValue, scalar::Bound};

/// One inclusive endpoint. Histogram selections carry a validated, typed bound, while
/// manual input is parsed against the destination column during compilation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeInput {
    text: Arc<str>,
    native: Option<Bound>,
}

impl RangeInput {
    /// Lossless text for editing. Editing this side replaces its native bound.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The original histogram edge, if selected without editing.
    pub fn bound(&self) -> Option<&crate::RangeBound> {
        self.native.as_ref()
    }

    pub(crate) fn bind(&self, data_type: &DataType) -> Result<Bound, crate::BoundError> {
        match &self.native {
            Some(bound) => Ok(bound.clone()),
            None => Bound::parse(data_type, &self.text),
        }
    }
}

impl From<&str> for RangeInput {
    fn from(text: &str) -> Self {
        Self {
            text: text.into(),
            native: None,
        }
    }
}

impl From<String> for RangeInput {
    fn from(text: String) -> Self {
        Self {
            text: text.into(),
            native: None,
        }
    }
}

impl From<Bound> for RangeInput {
    fn from(bound: Bound) -> Self {
        Self {
            text: bound.filter_text().into(),
            native: Some(bound),
        }
    }
}

/// Which rows of one column pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    /// Rows whose value is null.
    OnlyNulls,
    /// Rows whose value is not null.
    NotNull,
    /// Rows whose value satisfies `condition`, and null rows when
    /// `include_nulls`. Null handling is independent of value matching and
    /// exclusion.
    Condition {
        condition: FilterCondition,
        include_nulls: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterCondition {
    Range {
        min: Option<RangeInput>,
        max: Option<RangeInput>,
    },
    /// Match text values against `text`. Case-insensitive matching uses Unicode
    /// simple case folding for every mode.
    Text {
        text: String,
        mode: TextMatch,
        case_sensitive: bool,
    },
    Exact {
        values: Vec<ExactValue>,
        exclude: bool,
    },
}

/// How a text filter compares each value with its input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMatch {
    /// The value contains the input as a substring.
    Contains,
    /// The whole value equals the input.
    Equals,
}

impl Filter {
    /// Match selected values in their original logical type. Use [Self::range]
    /// for numeric or temporal text entered by the user.
    pub fn exact(values: Vec<ExactValue>, exclude: bool, include_nulls: bool) -> Self {
        Self::Condition {
            condition: FilterCondition::Exact { values, exclude },
            include_nulls,
        }
    }

    pub fn range(min: Option<RangeInput>, max: Option<RangeInput>, include_nulls: bool) -> Self {
        Self::Condition {
            condition: FilterCondition::Range { min, max },
            include_nulls,
        }
    }

    pub fn text(text: String, mode: TextMatch, case_sensitive: bool, include_nulls: bool) -> Self {
        Self::Condition {
            condition: FilterCondition::Text {
                text,
                mode,
                case_sensitive,
            },
            include_nulls,
        }
    }

    pub fn contains(text: String, case_sensitive: bool, include_nulls: bool) -> Self {
        Self::text(text, TextMatch::Contains, case_sensitive, include_nulls)
    }
}
