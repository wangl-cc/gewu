//! Errors of reading and writing files, and of the codecs behind them.
use arrow::datatypes::DataType;
use thiserror::Error;

use crate::{ColumnId, InternalError, IoError};

#[derive(Debug, Error)]
pub enum FileError {
    #[error("expected a Parquet, CSV, TSV or XLSX file; specify a format for other extensions")]
    UnknownFormat,
    #[error("{format} support is disabled in this build")]
    FormatDisabled { format: crate::FileType },
    #[error("could not decode {format}: {source}")]
    Decode {
        format: crate::FileType,
        #[source]
        source: CodecError,
    },
    #[error("XLSX workbook contains no worksheets")]
    NoWorksheets,
    #[error("XLSX worksheet {sheet:?} does not exist")]
    SheetNotFound { sheet: String },
    #[error("XLSX worksheet {sheet:?}, row {row}, column {column} contains {error}")]
    ErrorCell {
        sheet: String,
        row: u32,
        column: u32,
        error: String,
    },
    #[error("column {column:?} has unsupported type {data_type}")]
    UnsupportedColumnType { column: String, data_type: DataType },
    #[error("dataset has {actual} rows, exceeding the supported limit of {limit}")]
    DatasetRows { actual: u64, limit: u64 },
    #[error("{operation:?} requires {expected}, not {actual}")]
    UnexpectedFormat {
        operation: FileOperation,
        expected: crate::FileType,
        actual: crate::FileType,
    },
    #[error(transparent)]
    Io(#[from] IoError),
    #[error(transparent)]
    Internal(#[from] InternalError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOperation {
    SheetListing,
    SheetSelection,
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("source file {source_path:?} and destination {destination:?} must be different")]
    SourceIsDestination {
        source_path: std::path::PathBuf,
        destination: std::path::PathBuf,
    },
    #[error("{format} cannot export nested columns {columns:?}; use Parquet to preserve them")]
    NestedColumns {
        format: crate::FileType,
        columns: Vec<ColumnId>,
    },
    #[error("could not encode {format}: {source}")]
    Encode {
        format: crate::FileType,
        #[source]
        source: CodecError,
    },
    #[error("{format} support is disabled in this build")]
    FormatDisabled { format: crate::FileType },
    #[error("this export has already been started")]
    AlreadyStarted,
    #[error("the export exceeds the size limit of {limit} bytes")]
    SizeLimit { limit: u64 },
    #[error("XLSX export has {actual} data rows, exceeding the limit of {limit}")]
    XlsxRows { actual: u64, limit: u64 },
    #[error("XLSX export has {actual} columns, exceeding the limit of {limit}")]
    XlsxColumns { actual: u32, limit: u32 },
    #[error(transparent)]
    Io(#[from] IoError),
    #[error("cancelled")]
    Cancelled,
    #[error(transparent)]
    Internal(#[from] InternalError),
}

/// The library failure behind [`FileError::Decode`] or [`ExportError::Encode`].
#[derive(Debug, Error)]
pub enum CodecError {
    #[error(transparent)]
    Arrow(arrow::error::ArrowError),
    #[cfg(feature = "csv")]
    #[error(transparent)]
    Csv(csv::Error),
    #[cfg(feature = "parquet")]
    #[error(transparent)]
    Parquet(parquet::errors::ParquetError),
    #[cfg(feature = "xlsx")]
    #[error(transparent)]
    XlsxRead(calamine::XlsxError),
    #[cfg(feature = "xlsx")]
    #[error(transparent)]
    XlsxWrite(rust_xlsxwriter::XlsxError),
}

/// A failure inside a format reader. A codec failure has no format of its own, so the
/// reader's caller attaches one with [`Self::with_format`]; the type keeps a codec failure
/// from reaching callers as anything but [`FileError::Decode`].
#[derive(Debug)]
pub(super) enum ReadError {
    Codec(CodecError),
    File(FileError),
}

impl ReadError {
    pub(super) fn with_format(self, format: crate::FileType) -> FileError {
        match self {
            Self::Codec(source) => FileError::Decode { format, source },
            Self::File(error) => error,
        }
    }
}

/// A failure inside a format writer; [`Self::with_format`] makes a codec failure
/// [`ExportError::Encode`].
#[derive(Debug)]
pub(super) enum WriteError {
    Codec(CodecError),
    Export(ExportError),
}

impl WriteError {
    pub(super) fn with_format(self, format: crate::FileType) -> ExportError {
        match self {
            Self::Codec(source) => ExportError::Encode { format, source },
            Self::Export(error) => error,
        }
    }
}

macro_rules! adapter_error_from {
    ($adapter:ident, $wrapped:ident: $($source:ty),*) => {
        $(impl From<$source> for $adapter {
            fn from(source: $source) -> Self {
                Self::$wrapped(source.into())
            }
        })*
    };
}

adapter_error_from!(ReadError, File: FileError, IoError);
adapter_error_from!(WriteError, Export: ExportError, IoError, InternalError);
adapter_error_from!(ReadError, Codec: arrow::error::ArrowError);
adapter_error_from!(WriteError, Codec: arrow::error::ArrowError);
#[cfg(feature = "csv")]
adapter_error_from!(ReadError, Codec: csv::Error);
#[cfg(feature = "csv")]
adapter_error_from!(WriteError, Codec: csv::Error);
#[cfg(feature = "parquet")]
adapter_error_from!(ReadError, Codec: parquet::errors::ParquetError);
#[cfg(feature = "parquet")]
adapter_error_from!(WriteError, Codec: parquet::errors::ParquetError);
#[cfg(feature = "xlsx")]
adapter_error_from!(ReadError, Codec: calamine::XlsxError);
#[cfg(feature = "xlsx")]
adapter_error_from!(WriteError, Codec: rust_xlsxwriter::XlsxError);

impl From<arrow::error::ArrowError> for CodecError {
    fn from(source: arrow::error::ArrowError) -> Self {
        Self::Arrow(source)
    }
}

#[cfg(feature = "csv")]
impl From<csv::Error> for CodecError {
    fn from(source: csv::Error) -> Self {
        Self::Csv(source)
    }
}

#[cfg(feature = "parquet")]
impl From<parquet::errors::ParquetError> for CodecError {
    fn from(source: parquet::errors::ParquetError) -> Self {
        Self::Parquet(source)
    }
}

#[cfg(feature = "xlsx")]
impl From<calamine::XlsxError> for CodecError {
    fn from(source: calamine::XlsxError) -> Self {
        Self::XlsxRead(source)
    }
}

#[cfg(feature = "xlsx")]
impl From<rust_xlsxwriter::XlsxError> for CodecError {
    fn from(source: rust_xlsxwriter::XlsxError) -> Self {
        Self::XlsxWrite(source)
    }
}
