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
//!
//! # Filter, sort and read a column
//!
//! With the `csv` feature, read a file with `name` and `score` headers and list
//! people who scored at least five, highest score first.
//!
//! ```no_run
//! use std::sync::Arc;
//!
//! use gewu_core::{ColumnFilter, ColumnSort, Dataset, Filter, ViewRow};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let data = Arc::new(Dataset::open("scores.csv")?);
//! let score = data.column_id("score").ok_or("missing score column")?;
//! let passing = data.filter(&[ColumnFilter {
//!     column: score,
//!     filter: Filter::range(Some("5".into()), None, false),
//! }])?;
//! let ranked = passing.sort(&[ColumnSort {
//!     column: score,
//!     descending: true,
//! }])?;
//! let mut names = ranked.reader(data.column_id("name").ok_or("missing name column")?)?;
//! for row in 0..ranked.row_count() {
//!     println!("{}", names.text(ViewRow(row))?.unwrap_or("(unnamed)"));
//! }
//! # Ok(())
//! # }
//! ```
//!
//! Reuse the [`ColumnReader`] across rows. For a selection, use
//! [`OrderedView::exact_filter_for_cell`] to preserve the original value
//! even when its display text is rounded or truncated.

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
    HistogramExtrema, LengthSummary, LengthUnit, MAX_FILTER_HISTOGRAM_BINS, MAX_HISTOGRAM_BINS,
    MAX_SCATTER_POINTS, NumericDomain, NumericStatistics, RangeBound, RangeBounds, RangeHistogram,
    ScatterPoint, ScatterResult, StatisticValue, TimeUnit, ValueFrequency, ValueSummary,
};
pub use view::{ColumnReader, FilteredView, OrderedView, Preview, SourceRow, ViewRow};
