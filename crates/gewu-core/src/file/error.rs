//! Errors of reading and writing files, and of the codecs behind them.
use arrow::datatypes::DataType;
use thiserror::Error;

use crate::{InternalError, IoError};

#[derive(Debug, Error)]
pub enum FileError {
    #[error("expected a Parquet, CSV, TSV or XLSX file; specify a format for other extensions")]
    UnknownFormat,
    #[error("could not decode {format}: {source}")]
    Decode {
        format: crate::FileType,
        #[source]
        source: CodecError,
    },
    #[error("XLSX workbook contains no worksheets")]
    NoWorksheets,
    /// The workbook opened. Its other worksheets can still be selected.
    #[error("XLSX worksheet {sheet:?} {source}")]
    Worksheet {
        sheet: String,
        sheets: std::sync::Arc<[String]>,
        #[source]
        source: WorksheetError,
    },
    #[error("column {column:?} has unsupported type {data_type}")]
    UnsupportedColumnType { column: String, data_type: DataType },
    #[error("dataset has {actual} rows, exceeding the supported limit of {limit}")]
    DatasetRows { actual: u64, limit: u64 },
    #[error("worksheet selection requires XLSX, not {0}")]
    NotWorkbook(crate::FileType),
    #[error(transparent)]
    Io(#[from] IoError),
    #[error(transparent)]
    Internal(#[from] InternalError),
}

#[derive(Debug, Error)]
pub enum WorksheetError {
    #[error("does not exist")]
    NotFound,
    #[error("row {row}, column {column} contains {error}")]
    ErrorCell {
        row: u32,
        column: u32,
        error: String,
    },
    #[error("could not be decoded: {0}")]
    Decode(#[from] CodecError),
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("source file {source_path:?} and destination {destination:?} must be different")]
    SourceIsDestination {
        source_path: std::path::PathBuf,
        destination: std::path::PathBuf,
    },
    #[error("could not encode {format}: {source}")]
    Encode {
        format: crate::FileType,
        #[source]
        source: CodecError,
    },
    #[error("the selection exceeds the clipboard limit of {limit} bytes")]
    ClipboardLimit { limit: usize },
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
    #[error(transparent)]
    Csv(csv::Error),
    #[error(transparent)]
    Parquet(parquet::errors::ParquetError),
    #[error(transparent)]
    XlsxRead(calamine::XlsxError),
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
adapter_error_from!(ReadError, Codec: csv::Error);
adapter_error_from!(WriteError, Codec: csv::Error);
adapter_error_from!(ReadError, Codec: parquet::errors::ParquetError);
adapter_error_from!(WriteError, Codec: parquet::errors::ParquetError);
adapter_error_from!(ReadError, Codec: calamine::XlsxError);
adapter_error_from!(WriteError, Codec: rust_xlsxwriter::XlsxError);

impl From<arrow::error::ArrowError> for CodecError {
    fn from(source: arrow::error::ArrowError) -> Self {
        Self::Arrow(source)
    }
}

impl From<csv::Error> for CodecError {
    fn from(source: csv::Error) -> Self {
        Self::Csv(source)
    }
}

impl From<parquet::errors::ParquetError> for CodecError {
    fn from(source: parquet::errors::ParquetError) -> Self {
        Self::Parquet(source)
    }
}

impl From<calamine::XlsxError> for CodecError {
    fn from(source: calamine::XlsxError) -> Self {
        Self::XlsxRead(source)
    }
}

impl From<rust_xlsxwriter::XlsxError> for CodecError {
    fn from(source: rust_xlsxwriter::XlsxError) -> Self {
        Self::XlsxWrite(source)
    }
}
