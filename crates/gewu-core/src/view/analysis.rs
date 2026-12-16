//! Typed column and scatter analyses over an immutable [`FilteredView`].

use std::num::NonZeroU32;

use super::FilteredView;
use crate::{
    AxisScale, ColumnId, Histogram, LengthSummary, NumericStatistics, Result, ValueSummary,
    col_view::ColView, stats,
};

impl FilteredView {
    /// Sample finite coordinate pairs deterministically by source row.
    /// With no X column, X is the zero-based source row and must use a linear scale.
    /// A logarithmic axis requires [`crate::ColumnCapabilities::logarithmic`]
    /// and excludes nonpositive coordinates. Points retain their original units.
    ///
    /// Request 1 through [`crate::MAX_SCATTER_POINTS`] points. An invalid limit,
    /// unsupported type or incompatible scale returns an analysis error.
    /// If [`crate::ScatterResult::eligible_rows`] exceeds the returned point count,
    /// the sample may omit outliers.
    pub fn scatter(
        &self,
        x_column: Option<ColumnId>,
        y_column: ColumnId,
        limit: u32,
        x_scale: AxisScale,
        y_scale: AxisScale,
    ) -> Result<crate::ScatterResult> {
        let x = x_column
            .map(|column| self.column_array(column))
            .transpose()?;
        let y = self.column_array(y_column)?;
        Ok(stats::scatter::analyze(
            x,
            y,
            self.rows.as_slice(),
            limit,
            x_scale,
            y_scale,
        )?)
    }

    /// Logical missing-value count in the requested view.
    pub fn count_nulls(&self, column: ColumnId) -> Result<u64> {
        Ok(stats::count_nulls(self.col(column)?))
    }

    /// Compute statistics over the filtered rows. The median uses native values
    /// and temporary storage proportional to the selected row count. Mean and
    /// standard deviation are floating-point estimates.
    pub fn statistics(&self, column: ColumnId) -> Result<NumericStatistics> {
        Ok(self.with_analysis_view(column, stats::analyze_statistics)?)
    }

    /// Count values in 1 through [`crate::MAX_HISTOGRAM_BINS`] requested bins.
    /// An invalid count, unsupported type or incompatible scale returns an error.
    /// For selectable bins, use [`Self::distribution_with_ranges`].
    pub fn distribution(&self, column: ColumnId, bins: u32, scale: AxisScale) -> Result<Histogram> {
        self.compute_distribution(column, bins, scale)
    }

    /// Like [`Self::distribution`], with exact inclusive bounds for each bin.
    /// All filters apply. To ignore this column's filter while editing it, use
    /// [`Self::filter_distribution`].
    pub fn distribution_with_ranges(
        &self,
        column: ColumnId,
        bins: u32,
        scale: AxisScale,
    ) -> Result<crate::RangeHistogram> {
        self.compute_distribution(column, bins, scale)
    }

    fn compute_distribution<H: stats::HistogramOutput>(
        &self,
        column: ColumnId,
        bins: u32,
        scale: AxisScale,
    ) -> Result<H> {
        Ok(self.with_analysis_view(column, |view| {
            let bins = validate_bins(
                bins,
                stats::MAX_HISTOGRAM_BINS,
                crate::AnalysisOperation::Distribution,
            )?;
            stats::counts_scaled(view, bins, scale)
        })?)
    }

    /// Estimate non-null cardinality and recount candidate frequencies.
    /// Compact dictionaries give exact counts. Otherwise the candidate list
    /// may omit frequent values and hash collisions can merge groups.
    /// Use [`Self::filter_choices`] when a complete list is required.
    pub fn values(&self, column: ColumnId) -> Result<ValueSummary> {
        Ok(self.with_analysis_view(column, stats::analyze_values)?)
    }

    /// Length statistics and a linear histogram in the column's length unit.
    /// Request 1 through [`crate::MAX_HISTOGRAM_BINS`] bins. Other counts
    /// return [`crate::AnalysisError::InvalidBinCount`].
    pub fn lengths(&self, column: ColumnId, bins: u32) -> Result<LengthSummary> {
        Ok(self.with_analysis_view(column, |view| {
            let bins = validate_bins(
                bins,
                stats::MAX_HISTOGRAM_BINS,
                crate::AnalysisOperation::Lengths,
            )?;
            stats::analyze_lengths(view, bins)
        })?)
    }

    fn with_analysis_view<T>(
        &self,
        column: ColumnId,
        compute: impl FnOnce(ColView<'_>) -> stats::Result<T>,
    ) -> stats::Result<T> {
        compute(self.col(column)?)
    }
}

pub(super) fn validate_bins(
    bins: u32,
    max: u32,
    operation: crate::AnalysisOperation,
) -> stats::Result<NonZeroU32> {
    NonZeroU32::new(bins)
        .filter(|n| n.get() <= max)
        .ok_or(crate::AnalysisError::InvalidBinCount {
            operation,
            value: bins,
            min: 1,
            max,
        })
}
