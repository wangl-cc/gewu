//! An exact selection keeps the logical type and the native value. Text submitted by a
//! caller stays text until it is bound to a column. No row or dataset is retained.
use std::{borrow::Cow, sync::Arc};

use arrow::{
    array::{ArrayRef, AsArray, downcast_integer_array, downcast_temporal_array},
    datatypes::*,
};

use crate::{FilterError, InternalError};

/// An exact filter value, obtained from a cell or a filter choice, or supplied as text.
/// Native scalar values can only be applied to the same logical type, including time zone
/// and decimal scale. Set ordering is for stable membership, not column sorting.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExactValue(pub(crate) Value);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Value {
    Text(Arc<str>),
    Boolean(bool),
    Coefficient(DataType, i256),
    // Every finite Float16/32 value widens exactly. Canonical bits give reflexive
    // equality for NaNs and one checklist entry for the two signs of zero.
    Float(DataType, u64),
}

impl From<&str> for ExactValue {
    fn from(text: &str) -> Self {
        Self(Value::Text(text.into()))
    }
}

impl From<String> for ExactValue {
    fn from(text: String) -> Self {
        Self(Value::Text(text.into()))
    }
}

impl ExactValue {
    pub(crate) fn at(array: &ArrayRef, row: usize) -> Result<Self, InternalError> {
        use DataType::*;
        let (array, row) = super::logical_value_at(array.as_ref(), row)
            .ok_or_else(|| InternalError::Invariant("null has no exact filter value".into()))?;
        let ty = array.data_type();
        let coefficient = |value: i128| Value::Coefficient(ty.clone(), i256::from_i128(value));
        let float = |value: f64| {
            let bits = if value == 0. {
                0
            } else if value.is_nan() {
                f64::NAN.to_bits()
            } else {
                value.to_bits()
            };
            Value::Float(ty.clone(), bits)
        };
        let unsupported = || InternalError::Invariant(format!("{ty} has no exact filter value"));
        Ok(Self(match ty {
            Int8 | Int16 | Int32 | Int64 | UInt8 | UInt16 | UInt32 | UInt64 => {
                downcast_integer_array!(array => coefficient(i128::from(array.value(row))), _ => return Err(unsupported()))
            }
            Float16 => float(f64::from(array.as_primitive::<Float16Type>().value(row))),
            Float32 => float(f64::from(array.as_primitive::<Float32Type>().value(row))),
            Float64 => float(array.as_primitive::<Float64Type>().value(row)),
            Decimal32(..) => coefficient(array.as_primitive::<Decimal32Type>().value(row).into()),
            Decimal64(..) => coefficient(array.as_primitive::<Decimal64Type>().value(row).into()),
            Decimal128(..) => coefficient(array.as_primitive::<Decimal128Type>().value(row)),
            Decimal256(..) => Value::Coefficient(
                ty.clone(),
                array.as_primitive::<Decimal256Type>().value(row),
            ),
            Duration(TimeUnit::Second) => {
                coefficient(array.as_primitive::<DurationSecondType>().value(row).into())
            }
            Duration(TimeUnit::Millisecond) => coefficient(
                array
                    .as_primitive::<DurationMillisecondType>()
                    .value(row)
                    .into(),
            ),
            Duration(TimeUnit::Microsecond) => coefficient(
                array
                    .as_primitive::<DurationMicrosecondType>()
                    .value(row)
                    .into(),
            ),
            Duration(TimeUnit::Nanosecond) => coefficient(
                array
                    .as_primitive::<DurationNanosecondType>()
                    .value(row)
                    .into(),
            ),
            Date32 | Date64 | Time32(_) | Time64(_) | Timestamp(..) => {
                downcast_temporal_array!(array => coefficient(i128::from(array.value(row))), _ => return Err(unsupported()))
            }
            Boolean => Value::Boolean(array.as_boolean().value(row)),
            Utf8 => Value::Text(array.as_string::<i32>().value(row).into()),
            LargeUtf8 => Value::Text(array.as_string::<i64>().value(row).into()),
            Utf8View => Value::Text(array.as_string_view().value(row).into()),
            _ => return Err(unsupported()),
        }))
    }

    /// The literal used by text editors and summaries. Native predicates never parse it.
    pub fn literal(&self) -> Cow<'_, str> {
        use DataType::*;
        match &self.0 {
            Value::Text(text) => Cow::Borrowed(text),
            Value::Boolean(value) => value.to_string().into(),
            Value::Float(ty, bits) => {
                let value = f64::from_bits(*bits);
                match ty {
                    Float16 => half::f16::from_f64(value).to_string(),
                    Float32 => (value as f32).to_string(),
                    _ => value.to_string(),
                }
                .into()
            }
            Value::Coefficient(ty, value) => match ty {
                Decimal32(_, scale)
                | Decimal64(_, scale)
                | Decimal128(_, scale)
                | Decimal256(_, scale) => format!("{value}e{}", -i16::from(*scale)),
                Date32 | Date64 | Time32(_) | Time64(_) | Timestamp(..) => format!("@{value}"),
                _ => value.to_string(),
            }
            .into(),
        }
    }

    pub(crate) fn check_type(&self, expected: &DataType) -> Result<(), FilterError> {
        let actual = match &self.0 {
            Value::Text(_) => return Ok(()),
            Value::Boolean(_) => &DataType::Boolean,
            Value::Coefficient(ty, _) | Value::Float(ty, _) => ty,
        };
        if actual != expected {
            return Err(FilterError::ValueTypeMismatch {
                expected: expected.clone(),
                actual: actual.clone(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "exact_tests.rs"]
mod tests;
