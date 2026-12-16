use std::fs;

use gewu_core::{Error, FileType, OpenOptions};

#[test]
fn feature_availability_matches_open_errors() {
    let directory = tempfile::tempdir().unwrap();
    for (format, extension, enabled) in [
        (FileType::Parquet, "parquet", cfg!(feature = "parquet")),
        (FileType::Csv, "csv", cfg!(feature = "csv")),
        (FileType::Tsv, "tsv", cfg!(feature = "csv")),
        (FileType::Xlsx, "xlsx", cfg!(feature = "xlsx")),
    ] {
        assert_eq!(format.is_enabled(), enabled);
        if !enabled {
            let path = directory.path().join(format!("disabled.{extension}"));
            fs::write(&path, []).unwrap();
            assert!(matches!(
                gewu_core::Dataset::open(&path).map(std::sync::Arc::new),
                Err(Error::File(gewu_core::FileError::FormatDisabled { .. }))
            ));
            if format == FileType::Xlsx {
                assert!(matches!(
                    gewu_core::xlsx_sheet_names(&path),
                    Err(Error::File(gewu_core::FileError::FormatDisabled { .. }))
                ));
            }
            assert!(matches!(
                gewu_core::Dataset::open_with_options(&path, &OpenOptions {
                    format: Some(format),
                    ..Default::default()
                })
                .map(std::sync::Arc::new),
                Err(Error::File(gewu_core::FileError::FormatDisabled { .. }))
            ));
        }
    }
}

#[cfg(any(feature = "csv", feature = "xlsx", feature = "parquet"))]
fn assert_disabled_exports(doc: &std::sync::Arc<gewu_core::Dataset>) {
    for format in [
        FileType::Parquet,
        FileType::Csv,
        FileType::Tsv,
        FileType::Xlsx,
    ] {
        if !format.is_enabled() {
            assert!(matches!(
                doc.unfiltered()
                    .unsorted()
                    .export(&[gewu_core::ColumnId::from_raw(0)], format),
                Err(Error::File(gewu_core::FileError::FormatDisabled { .. }))
            ));
        }
    }
}

#[cfg(feature = "parquet")]
mod parquet {
    use std::sync::Arc;

    use ::parquet::arrow::ArrowWriter;
    use arrow::array::{ArrayRef, Int32Array, RecordBatch};
    use gewu_core::{ColumnId, Dataset, FileType, Filter, ViewRow};

    fn open_batch(batch: &RecordBatch, suffix: &str) -> Arc<Dataset> {
        let file = tempfile::Builder::new().suffix(suffix).tempfile().unwrap();
        let mut writer =
            ArrowWriter::try_new(file.reopen().unwrap(), batch.schema(), None).unwrap();
        writer.write(batch).unwrap();
        writer.close().unwrap();
        Arc::new(Dataset::open(file.path()).unwrap())
    }

    #[test]
    fn detects_extensionless_parquet_and_preserves_row_order() {
        let values: ArrayRef = Arc::new(Int32Array::from_iter_values(0..140_000));
        let batch = RecordBatch::try_from_iter([("id", values)]).unwrap();
        let dataset = open_batch(&batch, "");
        assert_eq!(dataset.format(), FileType::Parquet);
        super::assert_disabled_exports(&dataset);
        assert_eq!(dataset.n_rows(), 140_000);
        let id = dataset.column_id("id").unwrap();
        let view = dataset.unfiltered().unsorted();
        let rows = view.format_column(id, ViewRow(139_998), 2).unwrap();
        assert_eq!(rows.cell(0), Some("139998"));
        assert_eq!(rows.cell(1), Some("139999"));
    }

    #[test]
    fn reads_dictionary_booleans_including_nested_fields_without_losing_other_arrow_types() {
        use arrow::{
            array::{Array, BooleanArray, DictionaryArray, StructArray, TimestampMillisecondArray},
            datatypes::{DataType, Field, Int32Type},
        };
        let flags: ArrayRef = Arc::new(DictionaryArray::<Int32Type>::new(
            Int32Array::from(vec![Some(1), None, Some(0)]),
            Arc::new(BooleanArray::from(vec![false, true])),
        ));
        let nested = StructArray::from(vec![(
            Arc::new(Field::new("flag", flags.data_type().clone(), true)),
            flags.clone(),
        )]);
        let times: ArrayRef = Arc::new(
            TimestampMillisecondArray::from(vec![0, 1, 2]).with_timezone("America/New_York"),
        );
        let batch = RecordBatch::try_from_iter([
            ("flag", flags),
            ("nested", Arc::new(nested) as ArrayRef),
            ("time", times.clone()),
        ])
        .unwrap();
        let dataset = open_batch(&batch, ".parquet");
        assert_eq!(dataset.schema().field(2).data_type(), times.data_type());
        let DataType::Struct(fields) = dataset.schema().field(1).data_type() else {
            panic!()
        };
        assert_eq!(fields[0].data_type(), &DataType::Boolean);
        let view = dataset.unfiltered().unsorted();
        let column = view
            .format_column(dataset.column_id("flag").unwrap(), ViewRow(0), 3)
            .unwrap();
        assert_eq!(column.cell(0), Some("true"));
        assert_eq!(column.cell(1), None);
        assert_eq!(column.cell(2), Some("false"));
    }

    #[test]
    fn parquet_schema_nullability_is_independent_of_cell_values() {
        use arrow::{
            array::NullArray,
            datatypes::{DataType, Field, Schema},
        };

        let schema = Arc::new(Schema::new(vec![
            Field::new("optional", DataType::Int32, true),
            Field::new("missing", DataType::Null, true),
            Field::new("required", DataType::Int32, false),
        ]));
        let batch = RecordBatch::try_new(schema, vec![
            Arc::new(Int32Array::from(vec![42])),
            Arc::new(NullArray::new(1)),
            Arc::new(Int32Array::from(vec![42])),
        ])
        .unwrap();
        let dataset = open_batch(&batch, ".parquet");
        let columns = dataset.column_infos();
        assert!(columns[0].nullable);
        assert!(!columns[2].nullable);
        let rows = dataset.unfiltered();
        assert_eq!(rows.count_nulls(ColumnId::from_raw(0)).unwrap(), 0);
        let missing = ColumnId::from_raw(1);
        let choices = rows.filter_choices(missing).unwrap();
        assert!(choices.values.is_none());
        assert_eq!(choices.null_count, 1);
        let view = rows.unsorted();
        assert_eq!(
            view.format_column(missing, ViewRow(0), 1).unwrap().cell(0),
            None
        );
        assert_eq!(
            view.exact_filter_for_cell(missing, ViewRow(0))
                .unwrap()
                .unwrap()
                .filter,
            Filter::OnlyNulls
        );
    }
}

#[cfg(feature = "csv")]
mod delimited {
    use arrow::datatypes::DataType;
    use gewu_core::{ColumnFilter, ColumnId, ColumnSort, FileMetadata, Filter};

    use super::*;

    #[test]
    fn parquet_like_headers_do_not_override_text_extensions() {
        let directory = tempfile::tempdir().unwrap();
        for (extension, delimiter) in [("CSV", ','), ("tsv", '\t')] {
            let path = directory.path().join(format!("source.{extension}"));
            fs::write(&path, format!("PAR1_id{delimiter}label\n1{delimiter}ok\n")).unwrap();
            let doc = gewu_core::Dataset::open(path)
                .map(std::sync::Arc::new)
                .unwrap();
            assert_eq!(doc.n_rows(), 1);
            assert_eq!(doc.column_id("PAR1_id"), Some(ColumnId::from_raw(0)));
        }
    }

    #[test]
    fn mixed_fractional_values_do_not_round_large_integer_literals() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("mixed.csv");
        fs::write(&path, "id,ordinary\n9007199254740993,42\n1.5,2.5\n").unwrap();
        let doc = gewu_core::Dataset::open(path)
            .map(std::sync::Arc::new)
            .unwrap();
        assert_eq!(doc.schema().field(0).data_type(), &DataType::Utf8);
        assert_eq!(doc.schema().field(1).data_type(), &DataType::Float64);
        let segment = doc
            .unfiltered()
            .unsorted()
            .format_column(ColumnId::from_raw(0), gewu_core::ViewRow(0), 2)
            .unwrap();
        assert_eq!([segment.cell(0), segment.cell(1)], [
            Some("9007199254740993"),
            Some("1.5")
        ]);
    }

    #[test]
    fn reads_quoted_multiline_unicode_and_infers_types_without_headers() {
        let directory = tempfile::tempdir().unwrap();
        for (extension, delimiter, format) in
            [("csv", ',', FileType::Csv), ("tsv", '\t', FileType::Tsv)]
        {
            let path = directory.path().join(format!("source.{extension}"));
            let text = format!(
                "7{delimiter}true{delimiter}1.25{delimiter}\"雪{delimiter}\"\"quoted\"\"\nline\"\n8{delimiter}false{delimiter}{delimiter}plain\n"
            );
            fs::write(&path, text).unwrap();
            let doc = gewu_core::Dataset::open_with_options(&path, &OpenOptions {
                has_header: false,
                ..Default::default()
            })
            .map(std::sync::Arc::new)
            .unwrap();
            assert_eq!(doc.format(), format);
            assert_eq!(doc.metadata(), &FileMetadata::Delimited);
            assert_eq!(doc.n_rows(), 2);
            assert_eq!(doc.schema().field(0).data_type(), &DataType::Int64);
            assert_eq!(doc.schema().field(1).data_type(), &DataType::Boolean);
            assert_eq!(doc.schema().field(2).data_type(), &DataType::Float64);
            let view = doc.unfiltered().unsorted();
            let rows: Vec<_> = (0..4)
                .map(|c| {
                    view.format_column(ColumnId::from_raw(c), gewu_core::ViewRow(0), 2)
                        .unwrap()
                })
                .collect();
            assert_eq!(rows[0].cell(0), Some("7"));
            assert_eq!(rows[1].cell(0), Some("true"));
            assert_eq!(rows[2].cell(0), Some("1.25"));
            assert_eq!(
                rows[3].cell(0),
                Some(format!("雪{delimiter}\"quoted\"\nline").as_str())
            );
            assert_eq!(rows[2].cell(1), None);
            assert_disabled_exports(&doc);
        }
    }

    #[test]
    fn inference_includes_values_beyond_the_first_record_batch() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("mixed.csv");
        let mut contents = String::from("value\n");
        for _ in 0..70_000 {
            contents.push_str("1\n");
        }
        contents.push_str("late text\n");
        fs::write(&path, contents).unwrap();
        let doc = gewu_core::Dataset::open(path)
            .map(std::sync::Arc::new)
            .unwrap();
        assert_eq!(doc.schema().field(0).data_type(), &DataType::Utf8);
        assert_eq!(doc.n_rows(), 70_001);
        let rows = doc
            .unfiltered()
            .unsorted()
            .format_column(ColumnId::from_raw(0), gewu_core::ViewRow(69_999), 2)
            .unwrap();
        assert_eq!(rows.cell(0), Some("1"));
        assert_eq!(rows.cell(1), Some("late text"));
    }

    #[test]
    fn explicit_format_supports_custom_extensions_and_invalid_rows_fail() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("table.custom");
        fs::write(&path, "id\tlabel\n1\t雪\n").unwrap();
        assert!(matches!(
            gewu_core::Dataset::open(&path).map(std::sync::Arc::new),
            Err(Error::File(gewu_core::FileError::UnknownFormat))
        ));
        let options = OpenOptions {
            format: Some(FileType::Tsv),
            ..Default::default()
        };
        let doc = gewu_core::Dataset::open_with_options(&path, &options)
            .map(std::sync::Arc::new)
            .unwrap();
        assert_eq!(doc.format(), FileType::Tsv);
        assert_eq!(doc.column_id("label"), Some(ColumnId::from_raw(1)));
        assert_eq!(doc.n_rows(), 1);
        assert!(matches!(
            gewu_core::Dataset::open_with_options(&path, &OpenOptions {
                sheet: Some("Sheet1".into()),
                ..options.clone()
            })
            .map(std::sync::Arc::new),
            Err(Error::File(_))
        ));
        for contents in ["a\tb\n1\t2\t3\n", "a\tb\n1\n"] {
            fs::write(&path, contents).unwrap();
            assert!(matches!(
                gewu_core::Dataset::open_with_options(&path, &options).map(std::sync::Arc::new),
                Err(Error::File(gewu_core::FileError::Decode {
                    format: FileType::Tsv,
                    ..
                }))
            ));
        }
    }

    #[test]
    fn selected_sorted_rows_and_empty_headers_reload_in_both_formats() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.csv");
        fs::write(&source, "id,label,enabled\n3,\"雪,\"\"quoted\"\"\nline\",true\n1,omit,false\n2,\"tab\tcell\",false\n").unwrap();
        let dataset = gewu_core::Dataset::open(source)
            .map(std::sync::Arc::new)
            .unwrap();
        let (c0, c1) = (ColumnId::from_raw(0), ColumnId::from_raw(1));
        let doc = dataset
            .filter(&[ColumnFilter {
                column: c0,
                filter: Filter::range(Some("2".into()), None, false),
            }])
            .unwrap()
            .sort(&[ColumnSort {
                column: c0,
                descending: true,
            }])
            .unwrap();
        for (format, extension) in [(FileType::Csv, "csv"), (FileType::Tsv, "tsv")] {
            let path = directory.path().join(format!("selected.{extension}"));
            let export = doc.export(&[c1, c0], format).unwrap();
            export.write(&path).unwrap();
            assert_eq!(export.progress().rows_written, 2);
            let reloaded = gewu_core::Dataset::open(path)
                .map(std::sync::Arc::new)
                .unwrap();
            assert_eq!(reloaded.n_rows(), 2);
            assert_eq!(reloaded.schema().field(0).name(), "label");
            assert_eq!(reloaded.schema().field(1).name(), "id");
            let reloaded = reloaded.unfiltered().unsorted();
            for (exported, original) in [(c0, c1), (c1, c0)] {
                assert_eq!(
                    reloaded
                        .format_column(exported, gewu_core::ViewRow(0), 2)
                        .unwrap(),
                    doc.format_column(original, gewu_core::ViewRow(0), 2)
                        .unwrap()
                );
            }
        }
        let empty = dataset
            .filter(&[ColumnFilter {
                column: c1,
                filter: Filter::exact(vec!["absent-value".into()], false, false),
            }])
            .unwrap()
            .unsorted();
        for (format, extension) in [(FileType::Csv, "csv"), (FileType::Tsv, "tsv")] {
            let path = directory.path().join(format!("empty.{extension}"));
            empty
                .export(&[c1, c0], format)
                .unwrap()
                .write(&path)
                .unwrap();
            let reloaded = gewu_core::Dataset::open(path)
                .map(std::sync::Arc::new)
                .unwrap();
            assert_eq!(reloaded.n_rows(), 0);
            assert_eq!(reloaded.schema().field(0).name(), "label");
            assert_eq!(reloaded.schema().field(1).name(), "id");
        }
    }
}

#[cfg(feature = "xlsx")]
mod xlsx {
    use std::path::Path;

    use arrow::datatypes::DataType;
    use gewu_core::{ColumnFilter, ColumnId, ColumnSort, FileMetadata, Filter};
    use rust_xlsxwriter::Workbook;

    use super::*;

    #[test]
    fn duration_cells_support_histograms_after_opening() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("durations.xlsx");
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        let format = rust_xlsxwriter::Format::new().set_num_format("[h]:mm:ss");
        sheet.write_string(0, 0, "elapsed").unwrap();
        sheet.write_number_with_format(1, 0, 0.5, &format).unwrap();
        sheet.write_number_with_format(2, 0, 1.0, &format).unwrap();
        workbook.save(&path).unwrap();
        let doc = gewu_core::Dataset::open(path)
            .map(std::sync::Arc::new)
            .unwrap();
        let c0 = ColumnId::from_raw(0);
        assert_eq!(
            doc.schema().field(0).data_type(),
            &DataType::Duration(arrow::datatypes::TimeUnit::Millisecond)
        );
        let unfiltered = doc.unfiltered();
        let h = unfiltered
            .filter_distribution(c0, 3, gewu_core::AxisScale::Linear)
            .map(|result| result.expect("histogram domain").histogram)
            .unwrap();
        assert_eq!(h.counts, [1, 0, 1]);
        let histogram = unfiltered
            .distribution(c0, 3, gewu_core::AxisScale::Linear)
            .unwrap();
        assert_eq!(histogram, h);
    }

    fn workbook(path: &Path) {
        let mut workbook = Workbook::new();
        let first = workbook.add_worksheet();
        first.set_name("数据").unwrap();
        first.write_row(0, 0, ["id", "label", "enabled"]).unwrap();
        first.write_number(1, 0, 2).unwrap();
        first.write_string(1, 1, "雪\nline").unwrap();
        first.write_boolean(1, 2, true).unwrap();
        first.write_number(2, 0, 1).unwrap();
        first.write_string(2, 1, "=literal").unwrap();
        first.write_boolean(2, 2, false).unwrap();
        let second = workbook.add_worksheet();
        second.set_name("Raw").unwrap();
        second.write_row(0, 0, [10, 20]).unwrap();
        second.write_row(1, 0, [30, 40]).unwrap();
        workbook.save(path).unwrap();
    }

    #[test]
    fn first_sheet_metadata_named_selection_and_header_policy() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("source.xlsx");
        workbook(&path);
        let doc = gewu_core::Dataset::open(&path)
            .map(std::sync::Arc::new)
            .unwrap();
        let (c0, c1) = (ColumnId::from_raw(0), ColumnId::from_raw(1));
        assert_eq!(doc.format(), FileType::Xlsx);
        assert_eq!(doc.n_rows(), 2);
        assert_eq!(doc.metadata(), &FileMetadata::Xlsx {
            sheet: "数据".into(),
            sheets: vec!["数据".into(), "Raw".into()]
        });
        assert_eq!(doc.column_id("label"), Some(c1));
        assert_eq!(doc.schema().field(2).data_type(), &DataType::Boolean);
        assert_eq!(
            doc.unfiltered()
                .unsorted()
                .format_column(c1, gewu_core::ViewRow(0), 1)
                .unwrap()
                .cell(0),
            Some("雪\nline")
        );
        assert_disabled_exports(&doc);
        let options = OpenOptions {
            sheet: Some("Raw".into()),
            has_header: false,
            ..Default::default()
        };
        let raw = gewu_core::Dataset::open_with_options(&path, &options)
            .map(std::sync::Arc::new)
            .unwrap();
        assert_eq!(raw.n_rows(), 2);
        assert_eq!(raw.schema().field(0).name(), "column_1");
        let view = raw.unfiltered().unsorted();
        let (first, second) = (
            view.format_column(c0, gewu_core::ViewRow(0), 2).unwrap(),
            view.format_column(c1, gewu_core::ViewRow(0), 2).unwrap(),
        );
        assert_eq!(
            [first.cell(0), second.cell(0), first.cell(1), second.cell(1)],
            ["10.0", "20.0", "30.0", "40.0"].map(Some)
        );
        assert_eq!(raw.metadata(), &FileMetadata::Xlsx {
            sheet: "Raw".into(),
            sheets: vec!["数据".into(), "Raw".into()]
        });
        let header = gewu_core::Dataset::open_with_options(&path, &OpenOptions {
            has_header: true,
            ..options
        })
        .map(std::sync::Arc::new)
        .unwrap();
        assert_eq!(header.n_rows(), 1);
        assert_eq!(header.schema().field(0).name(), "10");
        assert!(matches!(
            gewu_core::Dataset::open_with_options(path, &OpenOptions {
                sheet: Some("missing".into()),
                ..Default::default()
            })
            .map(std::sync::Arc::new),
            Err(Error::File(gewu_core::FileError::SheetNotFound { .. }))
        ));
    }

    #[test]
    fn export_reloads_selected_rows_and_empty_headers() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.xlsx");
        workbook(&source);
        let dataset = gewu_core::Dataset::open(source)
            .map(std::sync::Arc::new)
            .unwrap();
        let (c0, c1, c2) = (
            ColumnId::from_raw(0),
            ColumnId::from_raw(1),
            ColumnId::from_raw(2),
        );
        let doc = dataset
            .unfiltered()
            .sort(&[ColumnSort {
                column: c0,
                descending: false,
            }])
            .unwrap();
        let destination = directory.path().join("export.xlsx");
        doc.export(&[c1, c2], FileType::Xlsx)
            .unwrap()
            .write(&destination)
            .unwrap();
        let reloaded = gewu_core::Dataset::open(&destination)
            .map(std::sync::Arc::new)
            .unwrap();
        let reloaded = reloaded.unfiltered().unsorted();
        for (exported, original) in [(c0, c1), (c1, c2)] {
            assert_eq!(
                reloaded
                    .format_column(exported, gewu_core::ViewRow(0), 2)
                    .unwrap(),
                doc.format_column(original, gewu_core::ViewRow(0), 2)
                    .unwrap()
            );
        }
        let empty = dataset
            .filter(&[ColumnFilter {
                column: c1,
                filter: Filter::exact(vec!["absent-value".into()], false, false),
            }])
            .unwrap()
            .unsorted();
        empty
            .export(&[c1, c2], FileType::Xlsx)
            .unwrap()
            .write(&destination)
            .unwrap();
        let reloaded = gewu_core::Dataset::open(destination)
            .map(std::sync::Arc::new)
            .unwrap();
        assert_eq!(reloaded.n_rows(), 0);
        assert_eq!(reloaded.schema().field(0).name(), "label");
        assert_eq!(reloaded.schema().field(1).name(), "enabled");
    }

    #[test]
    fn cancelled_export_and_failed_commit_preserve_destination() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.xlsx");
        workbook(&source);
        let doc = gewu_core::Dataset::open(source)
            .map(std::sync::Arc::new)
            .unwrap()
            .unfiltered()
            .unsorted();
        let c0 = ColumnId::from_raw(0);
        let destination = directory.path().join("existing.xlsx");
        fs::write(&destination, "keep me").unwrap();
        let export = doc.export(&[c0], FileType::Xlsx).unwrap();
        export.cancel();
        assert!(matches!(
            export.write(&destination),
            Err(Error::Export(gewu_core::ExportError::Cancelled))
        ));
        assert_eq!(fs::read_to_string(destination).unwrap(), "keep me");
        let destination = directory.path().join("directory.xlsx");
        fs::create_dir(&destination).unwrap();
        fs::write(destination.join("keep"), "existing data").unwrap();
        let export = doc.export(&[c0], FileType::Xlsx).unwrap();
        assert!(matches!(
            export.write(&destination),
            Err(Error::Export(gewu_core::ExportError::Io(_)))
        ));
        assert_eq!(
            fs::read_to_string(destination.join("keep")).unwrap(),
            "existing data"
        );
        assert!(fs::read_dir(directory.path()).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".gewu-export-")
        }));
    }
}

#[test]
fn a_path_names_its_format_by_extension_regardless_of_case() {
    use std::path::Path;
    for format in [
        FileType::Parquet,
        FileType::Csv,
        FileType::Tsv,
        FileType::Xlsx,
    ] {
        let lower = format!("table.{}", format.extension());
        let upper = format!("table.{}", format.extension().to_uppercase());
        assert_eq!(FileType::from_path(Path::new(&lower)), Some(format));
        assert_eq!(FileType::from_path(Path::new(&upper)), Some(format));
    }
    for unnamed in ["table", "table.txt", "csv", ".parquet"] {
        assert_eq!(FileType::from_path(Path::new(unnamed)), None, "{unnamed}");
    }
    let header: Vec<_> = [
        FileType::Parquet,
        FileType::Csv,
        FileType::Tsv,
        FileType::Xlsx,
    ]
    .map(|format| (format.has_header_choice(), format.has_worksheets()))
    .into();
    assert_eq!(header, [
        (false, false),
        (true, false),
        (true, false),
        (true, true)
    ]);
}

#[test]
fn unreadable_contents_are_decode_failures_of_their_format() {
    let directory = tempfile::tempdir().unwrap();
    for format in [FileType::Parquet, FileType::Xlsx]
        .into_iter()
        .filter(|f| f.is_enabled())
    {
        let path = directory
            .path()
            .join(format!("damaged.{}", format.extension()));
        fs::write(&path, "not a table").unwrap();
        let decode = |result: Result<_, Error>| matches!(result, Err(Error::File(gewu_core::FileError::Decode { format: f, .. })) if f == format);
        assert!(decode(gewu_core::Dataset::open(&path).map(|_| ())));
        if format == FileType::Xlsx {
            assert!(decode(gewu_core::xlsx_sheet_names(&path).map(|_| ())));
        }
    }
}
