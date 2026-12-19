//! Numeric plotting domains; transformations never change source data.

use arrow::datatypes::DataType;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum AxisScale {
    #[default]
    Linear,
    /// Base-10 logarithmic coordinates over finite, strictly positive values.
    Log10,
}

/// The native unit of a temporal coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    Day,
    Second,
    Millisecond,
    Microsecond,
    Nanosecond,
}

impl From<arrow::datatypes::TimeUnit> for TimeUnit {
    fn from(unit: arrow::datatypes::TimeUnit) -> Self {
        match unit {
            arrow::datatypes::TimeUnit::Second => Self::Second,
            arrow::datatypes::TimeUnit::Millisecond => Self::Millisecond,
            arrow::datatypes::TimeUnit::Microsecond => Self::Microsecond,
            arrow::datatypes::TimeUnit::Nanosecond => Self::Nanosecond,
        }
    }
}

/// Meaning and storage unit of a numeric coordinate. Native values and exact
/// labels stay in the column's original representation throughout analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericDomain {
    Number,
    Date { unit: TimeUnit },
    DateTime { unit: TimeUnit },
    Clock { unit: TimeUnit },
    Duration { unit: TimeUnit },
}

impl NumericDomain {
    pub(crate) fn from_arrow(data_type: &DataType) -> Option<Self> {
        Some(match data_type {
            DataType::Date32 => Self::Date {
                unit: TimeUnit::Day,
            },
            DataType::Date64 => Self::Date {
                unit: TimeUnit::Millisecond,
            },
            DataType::Timestamp(unit, _) => Self::DateTime {
                unit: (*unit).into(),
            },
            DataType::Time32(unit) | DataType::Time64(unit) => Self::Clock {
                unit: (*unit).into(),
            },
            DataType::Duration(unit) => Self::Duration {
                unit: (*unit).into(),
            },
            ty if ty.is_numeric() => Self::Number,
            _ => return None,
        })
    }

    /// Convert native scatter coordinates to plotting units. Dates and timestamps
    /// use Unix seconds, clocks use seconds since midnight and durations use seconds.
    pub fn plot_value(self, value: f64) -> f64 {
        let unit = match self {
            Self::Number => return value,
            Self::Date { unit }
            | Self::DateTime { unit }
            | Self::Clock { unit }
            | Self::Duration { unit } => unit,
        };
        // Divide by an integer to avoid rounding the conversion factor.
        match unit {
            TimeUnit::Day => value * 86400.,
            TimeUnit::Second => value,
            TimeUnit::Millisecond => value / 1000.,
            TimeUnit::Microsecond => value / 1_000_000.,
            TimeUnit::Nanosecond => value / 1_000_000_000.,
        }
    }
}

pub(crate) fn supports_logarithmic(data_type: &DataType) -> bool {
    NumericDomain::from_arrow(data_type) == Some(NumericDomain::Number)
}
