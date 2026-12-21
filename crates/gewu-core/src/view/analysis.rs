//! Typed column and scatter analyses over an immutable [`FilteredView`].

use std::num::NonZeroU32;

use super::FilteredView;
use crate::{
    AxisScale, ColumnId, LengthSummary, NumericStatistics, RangeHistogram, Result, ValueSummary,
    stats,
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
        Ok(stats::analyze_statistics(self.col(column)?)?)
    }

    /// Count values in 1 through [`crate::MAX_HISTOGRAM_BINS`] requested bins.
    /// An invalid count, unsupported type or incompatible scale returns an error.
    /// Each bin includes its exact filter bounds. All filters apply, including
    /// this column’s own. Use [`Self::filter_distribution`] when editing it.
    pub fn distribution(
        &self,
        column: ColumnId,
        bins: u32,
        scale: AxisScale,
    ) -> Result<RangeHistogram> {
        let view = self.col(column)?;
        let bins = validate_bins(
            bins,
            stats::MAX_HISTOGRAM_BINS,
            crate::AnalysisOperation::Distribution,
        )?;
        Ok(stats::distribution(view, bins, scale)?)
    }

    /// Estimate non-null cardinality and recount candidate frequencies.
    /// Compact dictionaries give exact counts. Otherwise the candidate list
    /// may omit frequent values and hash collisions can merge groups.
    /// Use [`Self::filter_choices`] when a complete list is required.
    pub fn values(&self, column: ColumnId) -> Result<ValueSummary> {
        Ok(stats::analyze_values(self.col(column)?)?)
    }

    /// Length statistics and a linear histogram in the column's length unit.
    /// Request 1 through [`crate::MAX_HISTOGRAM_BINS`] bins. Other counts
    /// return [`crate::AnalysisError::InvalidBinCount`].
    pub fn lengths(&self, column: ColumnId, bins: u32) -> Result<LengthSummary> {
        let view = self.col(column)?;
        let bins = validate_bins(
            bins,
            stats::MAX_HISTOGRAM_BINS,
            crate::AnalysisOperation::Lengths,
        )?;
        Ok(stats::analyze_lengths(view, bins)?)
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
