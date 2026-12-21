//! Linear bins of one width. A bin that covers more possible values than its
//! neighbors counts more rows even when the rows are spread evenly, so a width
//! is a whole number of the column's own steps and the requested bin count is
//! only an upper limit.

use arrow::datatypes::{DataType, TimeUnit, i256};

/// `count` bins of `step` native values each, starting at `start`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::stats) struct EqualBins {
    start: i256,
    step: i256,
    count: usize,
}

impl EqualBins {
    /// Cover `min..=max` with at most `limit` bins. The last bin can extend past
    /// `max`. With `closed`, it can instead end at `max` and include it, which
    /// suits continuous values: an axis from 0 to 10 then divides into 10 bins.
    ///
    /// `None` when the domain leaves no room in the coefficient type, which
    /// takes a malformed Decimal256 array.
    pub(in crate::stats) fn new(
        min: i256,
        max: i256,
        limit: usize,
        units: &[i256],
        closed: bool,
    ) -> Option<Self> {
        let span = max.checked_sub(min)?.checked_add(i256::ONE)?;
        let divided = if closed && min < max {
            span - i256::ONE
        } else {
            span
        };
        let nominal = div_ceil(divided, i256::from_i128(limit as i128))?;
        let unit = units
            .iter()
            .copied()
            .take_while(|unit| *unit <= nominal)
            .last()
            .unwrap_or(i256::ONE);
        let step = div_ceil(nominal, unit)?.checked_mul(unit)?;
        let count = div_ceil(span, step)?
            .to_i128()
            .map_or(limit, |count| limit.min(count as usize));
        step.checked_mul(i256::from_i128(count as i128))?
            .checked_add(min)?;
        Some(Self {
            start: min,
            step,
            count,
        })
    }

    pub(in crate::stats) fn count(&self) -> usize {
        self.count
    }

    /// Where the bin at `index` starts, or the last one ends.
    pub(in crate::stats) fn edge(&self, index: usize) -> i256 {
        self.start + self.step * i256::from_i128(index as i128)
    }

    /// The edges between bins.
    pub(super) fn cuts(&self) -> impl Iterator<Item = i256> + '_ {
        (1..self.count).map(|index| self.edge(index))
    }
}

fn div_ceil(value: i256, divisor: i256) -> Option<i256> {
    let (quotient, remainder) = value.checked_div_rem(divisor)?;
    Some(if remainder > i256::ZERO {
        quotient + i256::ONE
    } else {
        quotient
    })
}

/// Widths that values recorded more coarsely than their type allows tend to be
/// whole multiples of, such as dollars stored in cents or dates stored in
/// microseconds. In ascending order, and each divides the next.
pub(in crate::stats) fn round_units(data_type: &DataType) -> Vec<i256> {
    const CLOCK: [i128; 10] = [
        1,
        5,
        15,
        60,
        5 * 60,
        15 * 60,
        3_600,
        6 * 3_600,
        86_400,
        7 * 86_400,
    ];
    let ticks = match data_type {
        DataType::Date32 => return [1, 7].map(i256::from_i128).to_vec(),
        DataType::Date64 => 1_000,
        DataType::Time32(unit)
        | DataType::Time64(unit)
        | DataType::Timestamp(unit, _)
        | DataType::Duration(unit) => match unit {
            TimeUnit::Second => 1,
            TimeUnit::Millisecond => 1_000,
            TimeUnit::Microsecond => 1_000_000,
            TimeUnit::Nanosecond => 1_000_000_000,
        },
        _ => return decimal_units().collect(),
    };
    decimal_units()
        .take_while(|unit| *unit < i256::from_i128(ticks))
        .chain(CLOCK.map(|seconds| i256::from_i128(seconds * ticks)))
        .collect()
}

/// 1, 5, 10, 50, 100 and so on.
fn decimal_units() -> impl Iterator<Item = i256> {
    (0..)
        .map_while(|power| i256::from(10).checked_pow(power))
        .flat_map(|power| [Some(power), power.checked_mul(i256::from(5))])
        .flatten()
}

/// The multiples of a power of ten and the native values nearest to them.
/// Indexes are whole numbers that f64 holds exactly.
pub(super) struct DecimalGrid<F> {
    power: i32,
    factor: f64,
    narrow: F,
}

impl<F: Fn(f64) -> f64> DecimalGrid<F> {
    /// `None` when a multiple up to `magnitude` has no exact index or factor, so
    /// that neighbors could share a value.
    pub(super) fn new(power: i32, magnitude: f64, narrow: F) -> Option<Self> {
        if power.abs() > 22 {
            return None;
        }
        let grid = Self {
            power,
            factor: 10.0_f64.powi(power.abs()),
            narrow,
        };
        (grid.nearest(magnitude) <= (1_u64 << 52) as f64).then_some(grid)
    }

    fn nearest(&self, value: f64) -> f64 {
        if self.power < 0 {
            (value * self.factor).round()
        } else {
            (value / self.factor).round()
        }
    }

    /// The multiple at `index`, before rounding it to the column's type.
    pub(super) fn decimal(&self, index: f64) -> f64 {
        if self.power < 0 {
            index / self.factor
        } else {
            index * self.factor
        }
    }

    pub(super) fn native(&self, index: f64) -> f64 {
        (self.narrow)(self.decimal(index))
    }

    pub(super) fn contains(&self, value: f64) -> bool {
        self.native(self.nearest(value)) == value
    }

    /// The last multiple that is not above `value`.
    pub(super) fn floor(&self, value: f64) -> f64 {
        let nearest = self.nearest(value);
        if self.native(nearest) > value {
            nearest - 1.0
        } else {
            nearest
        }
    }
}
