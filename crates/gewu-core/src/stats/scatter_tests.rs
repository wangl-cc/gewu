use std::sync::Arc;

use arrow::array::{Date32Array, Float64Array, Int64Array, StringArray, TimestampNanosecondArray};

use super::*;
use crate::TimeUnit;

#[test]
fn exact_labels_follow_the_sample_after_the_source_is_released() {
    let values: ArrayRef = Arc::new(TimestampNanosecondArray::from(vec![
        0,
        1_700_000_000_000_000_001,
        1_700_000_000_000_000_002,
    ]));
    let source = Arc::downgrade(&values);
    let sample = analyze(
        None,
        &values,
        RowSlice::Selected(&[2, 1]),
        2,
        AxisScale::Linear,
        AxisScale::Linear,
    )
    .unwrap();
    drop(values);
    assert!(source.upgrade().is_none());
    assert!(sample.x_is_source_row());
    assert_eq!(sample.x_label(0), "1");
    assert_eq!(sample.points()[0].y, sample.points()[1].y);
    assert_eq!(sample.y_label(0), "2023-11-14T22:13:20.000000001");
    assert_eq!(sample.y_label(1), "2023-11-14T22:13:20.000000002");
}

#[test]
fn clock_and_duration_coordinates_retain_their_domains() {
    let clock: ArrayRef = Arc::new(arrow::array::Time64NanosecondArray::from(vec![
        32_400_000_000_000,
    ]));
    let elapsed: ArrayRef = Arc::new(arrow::array::DurationMillisecondArray::from(vec![3_000]));
    let sample = analyze(
        Some(&clock),
        &elapsed,
        RowSlice::all(1),
        8,
        AxisScale::Linear,
        AxisScale::Linear,
    )
    .unwrap();
    let point = sample.points()[0];
    assert_eq!(sample.x_domain.plot_value(point.x), 9. * 3600.);
    assert_eq!(sample.y_domain.plot_value(point.y), 3.);
    assert_eq!(sample.x_domain, NumericDomain::Clock {
        unit: TimeUnit::Nanosecond
    });
    assert_eq!(sample.y_domain, NumericDomain::Duration {
        unit: TimeUnit::Millisecond
    });
}

#[test]
fn date_and_timestamp_coordinates_share_unix_seconds() {
    let day = NumericDomain::Date {
        unit: TimeUnit::Day,
    }
    .plot_value(19723.);
    assert_eq!(day, 1704067200.);
    assert_eq!(
        NumericDomain::DateTime {
            unit: TimeUnit::Millisecond
        }
        .plot_value(1704067200123.),
        1704067200.123
    );
}

#[test]
fn axis_kinds_describe_the_snapshot_even_without_points() {
    let dates: ArrayRef = Arc::new(Date32Array::from(vec![1]));
    let timestamps: ArrayRef = Arc::new(TimestampNanosecondArray::from(vec![0]));
    let result = analyze(
        Some(&dates),
        &timestamps,
        RowSlice::Selected(&[]),
        8,
        AxisScale::Linear,
        AxisScale::Linear,
    )
    .unwrap();
    assert!(result.points().is_empty());
    assert_eq!(result.x_domain, NumericDomain::Date {
        unit: TimeUnit::Day
    });
    assert_eq!(result.y_domain, NumericDomain::DateTime {
        unit: TimeUnit::Nanosecond
    });
    let result = analyze(
        None,
        &dates,
        RowSlice::all(1),
        8,
        AxisScale::Linear,
        AxisScale::Linear,
    )
    .unwrap();
    assert_eq!(result.x_domain, NumericDomain::Number);
    assert_eq!((result.points()[0].x, result.points()[0].y), (0.0, 1.0));
    for (x, y) in [
        (AxisScale::Log10, AxisScale::Linear),
        (AxisScale::Linear, AxisScale::Log10),
    ] {
        assert!(matches!(
            analyze(None, &dates, RowSlice::all(1), 8, x, y),
            Err(crate::Error::Analysis(
                crate::AnalysisError::UnsupportedType { .. }
                    | crate::AnalysisError::UnsupportedAxisScale { .. }
            ))
        ));
    }
}

#[test]
fn log_axes_classify_pairs_independently_and_keep_original_values() {
    let x: ArrayRef = Arc::new(Float64Array::from(vec![
        None,
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(0.0),
        Some(3.0),
        Some(-1.0),
        Some(2.0),
        Some(4.0),
    ]));
    let y: ArrayRef = Arc::new(Float64Array::from(vec![
        Some(1.0),
        Some(1.0),
        Some(1.0),
        Some(-1.0),
        Some(2.0),
        Some(-2.0),
        Some(0.0),
        None,
    ]));
    for (xs, ys, eligible, excluded) in [
        (AxisScale::Linear, AxisScale::Linear, 4, 0),
        (AxisScale::Log10, AxisScale::Linear, 2, 2),
        (AxisScale::Linear, AxisScale::Log10, 1, 3),
        (AxisScale::Log10, AxisScale::Log10, 1, 3),
    ] {
        let result = analyze(Some(&x), &y, RowSlice::all(8), 8, xs, ys).unwrap();
        assert_eq!(
            (result.eligible_rows, result.non_positive_rows),
            (eligible, excluded)
        );
        let index = result
            .points()
            .iter()
            .position(|p| p.source_row == crate::SourceRow(4))
            .unwrap();
        let point = result.points()[index];
        assert_eq!((point.x, point.y), (3.0, 2.0));
        assert_eq!(
            (
                result.x_label(index).as_str(),
                result.y_label(index).as_str()
            ),
            ("3.0", "2.0")
        );
    }
}

#[test]
fn log_domain_is_applied_before_bounded_sampling() {
    let array: ArrayRef = Arc::new(Int64Array::from_iter_values(
        (0..1000).map(|r| if r >= 990 { r } else { -1 }),
    ));
    let make = |rows: RowSlice<'_>| {
        analyze(None, &array, rows, 5, AxisScale::Linear, AxisScale::Log10).unwrap()
    };
    let result = make(RowSlice::all(1000));
    assert_eq!((result.eligible_rows, result.non_positive_rows), (10, 990));
    assert!(result.eligible_rows > result.points().len() as u64);
    assert_eq!(result.points().len(), 5);
    assert!(
        result
            .points()
            .iter()
            .all(|p| p.source_row.0 >= 990 && p.y >= 990.0)
    );
    let ids = |r: ScatterResult| {
        r.points()
            .iter()
            .map(|p| p.source_row.0)
            .collect::<Vec<_>>()
    };
    let rev: Vec<u32> = (0..1000).rev().collect();
    assert_eq!(ids(result), ids(make(RowSlice::Selected(&rev))));
    let empty = make(RowSlice::all(990));
    assert_eq!((empty.eligible_rows, empty.non_positive_rows), (0, 990));
    assert!(empty.points().is_empty() && empty.eligible_rows == 0);
}

#[test]
fn scatter_preserves_pairs_filters_invalid_values_and_limits_memory() {
    let x: ArrayRef = Arc::new(Int64Array::from(vec![
        Some(9007199254740993),
        Some(2),
        Some(3),
        None,
        Some(5),
    ]));
    let y: ArrayRef = Arc::new(Float64Array::from(vec![
        1.5,
        f64::NAN,
        f64::INFINITY,
        4.0,
        5.5,
    ]));
    let result = analyze(
        Some(&x),
        &y,
        RowSlice::Selected(&[4, 3, 2, 1, 0]),
        8,
        AxisScale::Linear,
        AxisScale::Linear,
    )
    .unwrap();
    assert_eq!((result.eligible_rows, result.points().len()), (2, 2));
    assert_eq!(
        result
            .points()
            .iter()
            .map(|p| p.source_row.0)
            .collect::<Vec<_>>(),
        [0, 4]
    );
    assert_eq!(result.x_label(0), "9007199254740993");
    assert_eq!((result.points()[0].y, result.points()[1].y), (1.5, 5.5));
    let row_axis = analyze(
        None,
        &y,
        RowSlice::Selected(&[4, 0]),
        8,
        AxisScale::Linear,
        AxisScale::Linear,
    )
    .unwrap();
    assert_eq!(
        (row_axis.points()[1].x, row_axis.x_label(1).as_str()),
        (4.0, "4")
    );
    for limit in [0, MAX_SCATTER_POINTS + 1] {
        assert!(matches!(
            analyze(
                None,
                &y,
                RowSlice::Selected(&[0]),
                limit,
                AxisScale::Linear,
                AxisScale::Linear,
            ),
            Err(crate::Error::Analysis(
                crate::AnalysisError::InvalidScatterLimit { .. }
            ))
        ));
    }
    let text: ArrayRef = Arc::new(StringArray::from(vec!["bad"]));
    assert!(matches!(
        analyze(
            None,
            &text,
            RowSlice::all(1),
            1,
            AxisScale::Linear,
            AxisScale::Linear,
        ),
        Err(crate::Error::Analysis(
            crate::AnalysisError::UnsupportedType { .. }
        ))
    ));
    let many: ArrayRef = Arc::new(Int64Array::from_iter_values(0..20000));
    let sample =
        |rows: RowSlice<'_>| analyze(None, &many, rows, 64, AxisScale::Linear, AxisScale::Linear);
    let first = sample(RowSlice::all(20000)).unwrap();
    let rev: Vec<u32> = (0..20000).rev().collect();
    let reversed = sample(RowSlice::Selected(&rev)).unwrap();
    assert!(first.eligible_rows > first.points().len() as u64);
    assert_eq!((first.eligible_rows, first.points().len()), (20000, 64));
    assert_eq!(
        first
            .points()
            .iter()
            .map(|p| p.source_row.0)
            .collect::<Vec<_>>(),
        reversed
            .points()
            .iter()
            .map(|p| p.source_row.0)
            .collect::<Vec<_>>()
    );
}
