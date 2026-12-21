//! Each failure has one owner. Operations spanning domains return [`Result`]
//! directly so callers see the original cause regardless of the calling path.
use std::path::PathBuf;

use thiserror::Error;

use crate::{AnalysisError, ColumnError, ExportError, FileError, FilterError, FindError};

/// The cause of an engine operation's failure.
/// Column and filter errors keep their own variants even during analysis.
/// I/O errors stay with the file or export operation that attempted the I/O.
#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Column(#[from] ColumnError),
    #[error(transparent)]
    Filter(#[from] FilterError),
    #[error(transparent)]
    Find(#[from] FindError),
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
    #[error(transparent)]
    Export(#[from] ExportError),
    #[error(transparent)]
    Internal(#[from] InternalError),
}

#[derive(Debug, Error)]
#[error("I/O error during {operation:?} on {path:?}: {source}")]
pub struct IoError {
    pub operation: IoOperation,
    pub path: PathBuf,
    #[source]
    pub source: std::io::Error,
}

impl IoError {
    pub(crate) fn new(
        operation: IoOperation,
        path: impl Into<PathBuf>,
        source: std::io::Error,
    ) -> Self {
        Self {
            operation,
            path: path.into(),
            source,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoOperation {
    Canonicalize,
    ReadMetadata,
    Open,
    Read,
    Seek,
    CreateTemporaryFile,
    Sync,
    Commit,
}

#[derive(Debug, Error)]
pub enum InternalError {
    #[error(transparent)]
    Arrow(#[from] arrow::error::ArrowError),
    #[error("internal invariant violated: {0}")]
    Invariant(String),
}

impl From<arrow::error::ArrowError> for Error {
    fn from(source: arrow::error::ArrowError) -> Self {
        InternalError::Arrow(source).into()
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
