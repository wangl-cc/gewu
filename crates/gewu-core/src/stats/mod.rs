//! Analysis modules and their public result projections.

pub(crate) mod analysis;
mod error;
mod histogram;
mod lengths;
mod median;
pub(crate) mod numeric;
mod scale;
mod scan;
pub(crate) mod scatter;
mod values;

pub use analysis::{AnalysisCapabilities, AnalysisField};
pub(crate) use analysis::{capabilities, count_nulls};
pub(crate) use error::Result;
pub use error::{AnalysisError, AnalysisOperation};

/// The most bins a distribution or length histogram accepts. A chart cannot show more
/// bins than a display has pixel columns, and the cap bounds each request's count and
/// label buffers.
pub const MAX_HISTOGRAM_BINS: u32 = 4096;
/// The most bins a range editor's histogram accepts. Each bin carries exact native bounds
/// for filtering, and the editor shows the chart in a popover.
pub const MAX_FILTER_HISTOGRAM_BINS: u32 = 60;
pub use histogram::{
    Histogram, HistogramAxis, HistogramExtrema, RangeBound, RangeBounds, RangeHistogram,
};
pub(crate) use histogram::{
    Output as HistogramOutput, build_scaled, counts_scaled, supports_histogram,
};
pub(crate) use lengths::analyze as analyze_lengths;
pub use lengths::{LengthSummary, LengthUnit};
pub(crate) use numeric::analyze as analyze_statistics;
pub use numeric::{NumericStatistics, StatisticValue};
pub use scale::AxisScale;
pub(crate) use scale::supports_logarithmic;
pub use scatter::{MAX_SCATTER_POINTS, ScatterAxisKind, ScatterPoint, ScatterResult, TimeUnit};
pub(crate) use values::analyze as analyze_values;
pub use values::{ValueFrequency, ValueSummary};
