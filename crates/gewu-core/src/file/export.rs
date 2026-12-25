//! Export an immutable view snapshot using bounded working buffers. An export
//! never changes its document and only replaces its destination after success.

use std::{
    fs, io,
    ops::Range,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use super::{ExportData, WriteProgress};
use crate::{
    ExportError, FileType, IoError, IoOperation, ParquetCompression, Result, row_ids::RowIds,
};

/// Progress and cancellation shared with the owner of a file export.
pub struct ExportProgress {
    pub total_rows: u64,
    rows_written: AtomicU64,
    cancelled: AtomicBool,
    commit: Mutex<()>,
}

impl ExportProgress {
    /// A completed row count still requires a successful final commit.
    pub fn rows_written(&self) -> u64 {
        self.rows_written.load(Ordering::Relaxed)
    }

    /// Cancellation and the final rename are serialized. Once the file has
    /// been replaced, cancellation has no effect.
    pub fn cancel(&self) {
        let _commit = self.commit.lock().unwrap();
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// A frozen display order and clipped spans into it. A range can occur more
/// than once. Only the current encoder batch needs source row addresses.
pub(crate) struct ExportRows {
    order: RowIds,
    ranges: Vec<Range<usize>>,
    len: usize,
}

impl ExportRows {
    pub(crate) fn new(order: RowIds, ranges: impl IntoIterator<Item = Range<u64>>) -> Self {
        let limit = order.len() as u64;
        let ranges: Vec<_> = ranges
            .into_iter()
            .map(|r| r.start.min(limit) as usize..r.end.min(limit) as usize)
            .filter(|r| !r.is_empty())
            .collect();
        let len = ranges.iter().map(|r| r.len()).sum();
        Self { order, ranges, len }
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub(super) fn chunks(&self, size: usize) -> impl Iterator<Item = crate::row_ids::RowSlice<'_>> {
        let rows = self.order.as_slice();
        self.ranges
            .iter()
            .flat_map(move |range| rows.window(range.start, range.end).chunks(size))
    }

    #[cfg(test)]
    pub(super) fn selected(rows: &[u32]) -> Self {
        Self::new(
            RowIds::Selected(rows.to_vec().into()),
            std::iter::once(0..rows.len() as u64),
        )
    }
}

/// A single-use file export. The writer owns the snapshot until the job ends.
pub struct Export {
    source: Arc<super::Source>,
    data: ExportData,
    progress: Arc<ExportProgress>,
}

impl Export {
    pub(crate) fn new(source: Arc<super::Source>, data: ExportData) -> Self {
        let progress = Arc::new(ExportProgress {
            total_rows: data.rows.len() as u64,
            rows_written: AtomicU64::new(0),
            cancelled: AtomicBool::new(false),
            commit: Mutex::new(()),
        });
        Self {
            source,
            data,
            progress,
        }
    }

    pub fn source_path(&self) -> &Path {
        &self.source.path
    }

    /// Keep this handle to track or cancel the background write.
    pub fn progress(&self) -> Arc<ExportProgress> {
        self.progress.clone()
    }

    /// Write the snapshot to a sibling temporary file and atomically replace
    /// the destination after flushing it. Cancellation, encoding failures and
    /// source file aliases leave the destination untouched. On Unix a replaced
    /// file keeps its permission bits and a new one follows the umask. Compression
    /// applies to Parquet. CSV, TSV and XLSX include headers and flatten nested
    /// values.
    pub fn write(
        self,
        path: impl AsRef<Path>,
        format: FileType,
        compression: ParquetCompression,
    ) -> Result<()> {
        let progress = WriteProgress {
            cancelled: &self.progress.cancelled,
            rows_written: Some(&self.progress.rows_written),
        };
        progress.check()?;
        let path = path.as_ref();
        self.source.check_destination(path)?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temporary = create_temporary(parent, path).map_err(|error| {
            ExportError::Io(IoError::new(
                IoOperation::CreateTemporaryFile,
                parent,
                error,
            ))
        })?;
        super::write(
            temporary.as_file_mut(),
            format,
            compression,
            &self.data,
            progress,
        )?;
        progress.check()?;
        temporary
            .as_file()
            .sync_all()
            .map_err(|error| ExportError::Io(IoError::new(IoOperation::Sync, path, error)))?;
        let _commit = self.progress.commit.lock().unwrap();
        progress.check()?;
        self.source.check_destination(path)?;
        commit(temporary, path)
            .map_err(|error| ExportError::Io(IoError::new(IoOperation::Commit, path, error)))?;
        Ok(())
    }
}

/// The rename publishes this file's own permissions, and `tempfile` creates files
/// only their owner can read. The mode is set on creation so that rows replacing a
/// private file are never readable by others.
#[cfg(unix)]
fn create_temporary(parent: &Path, path: &Path) -> io::Result<tempfile::NamedTempFile> {
    use std::os::unix::fs::PermissionsExt;

    let replaced = fs::metadata(path)
        .ok()
        .map(|file| fs::Permissions::from_mode(file.permissions().mode() & 0o777));
    let ordinary = fs::Permissions::from_mode(0o666);
    let temporary = temporary_builder()
        .permissions(replaced.clone().unwrap_or(ordinary))
        .tempfile_in(parent)?;
    if let Some(permissions) = replaced {
        // The umask also applied to the mode above.
        temporary.as_file().set_permissions(permissions)?;
    }
    Ok(temporary)
}

#[cfg(not(unix))]
fn create_temporary(parent: &Path, _path: &Path) -> io::Result<tempfile::NamedTempFile> {
    temporary_builder().tempfile_in(parent)
}

fn temporary_builder() -> tempfile::Builder<'static, 'static> {
    let mut builder = tempfile::Builder::new();
    builder.prefix(".gewu-export-");
    builder
}

/// Another document can still hold the old file open. On Windows std's rename
/// supports replacing it while those handles continue to refer to the old data.
fn commit(temporary: tempfile::NamedTempFile, path: &Path) -> io::Result<()> {
    // Clear Windows' temporary attribute before publishing. After keep(), we
    // own cleanup if the same-directory rename fails.
    let (_file, staged) = temporary.keep()?;
    fs::rename(&staged, path).inspect_err(|_| {
        let _ = fs::remove_file(&staged);
    })
}
