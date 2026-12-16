//! Temporal text parsing into physical Arrow values.

use std::sync::Arc;

use arrow::{
    array::{Array, ArrayRef, PrimitiveArray, StringArray, downcast_temporal_array},
    compute::cast,
    datatypes::*,
};

use super::bound::Result;

/// Cast only the input scalar. Column data always stays in its native array.
pub(crate) fn parse_value(data_type: &DataType, text: &str) -> Result<i64> {
    let invalid = || crate::BoundError::InvalidValue {
        value: text.into(),
        expected: data_type.clone(),
        reason: crate::ValueParseError::InvalidSyntax,
    };
    let input: ArrayRef = Arc::new(StringArray::from(vec![text]));
    let typed = cast(&input, data_type).map_err(|_| invalid())?;
    let typed = typed.as_ref();
    downcast_temporal_array!(typed => physical_scalar(typed),
        _ => unreachable!("temporal scalar dispatch"))
    .ok_or_else(invalid)
}

fn physical_scalar<T: ArrowPrimitiveType>(array: &PrimitiveArray<T>) -> Option<i64>
where
    T::Native: Into<i64>,
{
    array.is_valid(0).then(|| array.value(0).into())
}
