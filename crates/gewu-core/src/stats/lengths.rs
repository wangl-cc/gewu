//! Length statistics measure each selected value once, then bin the lengths.

use std::num::NonZeroU32;

use arrow::{
    array::{Array, AsArray},
    datatypes::{DataType, i256},
};

use super::histogram::{EqualBins, round_units};
use crate::{
    AnalysisError, Histogram,
    col_view::{ColView, Selection},
    stats::scan::for_each_valid_index,
};

#[derive(Debug, Clone, PartialEq)]
pub struct LengthSummary {
    pub unit: LengthUnit,
    pub empty_count: u64,
    pub min: Option<u64>,
    pub max: Option<u64>,
    pub mean: Option<f64>,
    pub histogram: Histogram,
    bins: Option<EqualBins>,
}

impl LengthSummary {
    /// Inclusive native lengths assigned to a bar in this summary's histogram,
    /// ending at the longest one.
    pub fn bin_range(&self, index: usize) -> Option<std::ops::RangeInclusive<u64>> {
        let bins = self.bins.filter(|bins| index < bins.count())?;
        let edge = |index| bins.edge(index).as_i128();
        Some(edge(index) as u64..=(edge(index + 1) - 1).min(self.max?.into()) as u64)
    }
}

/// What a length measurement counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthUnit {
    Characters,
    Bytes,
    Elements,
}

pub(super) fn unit(data_type: &DataType) -> Option<LengthUnit> {
    use DataType::*;
    match data_type {
        Utf8 | LargeUtf8 | Utf8View => Some(LengthUnit::Characters),
        Binary | LargeBinary | BinaryView | FixedSizeBinary(_) => Some(LengthUnit::Bytes),
        List(_) | LargeList(_) | ListView(_) | LargeListView(_) | FixedSizeList(..) | Map(..) => {
            Some(LengthUnit::Elements)
        }
        _ => None,
    }
}

pub(crate) fn analyze(view: ColView<'_>, bins: NonZeroU32) -> Result<LengthSummary, AnalysisError> {
    let unit = unit(view.data_type()).ok_or_else(|| AnalysisError::UnsupportedType {
        operation: crate::AnalysisOperation::Lengths,
        data_type: view.data_type().clone(),
    })?;
    let array = view.array();
    let selection = view.selection();
    // Dispatch once per column. The closures borrow native storage, including
    // sliced offsets, and never construct child arrays or formatted strings.
    macro_rules! scan {
        ($native:expr, | $column:ident, $row:ident | $length:expr) => {{
            let $column = $native;
            Ok(summarize(array.as_ref(), selection, unit, bins, |$row| {
                $length as u64
            }))
        }};
    }
    match array.data_type() {
        DataType::Utf8 => scan!(array.as_string::<i32>(), |a, row| a
            .value(row)
            .chars()
            .count()),
        DataType::LargeUtf8 => scan!(array.as_string::<i64>(), |a, row| a
            .value(row)
            .chars()
            .count()),
        DataType::Utf8View => scan!(array.as_string_view(), |a, row| a
            .value(row)
            .chars()
            .count()),
        DataType::Binary => scan!(array.as_binary::<i32>(), |a, row| a.value(row).len()),
        DataType::LargeBinary => scan!(array.as_binary::<i64>(), |a, row| a.value(row).len()),
        DataType::BinaryView => scan!(array.as_binary_view(), |a, row| a.value(row).len()),
        DataType::FixedSizeBinary(_) => {
            scan!(array.as_fixed_size_binary(), |a, _row| a.value_length())
        }
        DataType::List(_) => scan!(array.as_list::<i32>(), |a, row| a.value_length(row)),
        DataType::LargeList(_) => scan!(array.as_list::<i64>(), |a, row| a.value_length(row)),
        DataType::ListView(_) => scan!(array.as_list_view::<i32>(), |a, row| a.value_sizes()[row]),
        DataType::LargeListView(_) => {
            scan!(array.as_list_view::<i64>(), |a, row| a.value_sizes()[row])
        }
        DataType::FixedSizeList(..) => {
            scan!(array.as_fixed_size_list(), |a, _row| a.value_length())
        }
        DataType::Map(..) => scan!(array.as_map(), |a, row| a.value_length(row)),
        _ => unreachable!("validated length type"),
    }
}

fn summarize(
    array: &dyn Array,
    selection: &Selection<'_>,
    unit: LengthUnit,
    bins: NonZeroU32,
    length: impl Fn(usize) -> u64,
) -> LengthSummary {
    let mut min = u64::MAX;
    let mut max = 0;
    let mut sum = 0_u128;
    let mut empty_count = 0;
    // Measure each value once; the histogram pass reads these native lengths.
    let mut lengths = Vec::with_capacity(selection.len());
    for_each_valid_index(array, selection, |row| {
        let value = length(row);
        min = min.min(value);
        max = max.max(value);
        sum += u128::from(value);
        empty_count += u64::from(value == 0);
        lengths.push(value);
    });
    let non_null = lengths.len() as u64;
    let mut histogram = Histogram {
        scale: crate::AxisScale::Linear,
        lo: None,
        hi: None,
        extrema: None,
        integer: true,
        counts: Vec::new(),
        bin_edges: Vec::new(),
        non_positive_count: 0,
        infinite_count: 0,
    };
    if non_null == 0 {
        return LengthSummary {
            unit,
            empty_count,
            min: None,
            max: None,
            mean: None,
            histogram,
            bins: None,
        };
    }
    let bins = EqualBins::new(
        i256::from_i128(min.into()),
        i256::from_i128(max.into()),
        bins.get() as usize,
        &round_units(&DataType::UInt64),
        false,
    )
    .expect("64-bit domains fit i256");
    let edge = |index| bins.edge(index).as_i128();
    let (step, end) = (edge(1) - edge(0), edge(bins.count()));
    histogram.counts = vec![0; bins.count()];
    let mut lo = min as f64;
    let mut hi = end as f64;
    if lo as i128 > min.into() {
        lo = lo.next_down();
    }
    if (hi as i128) < end {
        hi = hi.next_up();
    }
    histogram.lo = Some(lo);
    histogram.hi = Some(hi);
    histogram.extrema = Some(crate::HistogramExtrema {
        min: min.to_string(),
        max: max.to_string(),
        domain: crate::NumericDomain::Number,
        coordinates: [min as f64, max as f64],
    });
    for value in lengths {
        histogram.counts[(i128::from(value - min) / step) as usize] += 1;
    }
    LengthSummary {
        unit,
        empty_count,
        min: Some(min),
        max: Some(max),
        mean: Some(sum as f64 / non_null as f64),
        histogram,
        bins: Some(bins),
    }
}

#[cfg(test)]
#[path = "lengths_tests.rs"]
mod tests;
