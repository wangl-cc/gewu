//! Bounded Find scans over representative dense, sparse and fallback inputs.

use std::{hint::black_box, path::PathBuf, sync::Arc};

use arrow::{
    array::{
        ArrayRef, AsArray, BooleanArray, DictionaryArray, Int32Array, IntervalYearMonthArray,
        ListArray, RecordBatch, StringArray,
    },
    buffer::OffsetBuffer,
    datatypes::{DataType, Field, Int32Type},
};
use criterion::{Criterion, criterion_group, criterion_main};
use gewu_core::{ColumnFilter, ColumnId, ColumnSort, Filter, ViewRow};
use parquet::arrow::{ArrowWriter, arrow_reader::ParquetRecordBatchReaderBuilder};

fn dataset(columns: Vec<(&str, ArrayRef)>) -> (tempfile::NamedTempFile, Arc<gewu_core::Dataset>) {
    let batch = RecordBatch::try_from_iter(columns).unwrap();
    let file = tempfile::NamedTempFile::new().unwrap();
    let mut writer = ArrowWriter::try_new(file.reopen().unwrap(), batch.schema(), None).unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    let dataset = Arc::new(gewu_core::Dataset::open(file.path()).unwrap());
    (file, dataset)
}

fn document(
    columns: Vec<(&str, ArrayRef)>,
) -> (tempfile::NamedTempFile, Arc<gewu_core::OrderedView>) {
    let (file, dataset) = dataset(columns);
    (file, dataset.unfiltered().unsorted())
}

fn find_scans(c: &mut Criterion) {
    let mut group = c.benchmark_group("find_scan");
    group.sample_size(10);
    let c0 = ColumnId::from_raw(0);
    let c1 = ColumnId::from_raw(1);

    let text: ArrayRef = Arc::new(StringArray::from_iter_values((0..1_000_000).map(|row| {
        if row == 999_999 {
            "needle".to_owned()
        } else {
            format!("value-{row}")
        }
    })));
    let (_text_file, text_doc) = document(vec![("value", text)]);
    let no_hit = text_doc.find("absent", &[c0]).unwrap();
    group.bench_function("text_no_hit_1m", |b| {
        b.iter(|| black_box(no_hit.step(None, 1).unwrap()))
    });
    let sparse = text_doc.find("needle", &[c0]).unwrap();
    group.bench_function("text_last_hit_1m", |b| {
        b.iter(|| black_box(sparse.step(None, 1).unwrap()))
    });
    let dense = text_doc.find("value-", &[c0]).unwrap();
    let step = dense.step(None, -100_000).unwrap().unwrap();
    assert_eq!(step.hit.display_row, ViewRow(899_999));
    assert!(!step.wrapped);
    group.bench_function("text_backward_100k_matches", |b| {
        b.iter(|| black_box(dense.step(None, -100_000).unwrap()))
    });

    let lists: ArrayRef = Arc::new(ListArray::from_iter_primitive::<
        arrow::datatypes::Int32Type,
        _,
        _,
    >((0..100_000).map(|_| Some(vec![Some(1)]))));
    let (_list_file, list_doc) = document(vec![("value", lists)]);
    let nested = list_doc.find("2", &[c0]).unwrap();
    group.bench_function("nested_no_hit_100k", |b| {
        b.iter(|| black_box(nested.step(None, 1).unwrap()))
    });

    let intervals: ArrayRef = Arc::new(IntervalYearMonthArray::from(vec![1; 200_000]));
    let (_interval_file, interval_doc) = document(vec![("value", intervals)]);
    let formatted = interval_doc.find("absent", &[c0]).unwrap();
    group.bench_function("formatted_no_hit_200k", |b| {
        b.iter(|| black_box(formatted.step(None, 1).unwrap()))
    });

    let dictionary: ArrayRef = Arc::new(
        DictionaryArray::<Int32Type>::try_new(
            Int32Array::from_iter_values((0..100_000).chain(std::iter::repeat_n(0, 20_000))),
            Arc::new(StringArray::from_iter_values(
                (0..100_000).map(|row| row.to_string()),
            )),
        )
        .unwrap(),
    );
    let selected: ArrayRef = Arc::new(BooleanArray::from_iter(
        std::iter::repeat_n(false, 100_000).chain(std::iter::repeat_n(true, 20_000)),
    ));
    let (dictionary_file, dictionary_doc) =
        dataset(vec![("value", dictionary), ("selected", selected)]);
    // Validate the reopened Parquet representation, not just the input fixture.
    let mut reader = ParquetRecordBatchReaderBuilder::try_new(dictionary_file.reopen().unwrap())
        .unwrap()
        .with_batch_size(120_000)
        .build()
        .unwrap();
    let reopened = reader.next().unwrap().unwrap();
    let dictionary = reopened.column(0).as_dictionary::<Int32Type>();
    assert_eq!(dictionary.len(), 120_000);
    assert_eq!(dictionary.values().len(), 100_000);
    assert!(reader.next().is_none());
    drop(reopened);
    drop(reader);
    let filtered = dictionary_doc
        .filter(&[ColumnFilter {
            column: c1,
            filter: Filter::exact(vec!["true".into()], false, false),
        }])
        .unwrap()
        .unsorted();
    assert_eq!(filtered.row_count(), 20_000);
    let dictionary_find = filtered.find("absent", &[c0]).unwrap();
    group.bench_function("dictionary_filtered_20k_of_120k_values_100k", |b| {
        b.iter(|| black_box(dictionary_find.step(None, 1).unwrap()))
    });

    let len = 200_000;
    let large_list: ArrayRef = Arc::new(ListArray::new(
        Arc::new(Field::new("item", DataType::Utf8, true)),
        OffsetBuffer::new(vec![0_i32, len].into()),
        Arc::new(StringArray::from_iter_values((0..len).map(|_| "value"))),
        None,
    ));
    let (_large_list_file, large_list_doc) = document(vec![("value", large_list)]);
    let large_list_find = large_list_doc.find("absent", &[c0]).unwrap();
    group.bench_function("one_list_children_200k", |b| {
        b.iter(|| black_box(large_list_find.step(None, 1).unwrap()))
    });

    let rows = 100_000;
    let numbers: ArrayRef = Arc::new(Int32Array::from_iter_values(0..rows));
    let text: ArrayRef = Arc::new(StringArray::from_iter_values((0..rows).map(|_| "value")));
    let mut columns = vec![("number", numbers)];
    columns.extend((0..7).map(|index| {
        (
            Box::leak(format!("text{index}").into_boxed_str()) as &str,
            text.clone(),
        )
    }));
    let (_wide_file, wide_doc) = dataset(columns);
    let sorted = wide_doc
        .unfiltered()
        .sort(&[ColumnSort {
            column: c0,
            descending: true,
        }])
        .unwrap();
    let wide_columns: Vec<ColumnId> = (0..8).map(ColumnId::from_raw).collect();
    let wide_find = sorted.find("absent", &wide_columns).unwrap();
    group.bench_function("sorted_wide_no_hit_100k_8_columns", |b| {
        b.iter(|| black_box(wide_find.step(None, 1).unwrap()))
    });
    group.finish();
}

fn find_full_counts(c: &mut Criterion) {
    let supplied = std::env::var_os("GEWU_BENCH_FILE");
    let sample = supplied.as_ref().map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/bench/sample.parquet"),
        PathBuf::from,
    );
    if !sample.is_file() && supplied.is_none() {
        return;
    }
    let dataset = Arc::new(
        gewu_core::Dataset::open(&sample)
            .unwrap_or_else(|error| panic!("could not open {}: {error}", sample.display())),
    );
    let columns: Vec<_> = dataset
        .column_infos()
        .into_iter()
        .map(|column| column.id)
        .collect();
    let view = dataset.unfiltered().unsorted();
    let mut group = c.benchmark_group("find_full_count");
    group.sample_size(10);
    for (name, query) in [
        ("common", "city"),
        ("rare", "ffffff"),
        ("no_match", "zzqqxxjj"),
        ("numeric_text", "42"),
    ] {
        let find = view.find(query, &columns).unwrap();
        let first = find.step(None, 1).unwrap().map(|step| step.hit);
        // The UI skips the count for a query with no first hit. Benchmark the API's full scan
        // against the first cell in that case as well.
        let through = first.unwrap_or(gewu_core::CellMatch {
            display_row: ViewRow(0),
            column: columns[0],
        });
        group.bench_function(name, |b| {
            b.iter(|| black_box(find.counts_at(through, || false).unwrap()))
        });
    }
    group.finish();
}

criterion_group!(benches, find_scans, find_full_counts);
criterion_main!(benches);
