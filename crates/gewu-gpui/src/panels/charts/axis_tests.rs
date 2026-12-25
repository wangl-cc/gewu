use gewu_core::TimeUnit;

use super::*;

fn tick_labels(values: [f64; 2], kind: NumericDomain, scale: AxisScale) -> Vec<String> {
    Axis::for_points(&values, |i| values[i].to_string(), kind, scale, false, 4)
        .unwrap()
        .ticks(0)
        .iter()
        .map(|t| t.label.clone())
        .collect()
}

#[test]
fn interior_ticks_do_not_request_unused_exact_labels() {
    let axis = Axis::for_points(
        &[3., 93.],
        |_| panic!("only interior ticks are drawn"),
        NumericDomain::Number,
        AxisScale::Linear,
        false,
        4,
    )
    .unwrap();
    assert_eq!(axis.ticks(0).len(), 4);
}

#[test]
fn close_numeric_ticks_remain_distinct_and_in_order() {
    let labels = tick_labels([9_999.8, 10_000.1], NumericDomain::Number, AxisScale::Log10);
    assert!(labels[0].parse::<f64>().unwrap() < labels[1].parse::<f64>().unwrap());
    assert_eq!(
        tick_labels([10010., 10013.], NumericDomain::Number, AxisScale::Linear),
        ["10010", "10011", "10012", "10013"]
    );
    for scale in [AxisScale::Linear, AxisScale::Log10] {
        let labels = tick_labels(
            [1.00000000000001, 1.00000000000004],
            NumericDomain::Number,
            scale,
        );
        assert!(labels.len() >= 2);
        assert!(
            labels
                .iter()
                .map(|s| s.parse::<f64>().unwrap())
                .is_sorted_by(|a, b| a < b)
        );
    }
}

#[test]
fn clock_ticks_and_elapsed_seconds_do_not_mix_with_native_labels() {
    let clock = NumericDomain::Clock {
        unit: TimeUnit::Nanosecond,
    };
    let bounds = [32_400e9, 36_000e9].map(|v| clock.plot_value(v));
    assert_eq!(tick_labels(bounds, clock, AxisScale::Linear), [
        "09:00", "09:20", "09:40", "10:00"
    ]);
    let elapsed = NumericDomain::Duration {
        unit: TimeUnit::Millisecond,
    };
    let values = [0., 3000.].map(|v| elapsed.plot_value(v));
    let axis = Axis::for_points(
        &values,
        |_| unreachable!(),
        elapsed,
        AxisScale::Linear,
        false,
        4,
    )
    .unwrap();
    assert_eq!(axis.context.as_deref(), Some("s"));
    assert_eq!(
        axis.ticks(0)
            .iter()
            .map(|t| t.label.clone())
            .collect::<Vec<_>>(),
        ["0", "1", "2", "3"]
    );
}

#[test]
fn a_calendar_day_has_no_clock_or_time_zone() {
    for unit in [TimeUnit::Day, TimeUnit::Millisecond] {
        let kind = NumericDomain::Date { unit };
        let axis = Axis::for_points(
            &[1704067200.],
            |_| unreachable!(),
            kind,
            AxisScale::Linear,
            false,
            4,
        )
        .unwrap();
        assert_eq!(axis.ticks(0)[0].label, "2024-01-01");
        assert_eq!(axis.context, None);
    }
}

#[test]
fn timestamp_ticks_use_the_distance_between_ticks() {
    let kind = NumericDomain::DateTime {
        unit: TimeUnit::Second,
    };
    assert_eq!(tick_labels([0., 60.], kind, AxisScale::Linear), [
        "00:00:00", "00:00:20", "00:00:40", "00:01:00"
    ]);
    for values in [[0., 1e-9], [0., 1.], [86_370., 86_430.], [
        1_735_689_570.,
        1_735_689_630.,
    ]] {
        let ticks = tick_labels(values, kind, AxisScale::Linear);
        assert!(ticks.len() >= 2);
        assert!(ticks.iter().is_sorted_by(|a, b| a < b), "{ticks:?}");
    }
    assert_eq!(
        tick_labels(
            [0., 86_400.],
            NumericDomain::Date {
                unit: TimeUnit::Day
            },
            AxisScale::Linear
        ),
        ["01-01", "01-02"]
    );
}

#[test]
fn numeric_ticks_use_decimal_intervals_without_losing_extreme_domains() {
    assert_eq!(numeric_ticks(3., 93., 4, false), [20., 40., 60., 80.]);
    assert_eq!(numeric_ticks(-9., 21., 4, false), [0., 10., 20.]);
    assert_eq!(numeric_ticks(3., 4., 4, true), [3., 4.]);
    assert_eq!(numeric_ticks(-f64::MAX, f64::MAX, 3, false), [
        -f64::MAX,
        f64::MAX
    ]);
}
#[test]
fn log_ticks_stay_in_original_units_and_row_labels_respect_the_base() {
    assert_eq!(logarithmic_ticks(1e-4, 1e10, 3), [1e-4, 1e3, 1e10]);
    for (lo, hi) in [(2., 3.), (7., 7.), (f64::from_bits(1), f64::MAX)] {
        let ticks = logarithmic_ticks(lo, hi, 4);
        assert!(
            !ticks.is_empty()
                && ticks.len() <= 4
                && ticks.iter().all(|v| v.is_finite() && *v >= lo && *v <= hi)
        );
    }
    let x = Axis::for_points(
        &[0., 1.],
        |i| i.to_string(),
        NumericDomain::Number,
        AxisScale::Linear,
        true,
        3,
    )
    .unwrap();
    assert_eq!(x.ticks(0)[0].label, "0");
    assert_eq!(x.ticks(1)[0].label, "1");
}

#[test]
fn row_ticks_are_round_in_the_numbering_on_display() {
    let rows = Axis::for_points(
        &[0., 95.],
        |i| i.to_string(),
        NumericDomain::Number,
        AxisScale::Linear,
        true,
        4,
    )
    .unwrap();
    let labels = |base| {
        rows.ticks(base)
            .iter()
            .map(|tick| tick.label.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(0), ["0", "20", "40", "60", "80"]);
    assert_eq!(labels(1), ["20", "40", "60", "80"]);
    // Row 20 is the twentieth of 96 points.
    assert_eq!(rows.ticks(1)[0].fraction, 19. / 95.);
}

#[test]
fn log_ticks_within_two_decades_are_round_values() {
    let labels = |lo, hi| tick_labels([lo, hi], NumericDomain::Number, AxisScale::Log10);
    assert_eq!(labels(10.2, 19.2), ["12", "14", "16", "18"]);
    assert_eq!(labels(2., 3.), ["2", "2.5", "3"]);
    assert_eq!(labels(3., 60.), ["5", "10", "20", "50"]);
    assert_eq!(labels(1.1, 99.), ["2", "10", "50"]);
    assert_eq!(labels(0.03, 0.6), ["0.05", "0.1", "0.2", "0.5"]);
    assert_eq!(labels(10010., 10013.), ["10010", "10011", "10012", "10013"]);
}

#[test]
fn log_ticks_format_ordinary_magnitudes_without_scientific_notation() {
    let decades = Axis::for_points(
        &[1., 1000.],
        |i| ["1", "1000"][i].to_owned(),
        NumericDomain::Number,
        AxisScale::Log10,
        false,
        4,
    )
    .unwrap();
    assert_eq!(
        decades
            .ticks(0)
            .iter()
            .map(|t| t.label.clone())
            .collect::<Vec<_>>(),
        ["1", "10", "100", "1000"]
    );

    let extreme = Axis::for_points(
        &[1e-4, 1e10],
        |i| ["1e-4", "1e10"][i].to_owned(),
        NumericDomain::Number,
        AxisScale::Log10,
        false,
        3,
    )
    .unwrap();
    assert_eq!(
        extreme
            .ticks(0)
            .iter()
            .map(|t| t.label.clone())
            .collect::<Vec<_>>(),
        ["1e-4", "1000", "1e10"]
    );
}
