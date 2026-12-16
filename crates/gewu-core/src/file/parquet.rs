//! Parquet-specific decoding, metadata and encoding.

use std::{collections::BTreeSet, fs::File};

use parquet::{
    arrow::{arrow_reader::ParquetRecordBatchReaderBuilder, ArrowWriter},
    basic::Compression,
    file::properties::WriterProperties,
};

use super::{
    collect_batches,
    error::{ReadError, WriteError},
    ExportData, LoadedFile, WriteProgress, CHUNK_ROWS,
};
use crate::{FileMetadata, ParquetCompression, Result};

pub(super) fn read(file: File) -> Result<LoadedFile, ReadError> {
    let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
    let meta = builder.metadata();
    let compression: BTreeSet<String> = meta
        .row_groups()
        .iter()
        .flat_map(|rg| rg.columns())
        .map(|c| {
            let s = c.compression().to_string();
            s.split('(').next().unwrap_or(&s).to_owned()
        })
        .collect();
    let metadata = FileMetadata::Parquet {
        row_groups: meta.num_row_groups() as u32,
        compression: compression.into_iter().collect(),
        created_by: meta.file_metadata().created_by().map(str::to_owned),
        key_values: meta
            .file_metadata()
            .key_value_metadata()
            .into_iter()
            .flatten()
            .filter(|kv| kv.key != "ARROW:schema")
            .map(|kv| (kv.key.clone(), kv.value.clone().unwrap_or_default()))
            .collect(),
    };
    let batch_size = usize::try_from(meta.file_metadata().num_rows())
        .unwrap_or(usize::MAX)
        .max(1);
    let schema = builder.schema().clone();
    let reader = builder.with_batch_size(batch_size).build()?;
    Ok(LoadedFile {
        batch: collect_batches(&schema, reader)?,
        metadata,
    })
}

pub(super) fn write(
    file: &mut File,
    compression: ParquetCompression,
    data: ExportData<'_>,
    progress: WriteProgress<'_>,
) -> Result<(), WriteError> {
    let properties = WriterProperties::builder()
        .set_compression(match compression {
            ParquetCompression::Zstd => Compression::ZSTD(Default::default()),
            ParquetCompression::Snappy => Compression::SNAPPY,
            ParquetCompression::Gzip => Compression::GZIP(Default::default()),
            ParquetCompression::Brotli => Compression::BROTLI(Default::default()),
            ParquetCompression::Lz4 => Compression::LZ4_RAW,
            ParquetCompression::Uncompressed => Compression::UNCOMPRESSED,
        })
        .set_max_row_group_row_count(Some(64 * 1024))
        .set_max_row_group_bytes(Some(16 * 1024 * 1024))
        .build();
    let mut writer = ArrowWriter::try_new(file, data.schema.clone(), Some(properties))?;
    for chunk in data.rows.chunks(CHUNK_ROWS) {
        progress.check()?;
        writer.write(&data.batch(chunk)?)?;
        progress.advance(chunk.len());
    }
    progress.check()?;
    writer.close()?;
    Ok(())
}
