//! Parquet-specific decoding, metadata and encoding.

use std::{collections::BTreeSet, fs::File, sync::Arc};

use arrow::{
    array::RecordBatch,
    datatypes::{DataType, FieldRef, Schema},
};
use parquet::{
    arrow::{
        ArrowWriter,
        arrow_reader::{ArrowReaderMetadata, ArrowReaderOptions, ParquetRecordBatchReaderBuilder},
    },
    basic::Compression,
    file::properties::WriterProperties,
};

use super::{
    CHUNK_ROWS, ExportData, LoadedFile, WriteProgress, collect_batches,
    error::{ReadError, WriteError},
};
use crate::{FileMetadata, ParquetCompression, Result};

// Parquet stores booleans as bits. Its Arrow reader cannot rebuild a boolean
// dictionary from that physical type. Request the native bitmap for these leaves
// while preserving other Arrow hints (notably time zones) and field metadata.
fn read_field(field: &FieldRef) -> FieldRef {
    use DataType::*;
    let ty = match field.data_type() {
        Dictionary(_, value) if **value == Boolean => Boolean,
        Struct(fields) => Struct(fields.iter().map(read_field).collect()),
        List(child) => List(read_field(child)),
        LargeList(child) => LargeList(read_field(child)),
        ListView(child) => ListView(read_field(child)),
        LargeListView(child) => LargeListView(read_field(child)),
        FixedSizeList(child, size) => FixedSizeList(read_field(child), *size),
        Map(child, sorted) => Map(read_field(child), *sorted),
        _ => return field.clone(),
    };
    Arc::new(field.as_ref().clone().with_data_type(ty))
}

fn reader_metadata(file: &File) -> Result<ArrowReaderMetadata, ReadError> {
    let reader = ArrowReaderMetadata::load(file, ArrowReaderOptions::new())?;
    let schema = reader.schema();
    let fields = schema.fields.iter().map(read_field).collect();
    if fields == schema.fields {
        return Ok(reader);
    }
    let schema = Schema {
        fields,
        metadata: schema.metadata.clone(),
    };
    let options = ArrowReaderOptions::new().with_schema(Arc::new(schema));
    Ok(ArrowReaderMetadata::try_new(
        reader.metadata().clone(),
        options,
    )?)
}

pub(super) fn read(file: File) -> Result<LoadedFile, ReadError> {
    let reader = reader_metadata(&file)?;
    let builder = ParquetRecordBatchReaderBuilder::new_with_metadata(file, reader);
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
        writer.write(&RecordBatch::try_new(
            data.schema.clone(),
            data.batch_columns(chunk)?,
        )?)?;
        progress.advance(chunk.len());
    }
    progress.check()?;
    writer.close()?;
    Ok(())
}
