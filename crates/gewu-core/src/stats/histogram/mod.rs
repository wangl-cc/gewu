//! Shared native binning for statistics and filter charts. Approximate axis
//! values are display-only; counting and selecting a bin use the same cuts.

mod equal;
mod logarithmic;

use std::num::NonZeroU32;

use arrow::{
    array::{
        Array, ArrayRef, AsArray, PrimitiveArray, downcast_integer_array, downcast_temporal_array,
    },
    datatypes::*,
};
use equal::DecimalGrid;
pub(super) use equal::{EqualBins, round_units};

use super::{AxisScale, NumericDomain};
use crate::{
    AnalysisError,
    col_view::{ColView, Selection},
    scalar::Bound,
    stats::scan::for_each_valid,
};

/// Distribution of a numeric or temporal column.
/// Bins exclude nulls and NaNs. Obtain those counts from
/// [`crate::FilteredView::count_nulls`] and [`crate::NumericStatistics::nan_count`].
#[derive(Debug, Clone, PartialEq)]
pub struct Histogram {
    /// Binning coordinate space. Log10 axes contain log10(value); labels and
    /// range bounds always retain the original values.
    pub scale: AxisScale,
    /// Approximate display axis over this View's selected rows. Native values
    /// decide bin membership; use [`RangeHistogram::ranges`] for exact filter bounds.
    /// Linear bins include infinities at the ends. `None` when there is no
    /// eligible finite domain (logarithmic bins require positive values).
    pub lo: Option<f64>,
    pub hi: Option<f64>,
    /// Exact finite selected-value extrema for display, independent of plotting coordinates.
    /// Absent when the selected rows have no finite domain.
    pub extrema: Option<HistogramExtrema>,
    /// Linear integer grid (including dates and times). The axis starts at the
    /// minimum, and small spans have exactly one integer per bin.
    pub integer: bool,
    /// Rows per bin. The requested bin count is an upper limit. Linear bins all
    /// cover the same number of native values, so the last one can extend past
    /// the maximum.
    pub counts: Vec<u64>,
    /// Display edges for logarithmic bins, with `counts.len() + 1` strictly
    /// increasing values. Empty for linear charts, whose bins are evenly spaced,
    /// and without a domain. Native cuts that collapse at f64 log precision are
    /// nudged apart for display only.
    pub bin_edges: Vec<f64>,
    /// Finite non-positive values omitted by logarithmic binning; zero for linear bins.
    pub non_positive_count: u64,
    /// Infinities omitted by logarithmic binning. Linear bins include them at the edges.
    pub infinite_count: u64,
}

/// The selected endpoints before bin alignment or logarithmic transformation.
#[derive(Debug, Clone, PartialEq)]
pub struct HistogramExtrema {
    pub min: String,
    pub max: String,
    pub domain: NumericDomain,
    /// Approximate native coordinates of the original extrema, before bin alignment.
    pub coordinates: [f64; 2],
}

impl HistogramExtrema {
    fn from_bounds(min: &Bound, max: &Bound) -> Self {
        Self {
            min: min.display().to_owned(),
            max: max.display().to_owned(),
            domain: NumericDomain::from_arrow(min.data_type()).expect("validated histogram type"),
            coordinates: [min.axis_value(), max.axis_value()],
        }
    }
}

/// Drawing coordinates and exact filter endpoints for the same bins.
/// Coordinates can be approximate; submit `ranges` to filter by a bin.
#[derive(Debug, Clone, PartialEq)]
pub struct RangeHistogram {
    pub histogram: Histogram,
    pub ranges: Vec<RangeBounds>,
}

pub use crate::scalar::bound::Bound as RangeBound;

/// Inclusive bounds for one bin. A missing endpoint leaves that side unbounded.
#[derive(Debug, Clone, PartialEq)]
pub struct RangeBounds {
    pub min: Option<RangeBound>,
    pub max: Option<RangeBound>,
}

/// A missing finite domain is different from an unsupported physical type.
enum Domain {
    Bins(RangeHistogram),
    Empty,
    InfiniteOnly,
    Unsupported,
}

pub(crate) fn filter_distribution(
    view: ColView<'_>,
    bins: NonZeroU32,
    scale: AxisScale,
) -> Result<Option<RangeHistogram>, AnalysisError> {
    match scale {
        AxisScale::Linear => Ok(match build_bins(view.array(), view.selection(), bins)? {
            Domain::Bins(histogram) => Some(histogram),
            Domain::Empty | Domain::InfiniteOnly | Domain::Unsupported => None,
        }),
        AxisScale::Log10 => logarithmic::build(view, bins).map(Some),
    }
}

pub(crate) fn distribution(
    view: ColView<'_>,
    bins: NonZeroU32,
    scale: AxisScale,
) -> Result<RangeHistogram, AnalysisError> {
    if scale == AxisScale::Log10 {
        return logarithmic::build(view, bins);
    }
    let array = view.array();
    if !super::numeric::supports(array.data_type()) {
        return Err(AnalysisError::UnsupportedType {
            operation: crate::AnalysisOperation::Distribution,
            data_type: array.data_type().clone(),
        });
    }
    match build_bins(array, view.selection(), bins)? {
        Domain::Bins(histogram) => return Ok(histogram),
        Domain::Empty => {}
        Domain::InfiniteOnly => {
            return Err(AnalysisError::NoFiniteValues);
        }
        Domain::Unsupported => {
            return Err(AnalysisError::UnrepresentableDomain {
                data_type: array.data_type().clone(),
            });
        }
    }
    Ok(RangeHistogram {
        histogram: Histogram {
            scale: AxisScale::Linear,
            lo: None,
            hi: None,
            extrema: None,
            integer: array.data_type().is_integer() || array.data_type().is_temporal(),
            counts: Vec::new(),
            bin_edges: Vec::new(),
            non_positive_count: 0,
            infinite_count: 0,
        },
        ranges: Vec::new(),
    })
}

fn build_bins(
    array: &ArrayRef,
    selection: &Selection<'_>,
    bins: NonZeroU32,
) -> Result<Domain, AnalysisError> {
    let bins = bins.get() as usize;
    match array.data_type() {
        data_type if data_type.is_integer() => {
            downcast_integer_array!(array => integer(array, selection, bins), _ => unreachable!("integer dispatch"))
        }
        DataType::Date32
        | DataType::Date64
        | DataType::Time32(_)
        | DataType::Time64(_)
        | DataType::Timestamp(..) => {
            downcast_temporal_array!(array => integer(array, selection, bins), _ => Ok(Domain::Unsupported))
        }
        DataType::Duration(TimeUnit::Second) => {
            integer(array.as_primitive::<DurationSecondType>(), selection, bins)
        }
        DataType::Duration(TimeUnit::Millisecond) => integer(
            array.as_primitive::<DurationMillisecondType>(),
            selection,
            bins,
        ),
        DataType::Duration(TimeUnit::Microsecond) => integer(
            array.as_primitive::<DurationMicrosecondType>(),
            selection,
            bins,
        ),
        DataType::Duration(TimeUnit::Nanosecond) => integer(
            array.as_primitive::<DurationNanosecondType>(),
            selection,
            bins,
        ),
        DataType::Float16 => floating(
            array.as_primitive::<Float16Type>(),
            selection,
            bins,
            |value| half::f16::from_f64(value).into(),
        ),
        DataType::Float32 => floating(
            array.as_primitive::<Float32Type>(),
            selection,
            bins,
            |value| f64::from(value as f32),
        ),
        DataType::Float64 => floating(
            array.as_primitive::<Float64Type>(),
            selection,
            bins,
            |value| value,
        ),
        DataType::Decimal32(_, scale) => decimal(
            array.as_primitive::<Decimal32Type>(),
            selection,
            bins,
            *scale,
            |value| i256::from_i128(i128::from(value)),
            |value| value.to_i128().expect("native coefficient domain") as i32,
        ),
        DataType::Decimal64(_, scale) => decimal(
            array.as_primitive::<Decimal64Type>(),
            selection,
            bins,
            *scale,
            |value| i256::from_i128(i128::from(value)),
            |value| value.to_i128().expect("native coefficient domain") as i64,
        ),
        DataType::Decimal128(_, scale) => decimal(
            array.as_primitive::<Decimal128Type>(),
            selection,
            bins,
            *scale,
            i256::from_i128,
            |value| value.to_i128().expect("native coefficient domain"),
        ),
        DataType::Decimal256(_, scale) => decimal(
            array.as_primitive::<Decimal256Type>(),
            selection,
            bins,
            *scale,
            |value| value,
            |value| value,
        ),
        // Dictionaries still support typed text ranges, but have no chart until
        // their encoded values can be counted without decoding the source column.
        _ => Ok(Domain::Unsupported),
    }
}

fn extrema<T: ArrowPrimitiveType>(
    array: &PrimitiveArray<T>,
    selection: &Selection<'_>,
) -> Option<(T::Native, T::Native)>
where
    T::Native: Ord,
{
    let mut extrema: Option<(T::Native, T::Native)> = None;
    for_each_valid(array, selection, |_, value| {
        extrema = Some(match extrema {
            Some((lo, hi)) => (lo.min(value), hi.max(value)),
            None => (value, value),
        });
    });
    extrema
}

fn integer<T: ArrowPrimitiveType>(
    array: &PrimitiveArray<T>,
    selection: &Selection<'_>,
    bins: usize,
) -> Result<Domain, AnalysisError>
where
    T::Native: Into<i128> + Ord,
{
    let Some((min, max)) = extrema(array, selection) else {
        return Ok(Domain::Empty);
    };
    let (min, max) = (min.into(), max.into());
    // Every supported integer/temporal array fits i64 or u64.
    let bins = EqualBins::new(
        i256::from_i128(min),
        i256::from_i128(max),
        bins,
        &round_units(array.data_type()),
        false,
    )
    .expect("64-bit domains fit i256");
    let n = bins.count();
    let native = |edge: i256| edge.to_i128().expect("64-bit bins fit i128");
    let cuts: Vec<_> = bins.cuts().map(native).collect();
    let end = native(bins.edge(n));
    let bound = |value: i128| {
        if array.data_type().is_unsigned_integer() {
            Ok(Bound::from_u64(array.data_type(), value as u64)?)
        } else {
            Ok(Bound::from_i64(array.data_type(), value as i64)?)
        }
    };
    let mut lo = min as f64;
    let mut hi = end as f64;
    if lo as i128 > min {
        lo = lo.next_down();
    }
    if (hi as i128) < end {
        hi = hi.next_up();
    }
    let mut histogram = count(array, selection, n, true, axis(lo, hi, n), |value| {
        Some(cuts.partition_point(|&cut| cut <= value.into()))
    });
    histogram.extrema = Some(HistogramExtrema::from_bounds(&bound(min)?, &bound(max)?));
    let ranges = bin_ranges(&cuts, bound, |value| bound(value - 1))?;
    Ok(Domain::Bins(RangeHistogram { histogram, ranges }))
}

fn decimal<T: ArrowPrimitiveType>(
    array: &PrimitiveArray<T>,
    selection: &Selection<'_>,
    bins: usize,
    scale: i8,
    widen: impl Fn(T::Native) -> i256,
    narrow: impl Fn(i256) -> T::Native,
) -> Result<Domain, AnalysisError>
where
    T::Native: Ord,
{
    let Some((min, max)) = extrema(array, selection) else {
        return Ok(Domain::Empty);
    };
    let (min, max) = (widen(min), widen(max));
    // Malformed arrays can hold coefficients outside their declared decimal
    // domain. If their bins exceed i256, omit the chart instead of rounding it.
    let Some(bins) = EqualBins::new(min, max, bins, &round_units(array.data_type()), false) else {
        return Ok(Domain::Unsupported);
    };
    let n = bins.count();
    let cuts: Vec<_> = bins.cuts().collect();
    let bound = |coefficient| Ok(Bound::from_decimal(array.data_type(), coefficient, scale)?);
    let (lower, upper) = (bound(min)?, bound(max)?);
    let (lo, hi) = (lower.axis_value(), bound(bins.edge(n))?.axis_value());
    let native_cuts: Vec<_> = cuts.iter().copied().map(narrow).collect();
    let mut histogram = count(array, selection, n, false, axis(lo, hi, n), |value| {
        Some(native_cuts.partition_point(|&cut| cut <= value))
    });
    histogram.extrema = Some(HistogramExtrema::from_bounds(&lower, &upper));
    let ranges = bin_ranges(&cuts, bound, |value| bound(value - i256::ONE))?;
    Ok(Domain::Bins(RangeHistogram { histogram, ranges }))
}

fn floating<T: ArrowPrimitiveType>(
    array: &PrimitiveArray<T>,
    selection: &Selection<'_>,
    bins: usize,
    narrow: impl Fn(f64) -> f64 + Copy,
) -> Result<Domain, AnalysisError>
where
    T::Native: Into<f64>,
{
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut has_infinite = false;
    for_each_valid(array, selection, |_, value| {
        let value: f64 = value.into();
        has_infinite |= value.is_infinite();
        if value.is_finite() {
            min = min.min(value);
            max = max.max(value);
        }
    });
    if min > max {
        return Ok(if has_infinite {
            Domain::InfiniteOnly
        } else {
            Domain::Empty
        });
    }
    let on_grid = |grid: &DecimalGrid<_>| {
        let mut on_grid = true;
        for_each_valid(array, selection, |_, value| {
            let value: f64 = value.into();
            on_grid = on_grid && (!value.is_finite() || grid.contains(value));
        });
        on_grid
    };
    let FloatBins { cuts, lo, hi } = decimal_float_bins(min, max, bins, narrow, on_grid)
        .unwrap_or_else(|| interpolated_float_bins(min, max, bins));
    let n = cuts.len() + 1;
    let native_cuts: Vec<_> = cuts.iter().map(|cut| cut.native).collect();
    let mut histogram = count(array, selection, n, false, axis(lo, hi, n), |value| {
        let value: f64 = value.into();
        (!value.is_nan()).then(|| native_cuts.partition_point(|&cut| cut <= value))
    });
    let bound = |value| Ok(Bound::from_f64(array.data_type(), value)?);
    histogram.extrema = Some(HistogramExtrema::from_bounds(&bound(min)?, &bound(max)?));
    let ranges = bin_ranges(
        &cuts,
        |cut| {
            Ok(Bound::from_float_cut(
                array.data_type(),
                cut.decimal,
                cut.native,
            )?)
        },
        |cut| bound(cut.native.next_down()),
    )?;
    Ok(Domain::Bins(RangeHistogram { histogram, ranges }))
}

struct FloatBins {
    cuts: Vec<FloatCut>,
    lo: f64,
    hi: f64,
}

/// A narrow column stores the value nearest a decimal such as 0.7, which can lie
/// just below it. Bins start at that value and still read as 0.7.
#[derive(Clone, Copy)]
struct FloatCut {
    decimal: f64,
    native: f64,
}

/// Bins of equal width whose edges are decimals with few digits. `None` when no
/// decimal grid is both exact and fine enough for the domain.
fn decimal_float_bins<F: Fn(f64) -> f64 + Copy>(
    min: f64,
    max: f64,
    bins: usize,
    narrow: F,
    on_grid: impl Fn(&DecimalGrid<F>) -> bool,
) -> Option<FloatBins> {
    // The leading digit of a nominal bin's width.
    let power = ((max - min) / bins as f64).log10().floor();
    if !(-22.0..=22.0).contains(&power) {
        return None;
    }
    let power = power as i32;
    let magnitude = min.abs().max(max.abs());
    // Values that all lie on a grid, such as whole numbers or tenths, are binned
    // like the integers that index it. Prefer the coarsest such grid. Checking the
    // extrema first spares most continuous columns a scan.
    let recorded = (power.min(0)..=0)
        .rev()
        .filter_map(|power| DecimalGrid::new(power, magnitude, narrow))
        .find(|grid| grid.contains(min) && grid.contains(max) && on_grid(grid));
    let discrete = recorded.is_some();
    let grid = recorded.or_else(|| DecimalGrid::new(power, magnitude, narrow))?;
    let (first, last) = (grid.floor(min), grid.floor(max));
    let index = |value: f64| i256::from_i128(value as i128);
    let equal = EqualBins::new(
        index(first),
        index(last),
        bins,
        &round_units(&DataType::Float64),
        !discrete && grid.native(last) == max,
    )?;
    let edge = |index: i256| index.as_i128() as f64;
    let cuts: Vec<_> = equal
        .cuts()
        .map(|cut| FloatCut {
            decimal: grid.decimal(edge(cut)),
            native: grid.native(edge(cut)),
        })
        .collect();
    // Nearby cuts can round to the same value of a narrow type.
    let mut previous = min;
    for cut in &cuts {
        if cut.native <= previous {
            return None;
        }
        previous = cut.native;
    }
    Some(FloatBins {
        cuts,
        lo: grid.decimal(first),
        hi: grid.decimal(edge(equal.edge(equal.count()))),
    })
}

fn interpolated_float_bins(min: f64, max: f64, bins: usize) -> FloatBins {
    let span = max - min;
    let mut cuts: Vec<FloatCut> = Vec::new();
    if min < max {
        for i in 1..bins {
            let fraction = i as f64 / bins as f64;
            let cut = if span.is_finite() {
                min + span * fraction
            } else {
                min * (1.0 - fraction) + max * fraction
            };
            // Nearby representable values can collapse several interpolated cuts.
            if cut > min && cut <= max && cuts.last().is_none_or(|previous| previous.native < cut) {
                cuts.push(FloatCut {
                    decimal: cut,
                    native: cut,
                });
            }
        }
    }
    FloatBins {
        cuts,
        lo: min,
        hi: max,
    }
}

fn bin_ranges<C: Copy>(
    cuts: &[C],
    lower: impl Fn(C) -> Result<Bound, AnalysisError>,
    upper: impl Fn(C) -> Result<Bound, AnalysisError>,
) -> Result<Vec<RangeBounds>, AnalysisError> {
    (0..=cuts.len())
        .map(|i| {
            Ok(RangeBounds {
                min: if i == 0 {
                    None
                } else {
                    Some(lower(cuts[i - 1])?)
                },
                max: cuts.get(i).copied().map(&upper).transpose()?,
            })
        })
        .collect()
}

/// Keep the plotting axis finite and nonempty even when exact adjacent
/// coefficients share a floating representation. Bin selection uses indices.
fn axis(lo: f64, hi: f64, bins: usize) -> (f64, f64) {
    if lo.is_finite() && hi.is_finite() && lo < hi && (hi - lo).is_finite() {
        return (lo, hi);
    }
    let expanded = (lo.next_down(), hi.next_up());
    if expanded.0.is_finite()
        && expanded.1.is_finite()
        && expanded.0 < expanded.1
        && (expanded.1 - expanded.0).is_finite()
    {
        expanded
    } else {
        (0.0, bins as f64)
    }
}

fn count<T: ArrowPrimitiveType>(
    array: &PrimitiveArray<T>,
    selection: &Selection<'_>,
    bins: usize,
    integer: bool,
    axis: (f64, f64),
    classify: impl Fn(T::Native) -> Option<usize>,
) -> Histogram {
    let mut histogram = Histogram {
        scale: AxisScale::Linear,
        lo: Some(axis.0),
        hi: Some(axis.1),
        extrema: None,
        integer,
        counts: vec![0; bins],
        bin_edges: Vec::new(),
        non_positive_count: 0,
        infinite_count: 0,
    };
    for_each_valid(array, selection, |_, value| {
        if let Some(bin) = classify(value) {
            histogram.counts[bin] += 1;
        }
    });
    histogram
}

#[cfg(test)]
mod tests;
