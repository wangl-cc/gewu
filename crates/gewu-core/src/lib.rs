//! In-memory table queries over immutable Arrow data.
//!
//! Open a [`Dataset`] and wrap it in [`std::sync::Arc`]. [`Dataset::filter`] selects
//! source rows for analysis. [`FilteredView::sort`] orders them for formatting,
//! [cell search](OrderedView::find) and [export](OrderedView::export). Each view
//! retains its data independently of the lifetime of the previous view.
//!
//! Callers own the active query and the visible column order. Opening, filtering,
//! sorting and analysis run synchronously. For long operations, run the work on a
//! worker thread and check that the request is still current before publishing.
//! [`Find::counts_at`] supports cooperative cancellation between batches.
//! [`Export::cancel`] can stop a write before the destination is replaced.
//!
//! The default features are `parquet`, `csv` (including TSV) and `xlsx`.
//! [`FileType`] covers every format in all builds. Using a disabled codec
//! returns [`FileError::FormatDisabled`].

mod col_view;
mod column;
mod dataset;
mod error;
mod execution;
mod file;
mod find;
pub(crate) mod format;
pub(crate) mod query;
mod row_ids;
mod scalar;
mod stats;
mod types;
mod view;

pub use column::{
    ColumnCapabilities, ColumnError, ColumnId, ColumnInfo, ColumnOperation, ExactValue,
    FilterChoices, FilterError, FilterKind, ValueCategory, ValueChoice, ValueParseError,
};
pub use dataset::Dataset;
pub use error::{Error, InternalError, IoError, IoOperation, Result};
pub use file::{
    CodecError, Export, ExportError, ExportOptions, ExportProgress, FileError, FileMetadata,
    FileOperation, FileType, OpenOptions, ParquetCompression, xlsx_sheet_names,
};
pub use find::{
    CellMatch, ColumnHighlight, Find, FindCounts, FindError, FindHighlight, FindStep,
    MAX_FIND_HIGHLIGHT_ROWS,
};
pub use query::{ColumnFilter, ColumnSort, Filter, FilterCondition, RangeInput, TextMatch};
pub use scalar::BoundError;
pub use stats::{
    AnalysisCapabilities, AnalysisError, AnalysisField, AnalysisOperation, AxisScale, Histogram,
    HistogramAxis, HistogramExtrema, LengthSummary, LengthUnit, MAX_FILTER_HISTOGRAM_BINS,
    MAX_HISTOGRAM_BINS, MAX_SCATTER_POINTS, NumericStatistics, RangeBound, RangeBounds,
    RangeHistogram, ScatterAxisKind, ScatterPoint, ScatterResult, StatisticValue, TimeUnit,
    ValueFrequency, ValueSummary,
};
pub use view::{ColumnReader, FilteredView, OrderedView, Preview, SourceRow, ViewRow};
