//! Native extrema and moments, with scalar conversion for mean and variance.

use arrow::{
    array::PrimitiveArray,
    datatypes::{ArrowPrimitiveType, DecimalType, i256},
};
use num_traits::ToPrimitive;

use super::{DecimalColumn, FloatColumn, IntegerColumn};
use crate::col_view::Selection;

impl<'a, T: ArrowPrimitiveType> IntegerColumn<'a, T>
where
    T::Native: Into<i128>,
{
    pub(super) fn summarize(self, selection: &Selection<'_>) -> NumericSummary {
        // Variance is translation invariant. Subtract before converting a
        // cluster of large integers to preserve small differences. Accumulate
        // the original values in i128 for the mean to avoid cancellation.
        let mut origin = None;
        let mut sum = 0_i128;
        let mut summary = summarize(self.0, selection, |v| {
            let value = v.into();
            sum += value;
            (value - *origin.get_or_insert(value)) as f64
        });
        summary.mean = origin.map(|_| sum as f64 / summary.count as f64);
        summary
    }
}

impl<T: ArrowPrimitiveType> FloatColumn<'_, T>
where
    T::Native: Into<f64>,
{
    pub(super) fn summarize(self, selection: &Selection<'_>) -> NumericSummary {
        summarize(self.0, selection, Into::into)
    }
}

impl<T: DecimalType> DecimalColumn<'_, T>
where
    T::Native: Into<i256>,
{
    pub(super) fn summarize(self, selection: &Selection<'_>) -> NumericSummary {
        let mut origin = None;
        let mut sum = DecimalSum::default();
        let mut summary = summarize(self.array, selection, |v| {
            let coefficient = v.into();
            sum.add(coefficient);
            // Even opposite 76-digit coefficients have a difference that fits
            // in i256. Only out-of-precision data can exceed that span, and
            // then the signs differ so floating subtraction cannot cancel.
            let first = *origin.get_or_insert(coefficient);
            match coefficient.checked_sub(first) {
                Some(delta) => as_float(delta),
                None => as_float(coefficient) - as_float(first),
            }
        });
        let divisor = 10_f64.powi(i32::from(self.scale));
        summary.mean = origin.map(|_| sum.value() / summary.count as f64 / divisor);
        summary.std_dev = summary.std_dev.map(|deviation| deviation / divisor);
        summary
    }
}

fn as_float(value: i256) -> f64 {
    value
        .to_f64()
        .expect("decimal coefficients fit in f64's exponent range")
}

/// Exact sum of at most usize::MAX coefficients. The signed low part plus
/// `carry * 2^256` preserves cancellation even after a subtotal exceeds i256.
#[derive(Default)]
struct DecimalSum {
    low: i256,
    carry: i64,
}

impl DecimalSum {
    fn add(&mut self, value: i256) {
        let (low, overflow) = self.low.overflowing_add(value);
        self.low = low;
        if overflow {
            self.carry += if value < i256::ZERO { -1 } else { 1 };
        }
    }

    fn value(&self) -> f64 {
        self.carry as f64 * 2_f64.powi(256) + as_float(self.low)
    }
}

/// Numeric results before formatting extrema and applying display
/// policies.
#[derive(Default)]
pub(super) struct NumericSummary {
    count: u64,
    pub mean: Option<f64>,
    pub std_dev: Option<f64>,
    pub nan_count: u64,
    pub min_row: Option<usize>,
    pub max_row: Option<usize>,
    pub infinite_count: u64,
}

fn summarize<T, F>(
    array: &PrimitiveArray<T>,
    selection: &Selection<'_>,
    mut as_float: F,
) -> NumericSummary
where
    T: ArrowPrimitiveType,
    F: FnMut(T::Native) -> f64,
{
    let mut summary = NumericSummary::default();
    let mut infinite_count = 0;
    let (mut mean, mut residual, mut m2) = (0.0, 0.0, 0.0);
    let mut scale = f64::MIN_POSITIVE;
    // (value, row) of the smallest and largest so far.
    let mut min: Option<(T::Native, usize)> = None;
    let mut max: Option<(T::Native, usize)> = None;
    crate::stats::scan::for_each_valid(array, selection, |row, native| {
        let value = as_float(native);
        if value.is_nan() {
            summary.nan_count += 1;
            return;
        }
        infinite_count += u64::from(value.is_infinite());
        // Keep differences and squares bounded in power-of-two units.
        // Use the smallest normal scale for subnormals.
        if value.is_finite() {
            let next_scale = f64::from_bits(value.to_bits() & 0x7ff0_0000_0000_0000);
            if next_scale > scale {
                let ratio = scale / next_scale;
                mean *= ratio;
                residual *= ratio;
                m2 = (m2 * ratio) * ratio;
                scale = next_scale;
            }
        }
        let value = value / scale;
        summary.count += 1;
        // Welford needs both distances to the running mean, which can lie
        // between adjacent floats. Carry the part of each update lost to
        // rounding and include it in both distances.
        let delta = (value - mean) - residual;
        let step = delta / summary.count as f64 + residual;
        let next = mean + step;
        residual = step - (next - mean);
        mean = next;
        m2 += delta * ((value - mean) - residual);
        if min.is_none_or(|(min, _)| native < min) {
            min = Some((native, row));
        }
        if max.is_none_or(|(max, _)| native > max) {
            max = Some((native, row));
        }
    });
    let n = summary.count;
    if n > 0 {
        summary.mean = Some(mean * scale);
        summary.std_dev = Some(if n > 1 {
            // Restore units after the square root: variance itself may overflow
            // even when the standard deviation is representable.
            (m2 / (n - 1) as f64).sqrt() * scale
        } else {
            0.0
        });
    }
    NumericSummary {
        min_row: min.map(|(_, r)| r),
        max_row: max.map(|(_, r)| r),
        infinite_count,
        ..summary
    }
}

#[cfg(test)]
#[path = "summary_tests.rs"]
mod tests;
