//! Data engine for gewu, a read-only table viewer.
//!
//! Callers share immutable [`Dataset`], [`FilteredView`] and [`OrderedView`] values across
//! threads, own their query conditions and choose which result to display. Sorting and filtering
//! never move data; they only produce a new list of row numbers.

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
    ColumnCapabilities, ColumnError, ColumnId, ColumnInfo, ColumnOperation, FilterChoices,
    FilterError, FilterKind, ValueCategory, ValueChoice, ValueParseError,
};
pub use dataset::Dataset;
pub use error::{Error, InternalError, IoError, IoOperation, Result};
pub use file::{
    CodecError, Export, ExportError, ExportOptions, ExportProgress, FileError, FileMetadata,
    FileOperation, FileType, OpenOptions, ParquetCompression, xlsx_sheet_names,
};
pub use find::{
    CellMatch, ColumnHighlight, Find, FindCounts, FindError, FindHighlight,
    MAX_FIND_HIGHLIGHT_ROWS, MAX_FIND_PAGE_SIZE,
};
pub use query::{ColumnFilter, ColumnSort, Filter, FilterCondition, TextMatch};
pub use scalar::BoundError;
pub use stats::{
    AnalysisCapabilities, AnalysisError, AnalysisField, AnalysisOperation, AxisScale, Histogram,
    LengthSummary, LengthUnit, MAX_FILTER_HISTOGRAM_BINS, MAX_HISTOGRAM_BINS, MAX_SCATTER_POINTS,
    NumericStatistics, RangeBound, RangeBounds, RangeHistogram, ScatterAxisKind, ScatterPoint,
    ScatterResult, TimeUnit, ValueFrequency, ValueSummary,
};
pub use view::{FilteredView, FormattedColumnSegment, OrderedView, SourceRow, ViewRow};
