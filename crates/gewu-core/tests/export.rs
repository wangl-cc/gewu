#![cfg(feature = "parquet")]

use std::{fs, sync::Arc};

use arrow::{
    array::{
        Array, ArrayRef, Date32Array, Float64Array, Int64Array, ListArray, ListBuilder,
        RecordBatch, StringArray, StringBuilder, StructArray,
    },
    buffer::{NullBuffer, OffsetBuffer, ScalarBuffer},
    datatypes::{DataType, Field, Schema},
};
use gewu_core::{
    ColumnFilter, ColumnId, ColumnSort, Error, ExportOptions, FileType, Filter, OrderedView,
    ParquetCompression,
};
use parquet::arrow::{ArrowWriter, arrow_reader::ParquetRecordBatchReaderBuilder};
use tempfile::TempDir;

fn sample() -> (TempDir, Arc<gewu_core::Dataset>) {
    let directory = tempfile::tempdir().unwrap();
    let schema = Arc::new(Schema::new(vec![
        Field::new("id", DataType::Int64, false),
        Field::new("text,\"name", DataType::Utf8, true),
        Field::new("value", DataType::Float64, true),
        Field::new("date", DataType::Date32, true),
    ]));
    let arrays: Vec<ArrayRef> = vec![
        Arc::new(Int64Array::from(vec![3, 1, 4, 2, 9_007_199_254_740_993])),
        Arc::new(StringArray::from(vec![
            Some("a,\"雪\"\nline"),
            Some("omit"),
            Some(""),
            Some("tab\tcell\rtail"),
            None,
        ])),
        Arc::new(Float64Array::from(vec![
            Some(1.2345678901234567),
            Some(1.0),
            None,
            Some(-0.0),
            Some(f64::MIN_POSITIVE),
        ])),
        Arc::new(Date32Array::from(vec![
            Some(0),
            None,
            Some(1),
            Some(2),
            Some(-1),
        ])),
    ];
    let batch = RecordBatch::try_new(schema, arrays).unwrap();
    let path = directory.path().join("source.parquet");
    let mut writer =
        ArrowWriter::try_new(fs::File::create(&path).unwrap(), batch.schema(), None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    (
        directory,
        Arc::new(gewu_core::Dataset::open(&path).unwrap()),
    )
}

fn document_from_batch(batch: &RecordBatch) -> (TempDir, Arc<OrderedView>) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("nested.parquet");
    let mut writer =
        ArrowWriter::try_new(fs::File::create(&path).unwrap(), batch.schema(), None).unwrap();
    writer.write(batch).unwrap();
    writer.close().unwrap();
    (
        directory,
        Arc::new(gewu_core::Dataset::open(&path).unwrap())
            .unfiltered()
            .unsorted(),
    )
}

fn nested_sample() -> RecordBatch {
    let mut tags = ListBuilder::new(StringBuilder::new());
    tags.values().append_value("a,\"雪\"\t\n\\tail");
    tags.values().append_null();
    tags.values().append_value("");
    tags.append(true);
    tags.append(true);
    tags.append(false);
    tags.values().append_value("filtered out");
    tags.append(true);
    let tags = Arc::new(tags.finish());
    let profile = Arc::new(StructArray::new(
        vec![
            Field::new("na\"me\n", DataType::Utf8, true),
            Field::new("number", DataType::Int64, true),
            Field::new("tags", tags.data_type().clone(), true),
        ]
        .into(),
        vec![
            Arc::new(StringArray::from(vec![
                Some("Alice\r\n雪"),
                Some(""),
                None,
                Some("omit"),
            ])),
            Arc::new(Int64Array::from(vec![
                Some(9_007_199_254_740_993),
                None,
                None,
                Some(9),
            ])),
            tags.clone(),
        ],
        Some(NullBuffer::from(vec![true, true, false, true])),
    ));
    let items = Arc::new(ListArray::new(
        Arc::new(Field::new("item", profile.data_type().clone(), true)),
        OffsetBuffer::new(ScalarBuffer::from(vec![0, 1, 2, 3, 4])),
        profile.clone(),
        None,
    ));
    RecordBatch::try_from_iter(vec![
        (
            "id",
            Arc::new(Int64Array::from(vec![3, 1, 2, 9])) as ArrayRef,
        ),
        ("tags", tags as ArrayRef),
        ("profile", profile as ArrayRef),
        ("items", items as ArrayRef),
    ])
    .unwrap()
}

#[test]
fn flat_formats_reject_nested_columns_but_parquet_preserves_native_values() {
    let batch = nested_sample();
    let (directory, doc) = document_from_batch(&batch);
    let (c0, c1, c2, c3) = (
        ColumnId::from_raw(0),
        ColumnId::from_raw(1),
        ColumnId::from_raw(2),
        ColumnId::from_raw(3),
    );
    for format in [FileType::Csv, FileType::Tsv, FileType::Xlsx]
        .into_iter()
        .filter(|format| format.is_enabled())
    {
        // Nested columns are checked when writing, where options decide.
        let destination = directory.path().join(format!("rejected.{format}"));
        let result = doc.export(&[c0, c2], format).unwrap().write(&destination);
        assert!(matches!(
            result,
            Err(Error::Export(gewu_core::ExportError::NestedColumns {
                columns,
                ..
            })) if columns == [c2]
        ));
        assert!(!destination.exists());
        assert!(
            doc.export(&[c0], format)
                .unwrap()
                .write(&destination)
                .is_ok()
        );
    }
    let path = directory.path().join("native.parquet");
    doc.export(&[c0, c1, c2, c3], FileType::Parquet)
        .unwrap()
        .write(&path)
        .unwrap();
    let result = ParquetRecordBatchReaderBuilder::try_new(fs::File::open(path).unwrap())
        .unwrap()
        .build()
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    assert_eq!(result, batch);
}

fn filtered(doc: &Arc<gewu_core::Dataset>) -> Arc<OrderedView> {
    let c0 = ColumnId::from_raw(0);
    doc.filter(&[ColumnFilter {
        column: c0,
        filter: Filter::range(Some("2".into()), None, false),
    }])
    .unwrap()
    .sort(&[ColumnSort {
        column: c0,
        descending: true,
    }])
    .unwrap()
}

#[cfg(feature = "csv")]
#[test]
fn delimited_export_uses_snapshot_row_order_column_order_and_exact_values() {
    let (directory, doc) = sample();
    let doc = filtered(&doc);
    let (c0, c1, c2, c3) = (
        ColumnId::from_raw(0),
        ColumnId::from_raw(1),
        ColumnId::from_raw(2),
        ColumnId::from_raw(3),
    );
    for (format, expected) in [
        (
            FileType::Csv,
            concat!(
                "\"text,\"\"name\",id,value,date\r\n",
                ",9007199254740993,2.2250738585072014e-308,1969-12-31\r\n",
                ",4,,1970-01-02\r\n",
                "\"a,\"\"雪\"\"\nline\",3,1.2345678901234567,1970-01-01\r\n",
                "\"tab\tcell\rtail\",2,-0.0,1970-01-03\r\n",
            ),
        ),
        (
            FileType::Tsv,
            concat!(
                "\"text,\"\"name\"\tid\tvalue\tdate\r\n",
                "\t9007199254740993\t2.2250738585072014e-308\t1969-12-31\r\n",
                "\t4\t\t1970-01-02\r\n",
                "\"a,\"\"雪\"\"\nline\"\t3\t1.2345678901234567\t1970-01-01\r\n",
                "\"tab\tcell\rtail\"\t2\t-0.0\t1970-01-03\r\n",
            ),
        ),
    ] {
        let path = directory.path().join(format!("result.{format:?}"));
        let export = doc.export(&[c1, c0, c2, c3], format).unwrap();
        export.write(&path).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), expected);
        assert_eq!(export.progress().rows_written, 4);
        assert_eq!(export.progress().total_rows, 4);
    }
}

#[test]
fn parquet_roundtrip_preserves_types_nulls_and_captured_view() {
    let (directory, dataset) = sample();
    let doc = filtered(&dataset);
    let (c0, c1, c2, c3) = (
        ColumnId::from_raw(0),
        ColumnId::from_raw(1),
        ColumnId::from_raw(2),
        ColumnId::from_raw(3),
    );
    let export = doc.export(&[c1, c0, c2, c3], FileType::Parquet).unwrap();
    // Query changes in the source do not alter the snapshot.
    let _other = dataset.filter(&[]).unwrap();
    let path = directory.path().join("result.parquet");
    export.write(&path).unwrap();
    let builder = ParquetRecordBatchReaderBuilder::try_new(fs::File::open(&path).unwrap()).unwrap();
    assert!(
        builder
            .metadata()
            .row_groups()
            .iter()
            .flat_map(|group| group.columns())
            .all(|column| { matches!(column.compression(), parquet::basic::Compression::ZSTD(_)) })
    );
    let mut reader = builder.build().unwrap();
    let batch = reader.next().unwrap().unwrap();
    assert_eq!(batch.num_rows(), 4);
    assert_eq!(
        batch.schema().as_ref(),
        &dataset.schema().project(&[1, 0, 2, 3]).unwrap()
    );
    let ids = batch
        .column(1)
        .as_any()
        .downcast_ref::<Int64Array>()
        .unwrap();
    assert_eq!(ids.values().as_ref(), &[9_007_199_254_740_993, 4, 3, 2]);
    let strings = batch
        .column(0)
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert!(strings.is_null(0));
    assert_eq!(strings.value(1), "");
    assert_eq!(strings.value(2), "a,\"雪\"\nline");
    let floats = batch
        .column(2)
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();
    assert_eq!(floats.value(0).to_bits(), f64::MIN_POSITIVE.to_bits());
    assert!(floats.is_null(1));
    assert_eq!(floats.value(2).to_bits(), 1.2345678901234567f64.to_bits());
    assert_eq!(floats.value(3).to_bits(), (-0.0f64).to_bits());
    let dates = batch
        .column(3)
        .as_any()
        .downcast_ref::<Date32Array>()
        .unwrap();
    assert_eq!(dates.values().as_ref(), &[-1, 1, 0, 2]);
    assert!(reader.next().is_none());
}

#[test]
fn parquet_export_honors_explicit_compression() {
    let (directory, doc) = sample();
    let doc = doc.unfiltered().unsorted();
    let (c0, c1) = (ColumnId::from_raw(0), ColumnId::from_raw(1));
    let path = directory.path().join("snappy.parquet");
    doc.export(&[c0, c1], FileType::Parquet)
        .unwrap()
        .write_with_options(&path, &ExportOptions {
            parquet_compression: ParquetCompression::Snappy,
            ..ExportOptions::default()
        })
        .unwrap();
    let reopened = gewu_core::Dataset::open(path)
        .map(std::sync::Arc::new)
        .unwrap();
    let gewu_core::FileMetadata::Parquet { compression, .. } = reopened.metadata() else {
        panic!("expected Parquet metadata");
    };
    assert_eq!(compression, &["SNAPPY"]);
    let reopened = reopened.unfiltered().unsorted();
    for column in [c0, c1] {
        assert_eq!(
            reopened
                .format_column(column, gewu_core::ViewRow(0), 5)
                .unwrap(),
            doc.format_column(column, gewu_core::ViewRow(0), 5).unwrap()
        );
    }
}

#[test]
fn empty_results_keep_headers_and_parquet_schema() {
    let (directory, doc) = sample();
    let c0 = ColumnId::from_raw(0);
    let doc = doc
        .filter(&[ColumnFilter {
            column: c0,
            filter: Filter::exact(vec!["-1".into()], false, false),
        }])
        .unwrap()
        .unsorted();
    for format in [FileType::Csv, FileType::Tsv, FileType::Parquet]
        .into_iter()
        .filter(|format| format.is_enabled())
    {
        let path = directory.path().join(format!("empty.{format:?}"));
        doc.export(&[c0], format).unwrap().write(&path).unwrap();
        if format == FileType::Parquet {
            let reader =
                ParquetRecordBatchReaderBuilder::try_new(fs::File::open(path).unwrap()).unwrap();
            assert_eq!(reader.metadata().file_metadata().num_rows(), 0);
            assert_eq!(reader.schema().field(0).data_type(), &DataType::Int64);
        } else {
            assert_eq!(fs::read_to_string(path).unwrap(), "id\r\n");
        }
    }
}

#[cfg(feature = "csv")]
#[test]
fn old_views_remain_exportable_and_invalid_columns_are_rejected() {
    let (_directory, doc) = sample();
    let c0 = ColumnId::from_raw(0);
    let c99 = ColumnId::from_raw(99);
    let old = doc.unfiltered().unsorted();
    let doc = filtered(&doc);
    assert_eq!(
        old.export(&[c0], FileType::Csv)
            .unwrap()
            .progress()
            .total_rows,
        5
    );
    assert_eq!(
        doc.export(&[c0], FileType::Csv)
            .unwrap()
            .progress()
            .total_rows,
        4
    );
    for columns in [vec![], vec![c0, c0], vec![c99]] {
        assert!(matches!(
            doc.export(&columns, FileType::Csv),
            Err(Error::Column(_) | Error::Export(_))
        ));
    }
}

#[cfg(feature = "csv")]
#[test]
fn cancellation_and_failures_preserve_existing_destination_and_remove_temporary_files() {
    let (directory, doc) = sample();
    let doc = doc.unfiltered().unsorted();
    let c0 = ColumnId::from_raw(0);
    let path = directory.path().join("existing.csv");
    fs::write(&path, "keep me").unwrap();
    let export = doc.export(&[c0], FileType::Csv).unwrap();
    export.cancel();
    assert!(matches!(
        export.write(&path),
        Err(Error::Export(gewu_core::ExportError::Cancelled))
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "keep me");
    assert!(matches!(
        export.write(&path),
        Err(Error::Column(_) | Error::Export(_))
    ));
    // A rename failure also discards the complete temporary output.
    let target_directory = directory.path().join("directory.csv");
    fs::create_dir(&target_directory).unwrap();
    let export = doc.export(&[c0], FileType::Csv).unwrap();
    assert!(matches!(
        export.write(&target_directory),
        Err(Error::Export(gewu_core::ExportError::Io(_)))
    ));
    assert!(target_directory.is_dir());
    assert!(fs::read_dir(directory.path()).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".gewu-export-")
    }));
    // Successful export can replace a destination once, after all rows exist.
    let export = doc.export(&[c0], FileType::Csv).unwrap();
    export.write(&path).unwrap();
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .starts_with("id\r\n3\r\n1\r\n")
    );
    assert!(matches!(
        export.write(&path),
        Err(Error::Column(_) | Error::Export(_))
    ));
}

#[cfg(feature = "csv")]
#[test]
fn formatting_failure_does_not_publish_a_partial_file() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("dates.parquet");
    let batch = RecordBatch::try_from_iter(vec![(
        "date",
        Arc::new(Date32Array::from(vec![0, i32::MAX])) as ArrayRef,
    )])
    .unwrap();
    let mut writer =
        ArrowWriter::try_new(fs::File::create(&source).unwrap(), batch.schema(), None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    let doc = gewu_core::Dataset::open(source)
        .map(|dataset| std::sync::Arc::new(dataset).unfiltered().unsorted())
        .unwrap();
    let destination = directory.path().join("result.csv");
    fs::write(&destination, "existing data").unwrap();
    let export = doc.export(&[ColumnId::from_raw(0)], FileType::Csv).unwrap();
    assert!(matches!(
        export.write(&destination),
        Err(Error::Export(gewu_core::ExportError::Encode {
            format: FileType::Csv,
            ..
        }))
    ));
    assert_eq!(fs::read_to_string(destination).unwrap(), "existing data");
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 2);
}

#[cfg(any(unix, windows))]
#[test]
fn export_protects_the_opened_file_after_rename_and_path_reuse() {
    let (directory, dataset) = sample();
    let source = dataset.path().to_owned();
    let original = fs::read(&source).unwrap();
    let moved = directory.path().join("moved.parquet");
    let view = dataset.unfiltered().unsorted();
    let export = || {
        view.export(&[ColumnId::from_raw(0)], FileType::Parquet)
            .unwrap()
    };
    let before = export();
    fs::rename(&source, &moved).unwrap();
    assert!(matches!(
        before.write(&moved),
        Err(Error::Export(
            gewu_core::ExportError::SourceIsDestination { .. }
        ))
    ));
    fs::write(&source, b"replacement").unwrap();
    let after = export();
    drop(view);
    drop(dataset);
    assert!(matches!(
        after.write(&moved),
        Err(Error::Export(
            gewu_core::ExportError::SourceIsDestination { .. }
        ))
    ));
    assert_eq!(fs::read(moved).unwrap(), original);
    assert_eq!(fs::read(source).unwrap(), b"replacement");
}

#[test]
fn source_file_and_aliases_cannot_be_overwritten() {
    let (directory, doc) = sample();
    let doc = doc.unfiltered().unsorted();
    let c0 = ColumnId::from_raw(0);
    let source = directory.path().join("source.parquet");
    let original = fs::read(&source).unwrap();
    let paths = [
        source.clone(),
        directory.path().join(".").join("source.parquet"),
        #[cfg(any(unix, windows))]
        {
            let link = directory.path().join("别名 hard-link.parquet");
            fs::hard_link(&source, &link).unwrap();
            link
        },
        #[cfg(unix)]
        {
            let link = directory.path().join("link.parquet");
            std::os::unix::fs::symlink(&source, &link).unwrap();
            link
        },
    ];
    for path in paths {
        let export = doc.export(&[c0], FileType::Parquet).unwrap();
        assert!(matches!(
            export.write(path),
            Err(Error::Export(
                gewu_core::ExportError::SourceIsDestination { .. }
            ))
        ));
    }
    assert_eq!(fs::read(source).unwrap(), original);
}

#[cfg(feature = "csv")]
#[test]
fn nested_columns_can_be_written_as_their_display_text() {
    let batch = nested_sample();
    let (directory, doc) = document_from_batch(&batch);
    let (c0, c1) = (ColumnId::from_raw(0), ColumnId::from_raw(1));
    let options = ExportOptions {
        nested_as_text: true,
        ..ExportOptions::default()
    };
    let display = doc.format_column(c1, gewu_core::ViewRow(0), 4).unwrap();
    let text = doc
        .export(&[c0, c1], FileType::Tsv)
        .unwrap()
        .write_to_memory(&options, 1 << 20)
        .unwrap();
    let text = String::from_utf8(text).unwrap();
    // The nested column carries the same text the table shows.
    let first = display.cell(0).unwrap();
    assert!(text.contains(&first.replace('"', "\"\"")) || text.contains(first));
    let path = directory.path().join("nested.csv");
    doc.export(&[c0, c1], FileType::Csv)
        .unwrap()
        .write_with_options(&path, &options)
        .unwrap();
    assert!(fs::read_to_string(&path).unwrap().lines().count() > 1);
}

#[cfg(feature = "csv")]
#[test]
#[expect(
    clippy::single_range_in_vec_init,
    reason = "export_rows takes a list of ranges"
)]
fn memory_exports_take_display_row_ranges_and_respect_their_limit() {
    let (_directory, doc) = sample();
    let ordered = doc
        .unfiltered()
        .sort(&[ColumnSort {
            column: ColumnId::from_raw(0),
            descending: false,
        }])
        .unwrap();
    let id = ColumnId::from_raw(0);
    let text = ordered
        .export_rows(&[0..2, 4..9], &[id], FileType::Tsv)
        .unwrap()
        .write_to_memory(&ExportOptions::default(), 1024)
        .unwrap();
    assert_eq!(
        String::from_utf8(text).unwrap(),
        "id\r\n1\r\n2\r\n9007199254740993\r\n"
    );
    let repeated = ordered
        .export_rows(&[3..5, 0..2, 1..2, 0..0, 6..u64::MAX], &[id], FileType::Tsv)
        .unwrap();
    assert_eq!(repeated.progress().total_rows, 5);
    let text = repeated
        .write_to_memory(&ExportOptions::default(), 1024)
        .unwrap();
    assert_eq!(text, b"id\r\n4\r\n9007199254740993\r\n1\r\n2\r\n2\r\n");
    assert_eq!(repeated.progress().rows_written, 5);
    let headless = ordered
        .export_rows(&[1..2], &[id], FileType::Tsv)
        .unwrap()
        .write_to_memory(
            &ExportOptions {
                include_header: false,
                ..ExportOptions::default()
            },
            1024,
        )
        .unwrap();
    assert_eq!(headless, b"2\r\n");
    let result = ordered
        .export_rows(&[0..5], &[id], FileType::Tsv)
        .unwrap()
        .write_to_memory(&ExportOptions::default(), 8);
    assert!(matches!(
        result,
        Err(Error::Export(gewu_core::ExportError::SizeLimit {
            limit: 8
        }))
    ));
    assert!(
        ordered
            .export(&[id], FileType::Parquet)
            .unwrap()
            .write_to_memory(&ExportOptions::default(), 1024)
            .is_err()
    );
}

#[cfg(feature = "xlsx")]
#[test]
fn xlsx_cell_types_follow_logical_values_across_parquet_encodings() {
    use arrow::{
        array::{DictionaryArray, Int32Array},
        datatypes::Int32Type,
    };
    use calamine::{Data, Reader, Xlsx};

    let encoded = |values: ArrayRef| -> ArrayRef {
        let keys = Int32Array::from(vec![Some(1), None, Some(0), Some(2)]);
        Arc::new(DictionaryArray::<Int32Type>::try_new(keys, values).unwrap())
    };
    let batch = RecordBatch::try_from_iter(vec![
        (
            "integer",
            Arc::new(Int64Array::from(vec![
                Some(17),
                None,
                Some(32),
                Some(i64::MAX),
            ])) as ArrayRef,
        ),
        (
            "dict_i",
            encoded(Arc::new(Int64Array::from(vec![32, 17, i64::MAX]))),
        ),
        (
            "float",
            Arc::new(Float64Array::from(vec![
                Some(1.25),
                None,
                Some(2.5),
                Some(f64::INFINITY),
            ])) as ArrayRef,
        ),
        (
            "dict_f",
            encoded(Arc::new(Float64Array::from(vec![2.5, 1.25, f64::INFINITY]))),
        ),
    ])
    .unwrap();
    let (dir, view) = document_from_batch(&batch);
    let path = dir.path().join("values.xlsx");
    view.export(&[0, 1, 2, 3].map(ColumnId::from_raw), FileType::Xlsx)
        .unwrap()
        .write(&path)
        .unwrap();
    let mut workbook = Xlsx::new(fs::File::open(path).unwrap()).unwrap();
    let sheet = workbook.worksheet_range_at(0).unwrap().unwrap();
    for (i, (integer, float)) in [
        (Data::Float(17.), Data::Float(1.25)),
        (Data::Empty, Data::Empty),
        (Data::Float(32.), Data::Float(2.5)),
        (
            Data::String(i64::MAX.to_string()),
            Data::String("inf".into()),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        for column in [0, 1] {
            assert_eq!(sheet.get((i + 1, column)), Some(&integer));
            assert_eq!(sheet.get((i + 1, column + 2)), Some(&float));
        }
    }
}
