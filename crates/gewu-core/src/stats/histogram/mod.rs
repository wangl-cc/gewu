//! Shared native binning for statistics and filter charts. Approximate axis
//! values are display-only; counting and selecting a bin use the same cuts.

mod logarithmic;

use std::num::NonZeroU32;

use arrow::{
    array::{
        Array, ArrayRef, AsArray, PrimitiveArray, downcast_integer_array, downcast_temporal_array,
    },
    datatypes::*,
};

use super::AxisScale;
use crate::{
    col_view::{ColView, Selection},
    scalar::Bound,
    stats::{Result, scan::for_each_valid},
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
    /// Linear integer grid (including dates and times). The axis encloses
    /// `min..max + 1`, and small spans have exactly one integer per bin.
    pub integer: bool,
    pub counts: Vec<u64>,
    /// Display edges for logarithmic or decimal-aligned floating-point bins, with
    /// `counts.len() + 1` strictly increasing values. Empty for charts with
    /// evenly spaced display bins or no domain. Native cuts that collapse at f64
    /// log precision are nudged apart for display only.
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
    pub axis: HistogramAxis,
}

/// How to label the domain. Only numeric axes interpolate ticks from the
/// approximate extrema. Always use the original labels at the endpoints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HistogramAxis {
    Number { min: f64, max: f64 },
    Calendar,
    Clock,
    Duration(crate::TimeUnit),
}

impl HistogramExtrema {
    fn from_bounds(min: &Bound, max: &Bound) -> Self {
        let axis = match min.data_type() {
            DataType::Date32 | DataType::Date64 | DataType::Timestamp(..) => {
                HistogramAxis::Calendar
            }
            DataType::Time32(_) | DataType::Time64(_) => HistogramAxis::Clock,
            DataType::Duration(unit) => HistogramAxis::Duration((*unit).into()),
            _ => HistogramAxis::Number {
                min: min.axis_value(),
                max: max.axis_value(),
            },
        };
        Self {
            min: min.display().to_owned(),
            max: max.display().to_owned(),
            axis,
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
enum Domain<H> {
    Bins(H),
    Empty,
    InfiniteOnly,
    Unsupported,
}

/// Counts and native cuts share one pass. Only consumers that show or submit
/// individual intervals materialize their native bounds.
pub(crate) trait Output: Sized {
    fn finish(
        histogram: Histogram,
        ranges: impl FnOnce() -> Result<Vec<RangeBounds>>,
    ) -> Result<Self>;
}

impl Output for Histogram {
    fn finish(histogram: Histogram, _: impl FnOnce() -> Result<Vec<RangeBounds>>) -> Result<Self> {
        Ok(histogram)
    }
}

impl Output for RangeHistogram {
    fn finish(
        histogram: Histogram,
        ranges: impl FnOnce() -> Result<Vec<RangeBounds>>,
    ) -> Result<Self> {
        Ok(Self {
            histogram,
            ranges: ranges()?,
        })
    }
}

pub(crate) fn build_scaled(
    view: ColView<'_>,
    bins: NonZeroU32,
    scale: AxisScale,
) -> Result<Option<RangeHistogram>> {
    match scale {
        AxisScale::Linear => Ok(match build_bins(view.array(), view.selection(), bins)? {
            Domain::Bins(histogram) => Some(histogram),
            Domain::Empty | Domain::InfiniteOnly | Domain::Unsupported => None,
        }),
        AxisScale::Log10 => logarithmic::build(view, bins).map(Some),
    }
}

#[cfg(test)]
fn counts(view: ColView<'_>, bins: u32) -> Result<Histogram> {
    statistics(
        view.array(),
        view.selection(),
        NonZeroU32::new(bins).unwrap(),
    )
}

pub(crate) fn counts_scaled<H: Output>(
    view: ColView<'_>,
    bins: NonZeroU32,
    scale: AxisScale,
) -> Result<H> {
    match scale {
        AxisScale::Linear => statistics(view.array(), view.selection(), bins),
        AxisScale::Log10 => logarithmic::build(view, bins),
    }
}

/// Storage types handled by native histogram binning.
pub(crate) fn supports_histogram(data_type: &DataType) -> bool {
    use DataType::*;
    matches!(
        data_type,
        Int8 | Int16
            | Int32
            | Int64
            | UInt8
            | UInt16
            | UInt32
            | UInt64
            | Float16
            | Float32
            | Float64
            | Decimal32(..)
            | Decimal64(..)
            | Decimal128(..)
            | Decimal256(..)
            | Date32
            | Date64
            | Time32(_)
            | Time64(_)
            | Timestamp(..)
            | Duration(_)
    )
}

fn statistics<H: Output>(
    array: &ArrayRef,
    selection: &Selection<'_>,
    bins: NonZeroU32,
) -> Result<H> {
    let histogram = supports_histogram(array.data_type());
    if !histogram {
        return Err(crate::AnalysisError::UnsupportedType {
            operation: crate::AnalysisOperation::Distribution,
            data_type: array.data_type().clone(),
        });
    }
    match build_bins(array, selection, bins)? {
        Domain::Bins(histogram) => return Ok(histogram),
        Domain::Empty => {}
        Domain::InfiniteOnly => {
            return Err(crate::AnalysisError::NoFiniteValues);
        }
        Domain::Unsupported => {
            return Err(crate::AnalysisError::UnrepresentableDomain {
                data_type: array.data_type().clone(),
            });
        }
    }
    H::finish(
        Histogram {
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
        || Ok(Vec::new()),
    )
}

fn build_bins<H: Output>(
    array: &ArrayRef,
    selection: &Selection<'_>,
    bins: NonZeroU32,
) -> Result<Domain<H>> {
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
        DataType::Float16 => floating(array.as_primitive::<Float16Type>(), selection, bins),
        DataType::Float32 => floating(array.as_primitive::<Float32Type>(), selection, bins),
        DataType::Float64 => floating(array.as_primitive::<Float64Type>(), selection, bins),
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

/// Start offset of a bin on a discrete, inclusive domain of `span` values.
pub(super) fn integer_cut_offset(span: u128, bins: usize, cut: usize) -> u128 {
    (span * cut as u128).div_ceil(bins as u128)
}

fn integer<T: ArrowPrimitiveType, H: Output>(
    array: &PrimitiveArray<T>,
    selection: &Selection<'_>,
    bins: usize,
) -> Result<Domain<H>>
where
    T::Native: Into<i128> + Ord,
{
    let Some((min, max)) = extrema(array, selection) else {
        return Ok(Domain::Empty);
    };
    let (min, max) = (min.into(), max.into());
    // Every supported integer/temporal array fits i64 or u64, so this inclusive
    // domain and the small interpolation products fit comfortably in i128.
    let span = max - min + 1;
    let n = span.min(bins as i128) as usize;
    let cuts: Vec<_> = (1..n)
        .map(|i| min + integer_cut_offset(span as u128, n, i) as i128)
        .collect();
    let bound = |value: i128| {
        if array.data_type().is_unsigned_integer() {
            Ok(Bound::from_u64(array.data_type(), value as u64)?)
        } else {
            Ok(Bound::from_i64(array.data_type(), value as i64)?)
        }
    };
    let mut lo = min as f64;
    let mut hi = (max + 1) as f64;
    if lo as i128 > min {
        lo = lo.next_down();
    }
    if (hi as i128) < max + 1 {
        hi = hi.next_up();
    }
    let mut histogram = count(array, selection, n, true, axis(lo, hi, n), |value| {
        Some(cuts.partition_point(|&cut| cut <= value.into()))
    });
    histogram.extrema = Some(HistogramExtrema::from_bounds(&bound(min)?, &bound(max)?));
    H::finish(histogram, || {
        bin_ranges(&cuts, bound, |value| bound(value - 1))
    })
    .map(Domain::Bins)
}

fn decimal<T: ArrowPrimitiveType, H: Output>(
    array: &PrimitiveArray<T>,
    selection: &Selection<'_>,
    bins: usize,
    scale: i8,
    widen: impl Fn(T::Native) -> i256,
    narrow: impl Fn(i256) -> T::Native,
) -> Result<Domain<H>>
where
    T::Native: Ord,
{
    let Some((min, max)) = extrema(array, selection) else {
        return Ok(Domain::Empty);
    };
    let (min, max) = (widen(min), widen(max));
    // Malformed arrays can hold coefficients outside their declared decimal
    // domain. If their span exceeds i256, omit the chart instead of rounding it.
    let Some(span) = max
        .checked_sub(min)
        .and_then(|span| span.checked_add(i256::ONE))
    else {
        return Ok(Domain::Unsupported);
    };
    let n = span
        .to_i128()
        .map_or(bins, |span| span.min(bins as i128) as usize);
    let divisor = i256::from_i128(n as i128);
    let quotient = span / divisor;
    let remainder = (span % divisor)
        .to_i128()
        .expect("remainder is smaller than the bin count");
    let cuts: Vec<_> = (1..n)
        .map(|i| {
            // ceil(span * i / n), without overflowing the wide coefficient type.
            min + quotient * i256::from_i128(i as i128)
                + i256::from_i128((remainder * i as i128 + n as i128 - 1) / n as i128)
        })
        .collect();
    let bound = |coefficient| Ok(Bound::from_decimal(array.data_type(), coefficient, scale)?);
    let (lower, upper) = (bound(min)?, bound(max)?);
    let (lo, hi) = (lower.axis_value(), upper.axis_value());
    let native_cuts: Vec<_> = cuts.iter().copied().map(narrow).collect();
    let mut histogram = count(array, selection, n, false, axis(lo, hi, n), |value| {
        Some(native_cuts.partition_point(|&cut| cut <= value))
    });
    histogram.extrema = Some(HistogramExtrema::from_bounds(&lower, &upper));
    H::finish(histogram, || {
        bin_ranges(&cuts, bound, |value| bound(value - i256::ONE))
    })
    .map(Domain::Bins)
}

fn floating<T: ArrowPrimitiveType, H: Output>(
    array: &PrimitiveArray<T>,
    selection: &Selection<'_>,
    bins: usize,
) -> Result<Domain<H>>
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
    let edges = decimal_float_edges(min, max, bins);
    let fallback;
    let cuts = if let Some(edges) = &edges {
        &edges[1..edges.len() - 1]
    } else {
        fallback = interpolated_float_cuts(min, max, bins);
        &fallback
    };
    let bound = |value| Ok(Bound::from_f64(array.data_type(), value)?);
    let n = cuts.len() + 1;
    let mut histogram = count(array, selection, n, false, axis(min, max, n), |value| {
        let value: f64 = value.into();
        (!value.is_nan()).then(|| cuts.partition_point(|&cut| cut <= value))
    });
    histogram.extrema = Some(HistogramExtrema::from_bounds(&bound(min)?, &bound(max)?));
    histogram.bin_edges = edges.clone().unwrap_or_default();
    H::finish(histogram, || {
        bin_ranges(cuts, bound, |value: f64| bound(value.next_down()))
    })
    .map(Domain::Bins)
}

/// Snap the internal cuts to a decimal grid while keeping the requested number
/// of bins. Draw with those same edges, since adjacent bins can differ in width.
fn decimal_float_edges(min: f64, max: f64, bins: usize) -> Option<Vec<f64>> {
    if bins == 1 {
        return None;
    }
    let span = max - min;
    // A grid unit no wider than half a nominal bin keeps snapped cuts separated
    // and avoids overwhelming the narrow first and last bins.
    let power = (0.5 * (span / bins as f64)).log10().floor();
    if !(-22.0..=22.0).contains(&power) {
        return None;
    }
    // These powers of ten and the rounded grid indices fit exactly in f64.
    let factor = 10.0_f64.powi(power.abs() as i32);
    let grid_index = |value: f64| {
        if power < 0.0 {
            value * factor
        } else {
            value / factor
        }
    };
    if grid_index(min.abs().max(max.abs())) > (1_u64 << 52) as f64 {
        return None;
    }

    let mut edges = Vec::with_capacity(bins + 1);
    edges.push(min);
    let mut previous = min;
    for i in 1..bins {
        let index = grid_index(min + span * (i as f64 / bins as f64)).round();
        let cut = if power < 0.0 {
            index / factor
        } else {
            index * factor
        };
        if !(cut > previous && cut < max) {
            return None;
        }
        edges.push(cut);
        previous = cut;
    }
    edges.push(max);
    Some(edges)
}

fn interpolated_float_cuts(min: f64, max: f64, bins: usize) -> Vec<f64> {
    if min == max {
        return Vec::new();
    }
    let span = max - min;
    let mut cuts = Vec::with_capacity(bins - 1);
    for i in 1..bins {
        let fraction = i as f64 / bins as f64;
        let cut = if span.is_finite() {
            min + span * fraction
        } else {
            min * (1.0 - fraction) + max * fraction
        };
        // Nearby representable values can collapse several interpolated cuts.
        if cut > min && cut <= max && cuts.last().is_none_or(|previous| *previous < cut) {
            cuts.push(cut);
        }
    }
    cuts
}

fn bin_ranges<C: Copy>(
    cuts: &[C],
    lower: impl Fn(C) -> Result<Bound>,
    upper: impl Fn(C) -> Result<Bound>,
) -> Result<Vec<RangeBounds>> {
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
