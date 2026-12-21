//! Immutable tabular data, column schema and dataset metadata.

use std::{path::Path, sync::Arc};

use arrow::datatypes::SchemaRef;

use crate::{
    ColumnId, ColumnInfo, FileError, FileMetadata, FileType, IoError, IoOperation, OpenOptions,
    Result, column::Column, file,
};

mod filter;

/// An immutable table loaded into memory, with column caches shared by its views.
/// Each open decodes a new table, or the selected worksheet for XLSX.
/// Tables larger than [`u32::MAX`] rows fail with [`FileError::DatasetRows`].
pub struct Dataset {
    pub(crate) source: Arc<file::Source>,
    schema: SchemaRef,
    columns: Vec<Column>,
    n_rows: usize,
    format: FileType,
    metadata: FileMetadata,
}

impl Dataset {
    /// A full-data unfiltered view. Existing views remain valid independently of this handle.
    pub fn unfiltered(self: &Arc<Self>) -> Arc<crate::FilteredView> {
        crate::FilteredView::from_conditions(self.clone(), Vec::new())
    }

    /// Read nested field metadata from the schema without scanning rows.
    pub fn column_structure(&self, column: ColumnId) -> Result<Vec<crate::AnalysisField>> {
        Ok(crate::stats::analysis::structure(
            self.column(column)?.array().data_type(),
        )?)
    }

    /// Open a supported file using its format's default options.
    /// CSV/TSV and XLSX use the first record as headers; XLSX opens its first sheet.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with_options(path, &OpenOptions::default())
    }

    /// Open a file with an explicit format, header policy or XLSX sheet name.
    /// If the workbook opens but its selected sheet fails, [`FileError::Worksheet`]
    /// carries the other sheet names from the same read.
    pub fn open_with_options(path: impl AsRef<Path>, options: &OpenOptions) -> Result<Self> {
        let path = path.as_ref();
        let source_path = path
            .canonicalize()
            .map_err(|error| FileError::Io(IoError::new(IoOperation::Canonicalize, path, error)))?;
        let file = std::fs::File::open(&source_path)
            .map_err(|error| FileError::Io(IoError::new(IoOperation::Open, path, error)))?;
        let source = file::Source::capture(source_path, &file).map_err(FileError::Io)?;
        let (format, loaded) = file::read(path, file, options)?;
        Self::from_loaded(source, format, loaded)
    }

    fn from_loaded(
        source: file::Source,
        format: FileType,
        loaded: file::LoadedFile,
    ) -> Result<Self> {
        let batch = loaded.batch;
        let schema = batch.schema();

        let n_rows = batch.num_rows();
        if n_rows > crate::row_ids::MAX_ROWS {
            return Err(crate::FileError::DatasetRows {
                actual: n_rows as u64,
                limit: crate::row_ids::MAX_ROWS as u64,
            }
            .into());
        }

        let columns = (0..batch.num_columns())
            .map(|i| {
                let field = schema.field(i);
                Column::new(field.name(), batch.column(i).clone())
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(Self {
            source: Arc::new(source),
            schema,
            columns,
            n_rows,
            format,
            metadata: loaded.metadata,
        })
    }

    pub fn schema(&self) -> &SchemaRef {
        &self.schema
    }

    pub fn n_rows(&self) -> usize {
        self.n_rows
    }

    /// Canonical source path, preserving the platform's native path representation.
    pub fn path(&self) -> &Path {
        &self.source.path
    }

    pub fn format(&self) -> FileType {
        self.format
    }

    pub fn metadata(&self) -> &FileMetadata {
        &self.metadata
    }

    /// Size of the file in bytes when opened.
    pub fn file_size(&self) -> u64 {
        self.source.size
    }

    /// Metadata and capabilities of every column in schema order, read without scanning rows.
    pub fn column_infos(&self) -> Vec<ColumnInfo> {
        self.schema
            .fields()
            .iter()
            .enumerate()
            .map(|(i, field)| ColumnInfo::from_field(ColumnId::new(i as u32), field))
            .collect()
    }

    /// First column in schema order with this exact name, or `None` if absent.
    pub fn column_id(&self, name: &str) -> Option<ColumnId> {
        self.schema
            .fields()
            .iter()
            .position(|f| f.name() == name)
            .map(|i| ColumnId::new(i as u32))
    }

    pub(crate) fn column(&self, c: ColumnId) -> Result<&Column, crate::ColumnError> {
        self.columns
            .get(c.index())
            .ok_or_else(|| crate::ColumnError::NotFound {
                column: c,
                column_count: self.columns.len() as u32,
            })
    }
}

#[cfg(test)]
#[path = "dataset_fixture.rs"]
pub(crate) mod fixture;

#[cfg(test)]
mod filter_nulls_tests;
#[cfg(test)]
mod filter_spec_tests;
#[cfg(test)]
mod query_tests;
