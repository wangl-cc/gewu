use std::sync::Arc;

use arrow::array::{
    ArrayRef, Date32Array, Float32Array, Float64Array, Int8Array, Int16Array, Int32Array,
    Int64Array, Time32MillisecondArray, TimestampMicrosecondArray, UInt8Array, UInt16Array,
    UInt32Array, UInt64Array,
};

use crate::{ColumnFilter, ColumnId, Error, Filter, FilteredView, NumericStatistics, ValueSummary};

fn statistics(doc: &Arc<FilteredView>) -> NumericStatistics {
    doc.statistics(ColumnId::from_raw(0)).unwrap()
}

fn values(doc: &Arc<FilteredView>) -> ValueSummary {
    doc.values(ColumnId::from_raw(0)).unwrap()
}

fn document(array: ArrayRef) -> Arc<crate::Dataset> {
    crate::dataset::fixture::from_columns(vec![("value", array)])
}

fn check_range(
    doc: &Arc<crate::Dataset>,
    min: Option<String>,
    max: Option<String>,
    expected: &[u64],
) -> Arc<FilteredView> {
    let c0 = ColumnId::from_raw(0);
    let filters = [ColumnFilter {
        column: c0,
        filter: Filter::range(min.map(Into::into), max.map(Into::into), false),
    }];
    let filtered = doc.filter(&filters).unwrap();
    assert_eq!(
        filtered
            .unsorted()
            .source_rows(crate::ViewRow(0), 100)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        expected,
        "type {:?}, filters {filters:?}",
        doc.schema().field(0).data_type()
    );
    filtered
}

#[test]
fn signed_native_ranges_handle_fractional_and_out_of_domain_bounds() {
    let c0 = ColumnId::from_raw(0);
    macro_rules! check {
        ($array:ty, $native:ty) => {{
            let doc = document(Arc::new(<$array>::from(vec![
                Some(<$native>::MIN),
                Some(-2),
                Some(-1),
                Some(0),
                Some(1),
                Some(2),
                Some(<$native>::MAX),
                None,
            ])));
            for (min, max, expected) in [
                (None, None, &[0, 1, 2, 3, 4, 5, 6][..]),
                (Some("-1.2"), Some("1.2"), &[2, 3, 4]),
                (Some("1.2"), Some("1.8"), &[]),
                (Some("1e30"), None, &[]),
                (None, Some("-1e30"), &[]),
            ] {
                let min = min.map(|text| (text).to_owned());
                let max = max.map(|text| (text).to_owned());
                check_range(&doc, min, max, expected);
            }
            let max = (<$native>::MAX as i64).to_string();
            let min = (<$native>::MIN as i64).to_string();
            check_range(&doc, Some(max), None, &[6]);
            check_range(&doc, None, Some(min), &[0]);
            let outside = (u64::MAX).to_string();
            check_range(&doc, Some(outside), None, &[]);
            for input in ["inf", "-inf", "NaN", "invalid"] {
                assert!(matches!(
                    doc.filter(&[ColumnFilter {
                        column: c0,
                        filter: Filter::range(Some(input.into()), None, false),
                    }]),
                    Err(Error::Filter(_))
                ));
            }
        }};
    }
    check!(Int8Array, i8);
    check!(Int16Array, i16);
    check!(Int32Array, i32);
    check!(Int64Array, i64);
}

#[test]
fn unsigned_native_ranges_do_not_saturate_impossible_bounds() {
    let c0 = ColumnId::from_raw(0);
    macro_rules! check {
        ($array:ty, $native:ty) => {{
            let doc = document(Arc::new(<$array>::from(vec![
                Some(0),
                Some(1),
                Some(2),
                Some(<$native>::MAX),
                None,
            ])));
            for (min, max, expected) in [
                (None, None, &[0, 1, 2, 3][..]),
                (Some("0.2"), Some("2.8"), &[1, 2]),
                (None, Some("-1"), &[]),
                (None, Some("-0.1"), &[]),
                (Some("1e30"), None, &[]),
                (Some("-1"), None, &[0, 1, 2, 3]),
            ] {
                let min = min.map(|text| (text).to_owned());
                let max = max.map(|text| (text).to_owned());
                check_range(&doc, min, max, expected);
            }
            let max = (<$native>::MAX as u64).to_string();
            check_range(&doc, Some(max), None, &[3]);
            for input in ["inf", "-inf", "NaN", "invalid"] {
                assert!(matches!(
                    doc.filter(&[ColumnFilter {
                        column: c0,
                        filter: Filter::range(Some(input.into()), None, false),
                    }]),
                    Err(Error::Filter(_))
                ));
            }
        }};
    }
    check!(UInt8Array, u8);
    check!(UInt16Array, u16);
    check!(UInt32Array, u32);
    check!(UInt64Array, u64);
}

#[test]
fn large_integer_ranges_keep_exact_values_and_domain_edges() {
    let large = 1_i64 << 53;
    let signed = document(Arc::new(Int64Array::from(vec![
        i64::MIN,
        large,
        large + 1,
        i64::MAX,
    ])));
    check_range(
        &signed,
        Some((large + 1).to_string()),
        Some((large + 1).to_string()),
        &[2],
    );
    check_range(
        &signed,
        Some((large).to_string()),
        Some((large).to_string()),
        &[1],
    );
    check_range(&signed, Some(("9223372036854775808").to_owned()), None, &[]);
    check_range(&signed, None, Some(("-9223372036854775808").to_owned()), &[
        0,
    ]);

    let unsigned = document(Arc::new(UInt64Array::from(vec![
        0,
        large as u64,
        large as u64 + 1,
        u64::MAX,
    ])));
    check_range(
        &unsigned,
        Some((large as u64 + 1).to_string()),
        Some((large as u64 + 1).to_string()),
        &[2],
    );
    check_range(
        &unsigned,
        Some(("18446744073709551616").to_owned()),
        None,
        &[],
    );
    check_range(
        &unsigned,
        None,
        Some(("18446744073709551616").to_owned()),
        &[0, 1, 2, 3],
    );

    signed.filter(&[]).unwrap();
    unsigned.filter(&[]).unwrap();
    assert_eq!(values(&signed.unfiltered()).distinct_count, 4);
    assert_eq!(values(&unsigned.unfiltered()).distinct_count, 4);
}

#[test]
fn float32_range_compares_without_rounding_the_query_to_float32() {
    let c0 = ColumnId::from_raw(0);
    let doc = document(Arc::new(Float32Array::from(vec![
        Some(0.1),
        Some(1.0),
        Some(f32::NAN),
        Some(f32::NEG_INFINITY),
        Some(f32::INFINITY),
        None,
    ])));
    // The stored f32 value is slightly greater than the f64 value 0.1.
    check_range(&doc, None, Some(("0.1").to_owned()), &[3]);
    check_range(&doc, Some(("0.1").to_owned()), Some(("1").to_owned()), &[
        0, 1,
    ]);
    check_range(&doc, None, None, &[0, 1, 3, 4]);
    check_range(&doc, Some(("inf").to_owned()), None, &[4]);
    check_range(&doc, None, Some(("-inf").to_owned()), &[3]);
    assert!(matches!(
        doc.filter(&[ColumnFilter {
            column: c0,
            filter: Filter::range(Some("NaN".into()), None, false),
        }]),
        Err(Error::Filter(_))
    ));
}

#[test]
fn raw_numeric_filters_preserve_precision_independently_of_axis_projection() {
    let c0 = ColumnId::from_raw(0);
    let integers = document(Arc::new(Int8Array::from(vec![
        Some(0),
        Some(1),
        Some(2),
        Some(i8::MAX),
        None,
    ])));

    check_range(&integers, Some(("1.2").to_owned()), None, &[2, 3]);

    check_range(&integers, Some(("128").to_owned()), None, &[]);
    assert!(matches!(
        integers.filter(&[ColumnFilter {
            column: c0,
            filter: Filter::range(Some("not a number".into()), None, false),
        }]),
        Err(Error::Filter(_))
    ));
    assert!(
        integers
            .filter(&[ColumnFilter {
                column: c0,
                filter: Filter::range(Some("not a number".into()), None, false),
            }])
            .is_err()
    );

    let floats = document(Arc::new(Float32Array::from(vec![0.0, 0.1, 1.0])));

    check_range(&floats, None, Some(("0.1").to_owned()), &[0]);

    let unsigned = document(Arc::new(UInt64Array::from(vec![u64::MAX - 1, u64::MAX])));
    // Both values have the same approximate chart coordinate, but the raw
    // filter must still select only the exact maximum.

    check_range(&unsigned, Some((u64::MAX).to_string()), None, &[1]);
}

#[test]
fn temporal_axis_projection_and_filters_use_the_columns_physical_units() {
    let cases: [(ArrayRef, &str); 3] = [
        (Arc::new(Date32Array::from(vec![0, 1, 2])), "1970-01-02"),
        (
            Arc::new(Time32MillisecondArray::from(vec![0, 1, 2])),
            "00:00:00.001",
        ),
        (
            Arc::new(TimestampMicrosecondArray::from(vec![0, 1, 2]).with_timezone("UTC")),
            "1970-01-01T00:00:00.000001Z",
        ),
    ];
    for (array, input) in cases {
        let doc = document(array);

        check_range(&doc, Some(input.into()), Some(input.into()), &[1]);
    }
}

#[test]
fn float64_ranges_compare_large_integer_bounds_exactly() {
    let large = 1_i64 << 53;
    let doc = document(Arc::new(Float64Array::from(vec![
        -(large as f64) - 2.0,
        -(large as f64),
        large as f64,
        large as f64 + 2.0,
        2_f64.powi(64),
    ])));
    // The odd integer between these adjacent floats cannot be represented by f64.
    check_range(&doc, Some((large + 1).to_string()), None, &[3, 4]);
    check_range(&doc, None, Some((large + 1).to_string()), &[0, 1, 2]);
    check_range(&doc, Some((-large - 1).to_string()), None, &[1, 2, 3, 4]);
    check_range(&doc, None, Some((-large - 1).to_string()), &[0]);
    check_range(&doc, Some((u64::MAX).to_string()), None, &[4]);
    check_range(&doc, None, Some((u64::MAX).to_string()), &[0, 1, 2, 3]);
}

#[test]
fn float32_statistics_keep_the_native_value_beyond_the_shortest_label() {
    let doc = document(Arc::new(Float32Array::from(vec![0.1])));
    let median = statistics(&doc.unfiltered()).median.unwrap();
    assert_eq!(median.label, "0.1");
    assert_eq!(median.float, Some(f64::from(0.1_f32)));
}

#[test]
fn float32_summary_and_histogram_follow_selected_rows() {
    let c0 = ColumnId::from_raw(0);
    let doc = document(Arc::new(Float32Array::from(vec![
        Some(1.0),
        Some(2.0),
        Some(3.0),
        Some(f32::NAN),
        None,
    ])));
    let unfiltered = doc.unfiltered();
    let summary = statistics(&unfiltered);
    assert_eq!(summary.nan_count, 1);
    assert_eq!(
        (
            summary.min.as_ref().map(|v| v.label.as_str()),
            summary.max.as_ref().map(|v| v.label.as_str()),
            summary.mean,
            summary.std_dev
        ),
        (Some("1.0"), Some("3.0"), Some(2.0), Some(1.0))
    );
    let histogram = unfiltered
        .filter_distribution(c0, 2, crate::AxisScale::Linear)
        .map(|result| result.expect("histogram domain").histogram)
        .unwrap();
    assert_eq!(histogram.counts, [2, 1]);
    assert_eq!(
        (
            unfiltered.count_nulls(c0).unwrap(),
            summary.nan_count,
            unfiltered.row_count()
        ),
        (1, 1, 5)
    );

    let filtered = check_range(&doc, Some(("2").to_owned()), None, &[1, 2]);
    let summary = statistics(&filtered);
    assert_eq!(
        (
            filtered.row_count(),
            values(&filtered).distinct_count,
            summary.mean
        ),
        (2, 2, Some(2.5))
    );
    let histogram = filtered
        .distribution(c0, 2, crate::AxisScale::Linear)
        .unwrap()
        .histogram;
    assert_eq!((histogram.lo, histogram.hi), (Some(2.0), Some(4.0)));
    assert_eq!(histogram.counts, [1, 1]);
}

#[test]
fn temporal_range_summary_and_histogram_keep_physical_units() {
    let c0 = ColumnId::from_raw(0);
    let arrays: [ArrayRef; 3] = [
        Arc::new(Date32Array::from(vec![Some(0), Some(1), Some(2), None])),
        Arc::new(Time32MillisecondArray::from(vec![
            Some(0),
            Some(1),
            Some(2),
            None,
        ])),
        Arc::new(
            TimestampMicrosecondArray::from(vec![Some(0), Some(1), Some(2), None])
                .with_timezone("UTC"),
        ),
    ];
    for array in arrays {
        let doc = document(array);
        let unfiltered = doc.unfiltered();
        let summary = statistics(&unfiltered);
        assert_eq!(
            (values(&unfiltered).distinct_count, summary.mean),
            (3, Some(1.0))
        );
        let histogram = unfiltered
            .filter_distribution(c0, 10, crate::AxisScale::Linear)
            .map(|result| result.expect("histogram domain").histogram)
            .unwrap();
        assert!(histogram.integer);
        assert_eq!((histogram.lo, histogram.hi), (Some(0.0), Some(3.0)));
        assert_eq!(histogram.counts, [1, 1, 1]);
        let view = unfiltered.unsorted();
        let mut reader = view.reader(c0).unwrap();
        let min = reader.text(crate::ViewRow(1)).unwrap().unwrap().to_owned();
        let max = reader.text(crate::ViewRow(2)).unwrap().unwrap().to_owned();
        assert_eq!(
            summary.mean_label.as_deref(),
            Some(min.as_str()),
            "{:?}: {summary:?}",
            doc.schema().field(0).data_type()
        );
        check_range(&doc, Some(min), Some(max), &[1, 2]);
    }
}

#[test]
fn decimal_summary_and_ranges_distinguish_adjacent_large_coefficients() {
    use arrow::{
        array::{Decimal128Array, Decimal256Array},
        datatypes::i256,
    };
    let base = 9_007_199_254_740_992_i64;
    let arrays: [ArrayRef; 2] = [
        Arc::new(
            Decimal128Array::from(vec![i128::from(base), i128::from(base + 1)])
                .with_precision_and_scale(16, 0)
                .unwrap(),
        ),
        Arc::new(
            Decimal256Array::from(vec![i256::from(base), i256::from(base + 1)])
                .with_precision_and_scale(16, 0)
                .unwrap(),
        ),
    ];
    for array in arrays {
        let doc = document(array);
        assert_eq!(values(&doc.unfiltered()).distinct_count, 2);
        // Chart coordinates may round, but filter endpoints remain exact.

        check_range(&doc, Some((base + 1).to_string()), None, &[1]);
        check_range(
            &doc,
            Some(format!("{base}.1")),
            Some(format!("{}.9", base + 1)),
            &[1],
        );
    }
}
