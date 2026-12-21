//! File adapters translate external formats to and from Arrow data.
//! Copy and file export share a projection. Only a file export commits a destination.

use std::{
    fs::File,
    io::{Read, Seek},
    path::Path,
    sync::atomic::{AtomicBool, AtomicU64},
};

use arrow::{
    array::{ArrayRef, RecordBatch},
    datatypes::SchemaRef,
};

use crate::{Result, row_ids::RowSlice};

mod delimited;
mod error;
pub mod export;
mod source;
pub(crate) use source::Source;
mod parquet;
mod xlsx;

pub use error::{CodecError, ExportError, FileError, FileOperation};
pub use export::{Export, ExportProgress};

pub(crate) const CHUNK_ROWS: usize = 8 * 1024;

/// A supported file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileType {
    Parquet,
    Csv,
    Tsv,
    Xlsx,
}

impl FileType {
    /// The format a path's extension names, ignoring case. The content is not inspected,
    /// so an extensionless Parquet file has none; opening it still detects the format.
    pub fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        [Self::Parquet, Self::Csv, Self::Tsv, Self::Xlsx]
            .into_iter()
            .find(|format| extension.eq_ignore_ascii_case(format.extension()))
    }

    /// The conventional file extension, lowercase and without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Parquet => "parquet",
            Self::Csv => "csv",
            Self::Tsv => "tsv",
            Self::Xlsx => "xlsx",
        }
    }

    /// Whether the first row can be read either as column names or as data
    /// ([`OpenOptions::has_header`]).
    pub fn has_header_choice(self) -> bool {
        matches!(self, Self::Csv | Self::Tsv | Self::Xlsx)
    }

    /// Whether a file holds named worksheets ([`OpenOptions::sheet`]).
    pub fn has_worksheets(self) -> bool {
        self == Self::Xlsx
    }

    fn detect(path: &Path, file: &mut File) -> Result<Self, FileError> {
        // A CSV header can itself start with PAR1, so a recognized extension
        // takes precedence over the extensionless Parquet fallback.
        if let Some(format) = Self::from_path(path) {
            return Ok(format);
        }
        let mut magic = [0; 4];
        let n = file
            .read(&mut magic)
            .map_err(|error| crate::IoError::new(crate::IoOperation::Read, path, error))?;
        file.rewind()
            .map_err(|error| crate::IoError::new(crate::IoOperation::Seek, path, error))?;
        if n == 4 && &magic == b"PAR1" {
            return Ok(Self::Parquet);
        }
        Err(crate::FileError::UnknownFormat)
    }
}

impl std::fmt::Display for FileType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Parquet => "Parquet",
            Self::Csv => "CSV",
            Self::Tsv => "TSV",
            Self::Xlsx => "XLSX",
        })
    }
}

/// Options for opening a table. CSV/TSV infer types over the entire input.
/// XLSX opens its first worksheet unless a sheet name is supplied.
#[derive(Debug, Clone)]
pub struct OpenOptions {
    pub format: Option<FileType>,
    /// Treat the first record as column names for CSV, TSV and XLSX.
    pub has_header: bool,
    /// XLSX worksheet name. Rejected for other file formats.
    pub sheet: Option<String>,
}

impl Default for OpenOptions {
    fn default() -> Self {
        Self {
            format: None,
            has_header: true,
            sheet: None,
        }
    }
}

/// Parquet compression algorithms compiled into this build.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ParquetCompression {
    #[default]
    Zstd,
    Snappy,
    Gzip,
    Brotli,
    Lz4,
    Uncompressed,
}

/// Metadata that belongs to a particular file format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileMetadata {
    Parquet {
        row_groups: u32,
        compression: Vec<String>,
        created_by: Option<String>,
        key_values: Vec<(String, String)>,
    },
    Delimited,
    Xlsx {
        sheet: String,
        sheets: Vec<String>,
    },
}

pub(crate) struct LoadedFile {
    pub batch: RecordBatch,
    pub metadata: FileMetadata,
}

/// List XLSX worksheets in workbook order, including hidden and empty sheets.
/// Chart sheets are excluded. Does not decode worksheet cells, so Excel error
/// cells in an individual sheet do not prevent listing the others. Workbook
/// metadata, styles and shared strings are still read; this is blocking I/O.
/// Returns an empty list when the workbook has no worksheets. The path must
/// identify an XLSX file under the same detection rules as [`crate::Dataset::open`].
pub fn xlsx_sheet_names(path: impl AsRef<Path>) -> Result<Vec<String>> {
    let path = path.as_ref();
    let mut file = File::open(path).map_err(|error| {
        FileError::Io(crate::IoError::new(crate::IoOperation::Open, path, error))
    })?;
    let actual = FileType::detect(path, &mut file)?;
    if actual != FileType::Xlsx {
        return Err(crate::FileError::UnexpectedFormat {
            operation: crate::FileOperation::SheetListing,
            expected: FileType::Xlsx,
            actual,
        }
        .into());
    }
    Ok(xlsx::sheet_names(file).map_err(|error| error.with_format(FileType::Xlsx))?)
}

pub(crate) fn read(
    path: &Path,
    mut file: File,
    options: &OpenOptions,
) -> Result<(FileType, LoadedFile), FileError> {
    let format = match options.format {
        Some(format) => format,
        None => FileType::detect(path, &mut file)?,
    };
    if options.sheet.is_some() && format != FileType::Xlsx {
        return Err(crate::FileError::UnexpectedFormat {
            operation: crate::FileOperation::SheetSelection,
            expected: FileType::Xlsx,
            actual: format,
        });
    }
    let loaded = match format {
        FileType::Parquet => parquet::read(file),
        FileType::Csv => delimited::read(file, path, b',', options),
        FileType::Tsv => delimited::read(file, path, b'\t', options),
        FileType::Xlsx => xlsx::read(file, options),
    };
    loaded
        .map_err(|error: error::ReadError| error.with_format(format))
        .map(|loaded| (format, loaded))
}

/// Shared table materialization for batch-oriented readers.
fn collect_batches(
    schema: &SchemaRef,
    batches: impl Iterator<Item = std::result::Result<RecordBatch, arrow::error::ArrowError>>,
) -> Result<RecordBatch, error::ReadError> {
    let mut kept = Vec::new();
    let mut rows = 0usize;
    for batch in batches {
        let batch = batch?;
        rows = rows.saturating_add(batch.num_rows());
        // Stop reading at the limit rather than concatenating an unusable table first.
        if rows > crate::row_ids::MAX_ROWS {
            return Err(crate::FileError::DatasetRows {
                actual: rows as u64,
                limit: crate::row_ids::MAX_ROWS as u64,
            }
            .into());
        }
        kept.push(batch);
    }
    if kept.len() == 1 {
        return Ok(kept.pop().expect("one collected batch"));
    }
    Ok(arrow::compute::concat_batches(schema, &kept)?)
}

/// An immutable projection shared by clipboard and file encoders.
/// It owns only the selected Arrow columns, row order and clipped ranges.
pub struct ExportData {
    pub(crate) schema: SchemaRef,
    pub(crate) columns: Vec<ArrayRef>,
    pub(crate) rows: export::ExportRows,
}

impl ExportData {
    /// Only gather a bounded chunk for non-contiguous source rows.
    fn batch_columns(&self, rows: RowSlice<'_>) -> Result<Vec<ArrayRef>, crate::InternalError> {
        if let Some(range) = rows.contiguous_range() {
            Ok(self
                .columns
                .iter()
                .map(|array| array.slice(range.start, range.len()))
                .collect())
        } else {
            let indices = arrow::array::UInt32Array::from_iter_values(rows.iter_u32());
            self.columns
                .iter()
                .map(|array| {
                    arrow::compute::take(array.as_ref(), &indices, None).map_err(Into::into)
                })
                .collect()
        }
    }
}

#[derive(Clone, Copy)]
struct WriteProgress<'a> {
    cancelled: &'a AtomicBool,
    rows_written: Option<&'a AtomicU64>,
}

impl WriteProgress<'_> {
    fn check(self) -> Result<(), ExportError> {
        if self.cancelled.load(std::sync::atomic::Ordering::Relaxed) {
            Err(ExportError::Cancelled)
        } else {
            Ok(())
        }
    }

    fn advance(self, rows: usize) {
        if let Some(written) = self.rows_written {
            written.fetch_add(rows as u64, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

fn write(
    file: &mut File,
    format: FileType,
    compression: ParquetCompression,
    data: &ExportData,
    progress: WriteProgress<'_>,
) -> Result<(), ExportError> {
    let result = match format {
        FileType::Parquet => parquet::write(file, compression, data, progress),
        FileType::Csv => delimited::write(file, b',', true, data, progress),
        FileType::Tsv => delimited::write(file, b'\t', true, data, progress),
        FileType::Xlsx => xlsx::write(file, data, progress),
    };
    result.map_err(|error: error::WriteError| error.with_format(format))
}

impl ExportData {
    /// Encode UTF-8 clipboard text. Stop between batches on cancellation, or
    /// return [`ExportError::SizeLimit`] before appending more than `limit` bytes.
    pub fn to_tsv(
        &self,
        include_header: bool,
        limit: usize,
        cancelled: &AtomicBool,
    ) -> Result<String> {
        let progress = WriteProgress {
            cancelled,
            rows_written: None,
        };
        let mut buffer = LimitedBuffer {
            bytes: Vec::new(),
            limit,
            exceeded: false,
        };
        let result = delimited::write(&mut buffer, b'\t', include_header, self, progress);
        if buffer.exceeded {
            return Err(ExportError::SizeLimit {
                limit: limit as u64,
            }
            .into());
        }
        result.map_err(|error| error.with_format(FileType::Tsv))?;
        String::from_utf8(buffer.bytes).map_err(|error| {
            crate::InternalError::Invariant(format!("Invalid UTF-8 TSV: {error}")).into()
        })
    }
}

/// An in-memory destination that refuses to grow past its limit.
struct LimitedBuffer {
    bytes: Vec<u8>,
    limit: usize,
    exceeded: bool,
}

impl std::io::Write for LimitedBuffer {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if self.bytes.len() + data.len() > self.limit {
            self.exceeded = true;
            return Err(std::io::Error::other("export exceeds its size limit"));
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
