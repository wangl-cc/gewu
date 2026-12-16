//! Floating search precision and exact equality are separate operations.

use arrow::{
    array::{Array, ArrayRef, AsArray},
    datatypes::{DataType, Float16Type, Float32Type, Float64Type},
};

use crate::{
    column::predicate::Result,
    execution::{
        predicate::{Predicate, collect_bits, with_nulls},
        selection::RowSelection,
    },
};

/// Parse at the column's resolution before widening for comparison. In
/// particular, going through f64 first can double-round a Float32 target.
fn native(data_type: &DataType, text: &str) -> Option<f64> {
    use arrow::compute::kernels::cast_utils::Parser;

    match data_type {
        DataType::Float16 => Float16Type::parse(text).map(f64::from),
        DataType::Float32 => text.parse::<f32>().ok().map(f64::from),
        DataType::Float64 => text.parse().ok(),
        _ => unreachable!("float dispatch"),
    }
}

fn explicit_infinity(text: &str) -> bool {
    let magnitude = text.strip_prefix(['+', '-']).unwrap_or(text);
    magnitude.eq_ignore_ascii_case("inf") || magnitude.eq_ignore_ascii_case("infinity")
}

pub(super) fn search<'a>(array: &'a ArrayRef, text: &str) -> Option<Predicate<'a>> {
    let ty = array.data_type();
    let target = native(ty, text)?;
    if target.is_nan() {
        return Some(nan(array));
    }
    if target.is_infinite() {
        if explicit_infinity(text) {
            return Some(bound_range(array, target, target));
        }
        // An interval centered outside a narrow column can still overlap it.
        if text.parse::<f64>().ok()?.is_infinite() {
            return None;
        }
    }

    // Adjacent queries must round the same decimal edge to the same cut.
    // Convert [lo, hi) to inclusive comparison bounds only after that step.
    let (lo, hi) = crate::scalar::decimal::Literal::parse(text)?.search_interval()?;
    let lo = native(ty, &lo.filter_text())?;
    let hi = native(ty, &hi.filter_text())?;
    // Keep the parsed target when the interval collapses, but never turn
    // numeric overflow into a match for an infinity stored in the column.
    Some(bound_range(
        array,
        lo.min(target).max(f64::MIN),
        hi.next_down().max(target).min(f64::MAX),
    ))
}

pub(in crate::column) fn bound_range(array: &ArrayRef, lo: f64, hi: f64) -> Predicate<'_> {
    macro_rules! native {
        ($ty:ty) => {{
            let array = array.as_primitive::<$ty>();
            let values = array.values();
            let has_nulls = array.null_count() > 0;
            Predicate::new(Box::new(move |rows, output| match rows {
                RowSelection::Range(range) => {
                    let slice = &values[range.clone()];
                    for (i, &v) in slice.iter().enumerate() {
                        let v = f64::from(v);
                        output[i] = v >= lo && v <= hi;
                    }
                    if has_nulls {
                        for (i, row) in range.enumerate() {
                            if array.is_null(row) {
                                output[i] = false;
                            }
                        }
                    }
                }
                RowSelection::Indices(indices) => {
                    for (i, &row) in indices.iter().enumerate() {
                        output[i] = (!has_nulls || array.is_valid(row)) && {
                            let v = f64::from(values[row]);
                            v >= lo && v <= hi
                        };
                    }
                }
            }))
            .with_bitmap(Box::new(move |rows| {
                let bits = collect_bits(rows.clone(), |row| {
                    let v = f64::from(values[row]);
                    v >= lo && v <= hi
                });
                with_nulls(bits, array.nulls(), &rows, false)
            }))
        }};
    }
    match array.data_type() {
        DataType::Float16 => native!(Float16Type),
        DataType::Float32 => native!(Float32Type),
        DataType::Float64 => native!(Float64Type),
        _ => unreachable!("float dispatch"),
    }
}

pub(super) fn nan(array: &ArrayRef) -> Predicate<'_> {
    macro_rules! native {
        ($ty:ty) => {{
            let a = array.as_primitive::<$ty>();
            Predicate::new(Box::new(move |rows, output| {
                for (i, row) in rows.iter().enumerate() {
                    output[i] = a.is_valid(row) && a.value(row).is_nan();
                }
            }))
        }};
    }
    match array.data_type() {
        DataType::Float16 => native!(Float16Type),
        DataType::Float32 => native!(Float32Type),
        DataType::Float64 => native!(Float64Type),
        _ => unreachable!("float dispatch"),
    }
}

pub(super) fn equals<'a>(array: &'a ArrayRef, text: &str) -> Result<Predicate<'a>> {
    let target =
        native(array.data_type(), text).ok_or_else(|| crate::FilterError::InvalidValue {
            value: text.into(),
            expected: array.data_type().clone(),
            reason: crate::ValueParseError::InvalidSyntax,
        })?;
    if target.is_infinite() && !explicit_infinity(text) {
        return Ok(Predicate::empty());
    }
    if target.is_nan() {
        return Ok(nan(array));
    }
    Ok(bound_range(array, target, target))
}

#[cfg(test)]
#[path = "float_tests.rs"]
mod tests;
