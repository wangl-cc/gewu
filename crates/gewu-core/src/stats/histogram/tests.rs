use std::sync::Arc;

use arrow::array::{
    Date32Array, Decimal128Array, Decimal256Array, DictionaryArray, Float32Array, Float64Array,
    Int8Array, Int64Array, Time32MillisecondArray, TimestampNanosecondArray, UInt64Array,
};

use super::*;
use crate::{Filter, col_view::fixture::Fixture};

fn positive_bins(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).unwrap()
}

fn counts(view: ColView<'_>, bins: u32) -> Result<Histogram, AnalysisError> {
    distribution(view, positive_bins(bins), AxisScale::Linear).map(|result| result.histogram)
}

fn verify_bins(fixture: Fixture, bins: u32) -> RangeHistogram {
    let view = fixture.view();
    let bins = NonZeroU32::new(bins).unwrap();
    let result = filter_distribution(fixture.view(), bins, AxisScale::Linear)
        .unwrap()
        .unwrap();
    let inspector = distribution(fixture.view(), bins, AxisScale::Linear).unwrap();
    assert_eq!(inspector, result);
    assert_eq!(result.ranges.len(), result.histogram.counts.len());
    assert!(result.ranges.first().unwrap().min.is_none());
    assert!(result.ranges.last().unwrap().max.is_none());
    let mut selected = vec![0_u32; view.array().len()];
    for (bounds, &expected) in result.ranges.iter().zip(&result.histogram.counts) {
        let predicate = view
            .column()
            .compile_filter(&Filter::range(
                bounds.min.clone().map(Into::into),
                bounds.max.clone().map(Into::into),
                false,
            ))
            .unwrap();
        let mut matched = vec![false; view.array().len()];
        predicate.evaluate(0..view.array().len(), &mut matched);
        assert_eq!(
            fixture.rows().iter().filter(|&row| matched[row]).count() as u64,
            expected
        );
        for (selected, matched) in selected.iter_mut().zip(matched) {
            *selected += u32::from(matched);
        }
    }
    assert!(
        selected.iter().all(|&count| count <= 1),
        "bin ranges overlap"
    );
    assert_eq!(
        result.histogram.counts.iter().sum::<u64>()
            + crate::stats::count_nulls(fixture.view())
            + crate::stats::analyze_statistics(fixture.view())
                .unwrap()
                .nan_count,
        fixture.rows().len() as u64
    );
    result
}

#[test]
fn statistics_preserve_requested_bins_and_exact_decimal_membership() {
    let base = 9_007_199_254_740_992_i128;
    let array: ArrayRef = Arc::new(
        Decimal128Array::from_iter_values(base..base + 100)
            .with_precision_and_scale(38, 2)
            .unwrap(),
    );
    let fixture = crate::col_view::fixture::Fixture::all(&array);
    let rich = distribution(fixture.view(), positive_bins(100), AxisScale::Linear).unwrap();
    assert_eq!(rich.histogram.counts, vec![1; 100]);
    assert_eq!(rich.ranges.len(), 100);
    assert_eq!(
        rich.ranges[50].min.as_ref().unwrap().display(),
        "90071992547410.42"
    );
    assert_eq!(
        rich.ranges[50].max.as_ref().unwrap().display(),
        "90071992547410.42"
    );
    let selected = Fixture::new(&array, vec![1, 99]);
    let histogram = counts(selected.view(), 100).unwrap();
    assert_eq!(histogram.counts.len(), 99);
    assert_eq!(histogram.counts[0], 1);
    assert_eq!(histogram.counts[98], 1);
    assert_eq!(histogram.counts.iter().sum::<u64>(), 2);
}

#[test]
fn duration_units_support_statistics_and_exact_ranges() {
    for unit in [
        TimeUnit::Second,
        TimeUnit::Millisecond,
        TimeUnit::Microsecond,
        TimeUnit::Nanosecond,
    ] {
        let array = arrow::compute::cast(
            &Int64Array::from(vec![Some(-1), Some(0), Some(1), None]),
            &DataType::Duration(unit),
        )
        .unwrap();
        let result = verify_bins(Fixture::all(&array), 3);
        assert_eq!(result.histogram.counts, [1, 1, 1]);
    }
}

#[test]
fn missing_finite_domain_preserves_nan_null_and_infinity_semantics() {
    for values in [vec![], vec![None], vec![Some(f64::NAN), None]] {
        let array: ArrayRef = Arc::new(Float64Array::from(values));
        let all = Fixture::all(&array);
        let h = counts(all.view(), 3).unwrap();
        assert!(h.counts.is_empty());
        assert_eq!((h.lo, h.hi), (None, None));
        assert_eq!(
            crate::stats::count_nulls(all.view()),
            array.null_count() as u64
        );
        assert_eq!(
            crate::stats::count_nulls(all.view())
                + crate::stats::analyze_statistics(all.view())
                    .unwrap()
                    .nan_count,
            all.rows().len() as u64
        );
        assert!(
            filter_distribution(all.view(), positive_bins(3), AxisScale::Linear)
                .unwrap()
                .is_none()
        );
    }
    let array: ArrayRef = Arc::new(Float64Array::from(vec![
        Some(f64::NAN),
        None,
        Some(f64::NAN),
    ]));
    for (selected, total, nulls, nans) in [
        (Fixture::all(&array), 3, 1, 2),
        (Fixture::new(&array, vec![1, 2]), 2, 1, 1),
        (Fixture::new(&array, vec![]), 0, 0, 0),
    ] {
        let h = counts(selected.view(), 40).unwrap();
        assert_eq!(
            (
                selected.rows().len(),
                crate::stats::count_nulls(selected.view()),
                crate::stats::analyze_statistics(selected.view())
                    .unwrap()
                    .nan_count
            ),
            (total, nulls, nans)
        );
        assert!(h.counts.is_empty());
        assert!(h.extrema.is_none());
    }
    for value in [f64::INFINITY, f64::NEG_INFINITY] {
        let array: ArrayRef = Arc::new(Float64Array::from(vec![Some(f64::NAN), None, Some(value)]));
        let all = Fixture::all(&array);
        assert!(matches!(
            counts(all.view(), 40),
            Err(crate::AnalysisError::NoFiniteValues)
        ));

        assert!(
            filter_distribution(all.view(), positive_bins(40), AxisScale::Linear)
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn integer_and_temporal_bins_keep_exact_edges_and_facet_counts() {
    let arrays: Vec<ArrayRef> = vec![
        Arc::new(Int64Array::from(vec![
            Some(i64::MIN),
            Some(9_007_199_254_740_992),
            Some(9_007_199_254_740_993),
            Some(i64::MAX),
            None,
        ])),
        Arc::new(UInt64Array::from(vec![
            Some(u64::MAX - 2),
            Some(u64::MAX - 1),
            Some(u64::MAX),
            None,
        ])),
        Arc::new(Date32Array::from(vec![Some(0), Some(1), Some(2), None])),
        Arc::new(Time32MillisecondArray::from(vec![
            Some(0),
            Some(1),
            Some(2),
            None,
        ])),
        Arc::new(
            TimestampNanosecondArray::from(vec![
                Some(9_007_199_254_740_992),
                Some(9_007_199_254_740_993),
                Some(9_007_199_254_740_994),
                None,
            ])
            .with_timezone("UTC"),
        ),
    ];
    for array in arrays {
        let len = array.len();
        verify_bins(Fixture::all(&array), 60);
        verify_bins(Fixture::new(&array, vec![1, (len - 1) as u32]), 3);
    }
    let adjacent: ArrayRef = Arc::new(Int64Array::from(vec![
        9_007_199_254_740_992,
        9_007_199_254_740_993,
    ]));
    let result = verify_bins(Fixture::all(&adjacent), 60);
    assert_eq!(result.histogram.counts, [1, 1]);
    assert!(result.histogram.lo.unwrap() < result.histogram.hi.unwrap());
    let extrema = result.histogram.extrema.unwrap();
    assert_eq!(extrema.min, "9007199254740992");
    assert_eq!(extrema.max, "9007199254740993");
}

#[test]
fn decimal_bins_preserve_large_coefficients_and_negative_scales() {
    let tenths: ArrayRef = Arc::new(
        Decimal128Array::from_iter_values(0..10)
            .with_precision_and_scale(10, 1)
            .unwrap(),
    );
    let result = verify_bins(Fixture::all(&tenths), 3);
    assert_eq!(result.histogram.counts, [4, 4, 2]);
    let large: i256 = "123456789012345678901234567890123456789012345678901234567890"
        .parse()
        .unwrap();
    let arrays: Vec<ArrayRef> = vec![
        Arc::new(
            Decimal128Array::from(vec![
                9_007_199_254_740_992,
                9_007_199_254_740_993,
                9_007_199_254_740_994,
            ])
            .with_precision_and_scale(38, 2)
            .unwrap(),
        ),
        Arc::new(
            Decimal128Array::from(vec![-1, 0, 1])
                .with_precision_and_scale(20, -2)
                .unwrap(),
        ),
        Arc::new(
            Decimal256Array::from(vec![large, large + i256::ONE, large + i256::from(2)])
                .with_precision_and_scale(76, 4)
                .unwrap(),
        ),
        Arc::new(
            arrow::array::Decimal32Array::from(vec![-1, 0, 1])
                .with_precision_and_scale(9, 2)
                .unwrap(),
        ),
        Arc::new(
            arrow::array::Decimal64Array::from(vec![-1, 0, 1])
                .with_precision_and_scale(18, 2)
                .unwrap(),
        ),
    ];
    for array in arrays {
        let result = verify_bins(Fixture::all(&array), 60);
        assert_eq!(result.histogram.counts, [1, 1, 1]);
    }
    let limit: i256 =
        "9999999999999999999999999999999999999999999999999999999999999999999999999999"
            .parse()
            .unwrap();
    let extremes: ArrayRef = Arc::new(
        Decimal256Array::from(vec![-limit, i256::ZERO, limit])
            .with_precision_and_scale(76, 0)
            .unwrap(),
    );
    verify_bins(Fixture::all(&extremes), 60);
}

#[test]
fn float_bins_share_boundary_semantics_and_separate_null_nan_infinity() {
    let float32: ArrayRef = Arc::new(Float32Array::from(vec![
        Some(f32::NEG_INFINITY),
        Some(0.1),
        Some(0.2),
        Some(1.0),
        Some(f32::INFINITY),
        Some(f32::NAN),
        None,
    ]));
    let float16 = arrow::compute::cast(&float32, &DataType::Float16).unwrap();
    verify_bins(Fixture::all(&float16), 3);
    let result = verify_bins(Fixture::all(&float32), 3);
    assert_eq!(result.histogram.counts.iter().sum::<u64>(), 5);
    let infinities: ArrayRef = Arc::new(Float64Array::from(vec![
        f64::NEG_INFINITY,
        0.0,
        1.0,
        2.0,
        f64::INFINITY,
    ]));
    let result = verify_bins(Fixture::all(&infinities), 2);
    assert_eq!(
        (result.histogram.lo, result.histogram.hi),
        (Some(0.0), Some(4.0))
    );
    assert_eq!(result.histogram.counts, [3, 2]);
    for (values, bins) in [
        (vec![-f64::MAX, 0.0, f64::MAX], 3),
        (vec![1.0, 1.0_f64.next_up()], 60),
        (vec![0.0, 0.0_f64.next_up()], 60),
        (vec![f64::MAX], 60),
    ] {
        let len = values.len();
        let single = values.len() == 1;
        let array: ArrayRef = Arc::new(Float64Array::from(values));
        let result = verify_bins(Fixture::all(&array), bins);
        assert_eq!(result.histogram.counts, vec![1; len]);
        assert!((result.histogram.hi.unwrap() - result.histogram.lo.unwrap()).is_finite());
        if single {
            let extrema = result.histogram.extrema.as_ref().unwrap();
            assert_eq!(extrema.min, format!("{:.0}", f64::MAX));
            assert_eq!(extrema.max, extrema.min);
        }
    }
}

#[test]
fn linear_float_bins_use_the_decimal_grid_for_counts_and_filters() {
    let cut = 12.6_f64;
    let array: ArrayRef = Arc::new(Float64Array::from(vec![
        10.23,
        cut.next_down(),
        cut,
        cut.next_up(),
        19.2,
    ]));
    let result = verify_bins(Fixture::all(&array), 40);
    assert_eq!(result.histogram.lo, Some(10.2));
    let index = result
        .ranges
        .iter()
        .position(|range| {
            range
                .min
                .as_ref()
                .is_some_and(|min| min.axis_value() == cut)
        })
        .unwrap();
    assert_eq!(result.histogram.counts[index - 1..=index], [1, 2]);
    assert_eq!(
        result.ranges[index].min.as_ref().unwrap().filter_text(),
        "12.6"
    );
    assert_eq!(
        result.ranges[index - 1].max.as_ref().unwrap().axis_value(),
        cut.next_down()
    );
}

#[test]
fn evenly_spread_values_fill_every_bin_equally() {
    const DAY: i64 = 86_400_000_000;
    let tenths = |count: i32| (0..count).map(|n| f64::from(n) / 10.0);
    let microseconds = |values: Vec<i64>| -> ArrayRef {
        Arc::new(arrow::array::TimestampMicrosecondArray::from(values))
    };
    let cents = |values: Vec<i128>| -> ArrayRef {
        Arc::new(
            Decimal128Array::from(values)
                .with_precision_and_scale(12, 2)
                .unwrap(),
        )
    };
    // Each column repeats 60 values that its type could space more closely,
    // except where the name says otherwise.
    let columns: [(&str, ArrayRef, u64); 11] = [
        ("integers", Arc::new(Int64Array::from_iter_values(0..60)), 2),
        (
            "multiples of five",
            Arc::new(Int64Array::from_iter_values((0..60).map(|n| n * 5))),
            2,
        ),
        (
            "whole floats",
            Arc::new(Float64Array::from_iter_values((0..60).map(f64::from))),
            2,
        ),
        (
            "tenths",
            Arc::new(Float64Array::from_iter_values(tenths(60))),
            2,
        ),
        (
            "tenths in f32",
            Arc::new(Float32Array::from_iter_values(
                tenths(60).map(|value| value as f32),
            )),
            2,
        ),
        // One more value than bins: the maximum must not join the last tenth.
        (
            "41 tenths",
            Arc::new(Float64Array::from_iter_values(tenths(41))),
            2,
        ),
        // Fewer values than bins get one bin each.
        (
            "10 tenths",
            Arc::new(Float64Array::from_iter_values(tenths(10))),
            1,
        ),
        (
            "dollars in cents",
            cents((0..60).map(|n| n * 100).collect()),
            2,
        ),
        (
            "days in microseconds",
            microseconds((0..60).map(|n| n * DAY).collect()),
            2,
        ),
        (
            "quarter hours in microseconds",
            microseconds((0..96).map(|n| n * DAY / 96).collect()),
            3,
        ),
        (
            "weeks in days",
            Arc::new(Date32Array::from_iter_values((0..60).map(|n| n * 7))),
            2,
        ),
    ];
    for (name, array, values_per_bin) in columns {
        let result = verify_bins(Fixture::all(&array), 40);
        let counts = &result.histogram.counts;
        let (last, whole) = counts.split_last().unwrap();
        assert!(counts.len() <= 40, "{name}: {counts:?}");
        assert!(
            whole.iter().all(|&count| count == values_per_bin),
            "{name}: {counts:?}"
        );
        assert!((1..=values_per_bin).contains(last), "{name}: {counts:?}");
        assert!(result.histogram.bin_edges.is_empty());
    }
}

#[test]
fn a_few_finer_values_do_not_skew_the_bins_of_coarser_ones() {
    // Whole dollars with one price in cents, stored as floats and as cents.
    let dollars = (0..60).map(f64::from).chain([7.31]);
    let columns: [ArrayRef; 2] = [
        Arc::new(Float64Array::from_iter_values(dollars.clone())),
        Arc::new(
            Decimal128Array::from_iter_values(dollars.map(|value| (value * 100.0).round() as i128))
                .with_precision_and_scale(12, 2)
                .unwrap(),
        ),
    ];
    for array in columns {
        let mut expected = vec![2; 30];
        expected[3] = 3;
        let result = verify_bins(Fixture::all(&array), 40);
        assert_eq!(result.histogram.counts, expected);
    }
}

#[test]
fn continuous_values_can_use_every_requested_bin() {
    // The maximum lies on the last edge, and a bin of its own would exceed the limit.
    let array: ArrayRef = Arc::new(Float64Array::from(vec![0.0, 0.123, 9.5, 10.0]));
    let result = verify_bins(Fixture::all(&array), 10);
    assert_eq!(result.histogram.counts, [2, 0, 0, 0, 0, 0, 0, 0, 0, 2]);
    assert_eq!(
        (result.histogram.lo, result.histogram.hi),
        (Some(0.0), Some(10.0))
    );
}

#[test]
fn narrow_float_cuts_read_as_decimals_and_filter_by_the_stored_value() {
    let array: ArrayRef = Arc::new(Float32Array::from_iter_values(
        (0..60).map(|n| n as f32 / 10.0),
    ));
    let result = verify_bins(Fixture::all(&array), 40);
    let min = result.ranges[7].min.as_ref().unwrap();
    assert_eq!(min.display(), "1.4");
    assert_eq!(min.filter_text(), f64::from(1.4_f32).to_string());
}

#[test]
fn omitted_charts_and_empty_facets_are_explicit() {
    let arrays: Vec<ArrayRef> = vec![
        Arc::new(Int64Array::from(vec![None])),
        Arc::new(
            DictionaryArray::<Int8Type>::try_new(
                Int8Array::from(vec![0]),
                Arc::new(Int64Array::from(vec![1])),
            )
            .unwrap(),
        ),
    ];
    for array in arrays {
        let all = Fixture::all(&array);
        assert!(
            filter_distribution(all.view(), positive_bins(60), AxisScale::Linear)
                .unwrap()
                .is_none()
        );
    }
    let array: ArrayRef = Arc::new(Int64Array::from_iter_values(0..100));
    let empty = Fixture::new(&array, vec![]);
    assert!(
        filter_distribution(empty.view(), positive_bins(60), AxisScale::Linear)
            .unwrap()
            .is_none()
    );
    let histogram = counts(empty.view(), 60).unwrap();
    assert!(histogram.counts.is_empty());
}
