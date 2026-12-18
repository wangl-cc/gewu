use std::sync::Arc;

use arrow::{
    array::{
        ArrayRef, Float32Array, Int8Array, Int16Array, Int32Array, Int64Array, StringArray,
        UInt8Array, UInt16Array, UInt32Array, UInt64Array,
    },
    compute::cast,
    datatypes::{DataType, TimeUnit},
};

/// Find each query and check matching source/display rows in the initial view.
fn check_queries(array: ArrayRef, queries: &[(&str, Vec<u64>)]) {
    let dataset = crate::dataset::fixture::from_columns(vec![("value", array)]);
    let doc = dataset.unfiltered().unsorted();
    let c0 = crate::ColumnId::from_raw(0);
    for (query, expected) in queries {
        let find = doc.find(query, &[c0]).unwrap();
        let first = find
            .step(None, 1)
            .unwrap()
            .map(|step| step.hit.display_row.0);
        assert_eq!(first, expected.first().copied(), "Find query {query:?}");
        let hits = find
            .highlight(&[c0], crate::ViewRow(0), dataset.n_rows() as u32)
            .unwrap();
        assert_eq!(
            (0..hits.n_rows)
                .filter(|&row| hits.columns[0].matches(row as usize))
                .map(u64::from)
                .collect::<Vec<_>>(),
            *expected,
            "Find query {query:?}, type {:?}",
            dataset.schema().field(0).data_type()
        );
    }
}

#[test]
fn integer_search_keeps_native_bounds_and_nulls() {
    macro_rules! check_integer {
        ($array:ty, $native:ty) => {{
            let min = <$native>::MIN;
            let max = <$native>::MAX;
            check_queries(
                Arc::new(<$array>::from(vec![Some(min), Some(1), Some(max), None])),
                &[
                    (&min.to_string(), vec![0]),
                    (&max.to_string(), vec![2]),
                    (&((min as i128) - 1).to_string(), vec![]),
                    (&((max as i128) + 1).to_string(), vec![]),
                    ("+1", vec![1]),
                    ("1.0", vec![]),
                    ("1e0", vec![]),
                    ("999999999999999999999999999999999999999999999999999999999999999999999999999999999", vec![]),
                    ("-999999999999999999999999999999999999999999999999999999999999999999999999999999999", vec![]),
                    ("word", vec![]),
                ],
            );
        }};
    }
    check_integer!(Int8Array, i8);
    check_integer!(Int16Array, i16);
    check_integer!(Int32Array, i32);
    check_integer!(Int64Array, i64);
    check_integer!(UInt8Array, u8);
    check_integer!(UInt16Array, u16);
    check_integer!(UInt32Array, u32);
    check_integer!(UInt64Array, u64);
}

#[test]
fn neighboring_float_queries_share_decimal_edges_at_every_width() {
    use arrow::array::Float64Array;

    let values: ArrayRef = Arc::new(Float64Array::from(vec![0.35, 1.15, -0.35, -1.15]));
    for ty in [DataType::Float16, DataType::Float32, DataType::Float64] {
        check_queries(cast(&values, &ty).unwrap(), &[
            ("0.3", vec![]),
            ("0.4", vec![0]),
            ("1.1", vec![]),
            ("1.2", vec![1]),
            ("-0.4", vec![]),
            ("-0.3", vec![2]),
            ("-12e-1", vec![]),
            ("-11e-1", vec![3]),
        ]);
    }
}

#[test]
fn narrow_float_find_keeps_the_native_target_without_matching_overflow() {
    let values: ArrayRef = Arc::new(Float32Array::from(vec![
        1.23,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ]));
    for ty in [DataType::Float16, DataType::Float32] {
        check_queries(cast(&values, &ty).unwrap(), &[
            ("1.23000000", vec![0]),
            ("1e100", vec![]),
            ("-1e100", vec![]),
            ("inf", vec![1]),
            ("-inf", vec![2]),
        ]);
    }
}

#[test]
fn float_search_keeps_precision_and_special_values_at_every_width() {
    let values: ArrayRef = Arc::new(Float32Array::from(vec![
        Some(-1.23),
        Some(1.19),
        Some(1.23),
        Some(1.29),
        None,
        Some(f32::NAN),
        Some(f32::INFINITY),
        Some(f32::NEG_INFINITY),
        Some(-0.0),
        Some(0.0),
    ]));
    for data_type in [DataType::Float16, DataType::Float32, DataType::Float64] {
        check_queries(cast(&values, &data_type).unwrap(), &[
            ("1.2", vec![1, 2]),
            ("1.20", vec![]),
            ("-1.2", vec![0]),
            ("nan", vec![5]),
            ("inf", vec![6]),
            ("-inf", vec![7]),
            ("0.0000", vec![8, 9]),
            ("word", vec![]),
        ]);
    }
}

#[test]
fn temporal_search_keeps_native_units_and_pre_epoch_values() {
    let dates: ArrayRef = Arc::new(StringArray::from(vec![
        Some("1969-12-31"),
        Some("1970-01-01"),
        Some("2024-03-15"),
        None,
    ]));
    for data_type in [DataType::Date32, DataType::Date64] {
        check_queries(cast(&dates, &data_type).unwrap(), &[
            ("1969", vec![0]),
            ("1970-01-01", vec![1]),
            ("2024-03", vec![2]),
        ]);
    }
    let timestamps: ArrayRef = Arc::new(StringArray::from(vec![
        Some("1969-12-31T23:59:59"),
        Some("1970-01-01T00:00:00"),
        Some("2024-03-15T10:30:15"),
        None,
    ]));
    for unit in [
        TimeUnit::Second,
        TimeUnit::Millisecond,
        TimeUnit::Microsecond,
        TimeUnit::Nanosecond,
    ] {
        check_queries(
            cast(&timestamps, &DataType::Timestamp(unit, Some("UTC".into()))).unwrap(),
            &[
                ("1969-12-31 23:59", vec![0]),
                ("1970", vec![1]),
                ("2024-03-15 10:30:15", vec![2]),
                ("2024-03-15 10:30:16", vec![]),
            ],
        );
    }
}

#[test]
fn timestamp_prefixes_follow_the_local_clock_across_dst() {
    let instants: ArrayRef = Arc::new(StringArray::from(vec![
        Some("2024-11-03T04:59:59.999Z"),
        Some("2024-11-03T05:15:00Z"),
        Some("2024-11-03T05:16:00Z"),
        Some("2024-11-03T06:15:59.999Z"),
        Some("2024-11-03T07:00:00Z"),
        Some("2024-03-10T06:59:59.999Z"),
        Some("2024-03-10T07:00:00Z"),
        None,
    ]));
    for unit in [
        TimeUnit::Second,
        TimeUnit::Millisecond,
        TimeUnit::Microsecond,
        TimeUnit::Nanosecond,
    ] {
        let data_type = DataType::Timestamp(unit, Some("America/New_York".into()));
        check_queries(cast(&instants, &data_type).unwrap(), &[
            ("2024-11-03 01:15", vec![1, 3]),
            ("2024-11-03 00", vec![0]),
            ("2024-11-03 01", vec![1, 2, 3]),
            ("2024-11-03", vec![0, 1, 2, 3, 4]),
            ("2024-03-10 01", vec![5]),
            ("2024-03-10 02", vec![]),
            ("2024-03-10 03", vec![6]),
        ]);
    }
    // Lord Howe skips only the first half of this hour.
    let instants: ArrayRef = Arc::new(StringArray::from(vec![
        "2024-10-05T15:29:59Z",
        "2024-10-05T15:30:00Z",
        "2024-10-05T16:00:00Z",
    ]));
    let data_type = DataType::Timestamp(TimeUnit::Second, Some("Australia/Lord_Howe".into()));
    check_queries(cast(&instants, &data_type).unwrap(), &[(
        "2024-10-06 02",
        vec![1],
    )]);
}

#[test]
fn timestamp_prefixes_intersect_the_native_range() {
    use arrow::array::TimestampNanosecondArray;
    let array = TimestampNanosecondArray::from(vec![i64::MIN, 0, i64::MAX]);
    check_queries(Arc::new(array), &[
        ("1677", vec![0]),
        ("2262", vec![2]),
        ("9999", vec![]),
    ]);
}

#[test]
fn time_of_day_search_names_a_period() {
    let times: ArrayRef = Arc::new(StringArray::from(vec![
        Some("00:00:00"),
        Some("10:30:15"),
        Some("10:59:59"),
        Some("23:59:59"),
        None,
    ]));
    for data_type in [
        DataType::Time32(TimeUnit::Second),
        DataType::Time32(TimeUnit::Millisecond),
        DataType::Time64(TimeUnit::Microsecond),
        DataType::Time64(TimeUnit::Nanosecond),
    ] {
        check_queries(cast(&times, &data_type).unwrap(), &[
            ("10", vec![1, 2]),
            ("10:30", vec![1]),
            ("10:30:15", vec![1]),
            ("00", vec![0]),
            // The last hour ends at midnight, past the column's range.
            ("23", vec![3]),
            ("24", vec![]),
            ("lunch", vec![]),
        ]);
    }
}

#[test]
fn duration_search_is_by_value() {
    let d: ArrayRef = Arc::new(Int64Array::from(vec![Some(5), Some(50), None]));
    let d = cast(&d, &DataType::Duration(TimeUnit::Second)).unwrap();
    check_queries(d, &[
        ("5", vec![0]),
        ("+5", vec![0]),
        ("50", vec![1]),
        ("5s", vec![]),
        ("5.0", vec![]),
        ("5e0", vec![]),
        (
            "999999999999999999999999999999999999999999999999999999999999999999999999999999999",
            vec![],
        ),
        (
            "-999999999999999999999999999999999999999999999999999999999999999999999999999999999",
            vec![],
        ),
    ]);
}

#[test]
fn nested_columns_are_searched_by_their_values() {
    use arrow::{
        array::{BinaryArray, DictionaryArray, Float64Array, ListArray, StructArray},
        datatypes::{Field, Int32Type},
    };

    let dict: DictionaryArray<Int32Type> = vec![Some("Paris"), Some("Lyon"), None, Some("paris")]
        .into_iter()
        .collect();
    check_queries(Arc::new(dict), &[
        ("par", vec![0, 3]),
        ("ly", vec![1]),
        ("x", vec![]),
    ]);

    let list = ListArray::from_iter_primitive::<Int32Type, _, _>(vec![
        Some(vec![Some(1), Some(25)]),
        Some(vec![]),
        None,
        Some(vec![Some(2)]),
    ]);
    // Elements are integers: matched by value, not as text.
    check_queries(Arc::new(list), &[
        ("2", vec![3]),
        ("25", vec![0]),
        ("5", vec![]),
    ]);

    let lat: ArrayRef = Arc::new(Float64Array::from(vec![31.23, 48.85, 0.0]));
    let name: ArrayRef = Arc::new(StringArray::from(vec!["sh", "paris", "null island"]));
    let point = StructArray::from(vec![
        (Arc::new(Field::new("lat", DataType::Float64, false)), lat),
        (Arc::new(Field::new("name", DataType::Utf8, false)), name),
    ]);
    check_queries(Arc::new(point), &[("31.2", vec![0]), ("is", vec![1, 2])]);

    let blob = BinaryArray::from(vec![&b"abc"[..], b"xyz"]);
    check_queries(Arc::new(blob), &[("ab", vec![]), ("616263", vec![])]);
}
