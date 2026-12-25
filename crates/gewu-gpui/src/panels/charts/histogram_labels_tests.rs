use std::sync::Arc;

use gewu_core::{Dataset, HistogramExtrema, NumericDomain};
use gpui_kit::{Pixels, px};

use super::{
    AxisScale, Histogram, RangeBounds, bin_interval, fitting_ticks, histogram_label,
    histogram_peak_label, round_ticks,
};

fn ranges(values: &str) -> Vec<RangeBounds> {
    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), format!("value\n{values}\n")).unwrap();
    let dataset = Arc::new(Dataset::open(file.path()).unwrap());
    let id = dataset.column_id("value").unwrap();
    dataset
        .unfiltered()
        .distribution(id, 3, AxisScale::Linear)
        .unwrap()
        .ranges
}

#[test]
fn floating_histogram_hints_use_the_real_exclusive_cut() {
    let ranges = ranges("15.2\n15.71");
    assert_eq!(bin_interval(&ranges, 0, true), "< 15.4");
    assert_eq!(bin_interval(&ranges, 1, true), "[15.4, 15.6)");
    assert_eq!(bin_interval(&ranges, 2, true), "≥ 15.6");
    assert_eq!(
        bin_interval(&ranges[..2], 1, true),
        format!("15.4 – {}", 15.6_f64.next_down()),
    );
}

#[test]
fn integral_histogram_hints_keep_inclusive_bounds() {
    let ranges = ranges("0\n149999");
    assert_eq!(bin_interval(&ranges, 0, false), "≤ 49999");
    assert_eq!(bin_interval(&ranges, 1, false), "50000 – 99999");
}

fn histogram(plot: [f64; 2], data: [f64; 2], scale: AxisScale) -> Histogram {
    Histogram {
        scale,
        lo: Some(plot[0]),
        hi: Some(plot[1]),
        extrema: Some(HistogramExtrema {
            min: data[0].to_string(),
            max: data[1].to_string(),
            domain: NumericDomain::Number,
            coordinates: data,
        }),
        integer: data.iter().all(|value| value.fract() == 0.),
        counts: vec![1; 2],
        bin_edges: Vec::new(),
        non_positive_count: 0,
        infinite_count: 0,
    }
}

#[test]
fn histogram_ticks_are_round_and_evenly_spaced_between_the_extremes() {
    let labels = |histogram| {
        round_ticks(&histogram, 5)
            .into_iter()
            .map(|(_, label)| label)
            .collect::<Vec<_>>()
    };
    let linear = histogram([10.2, 19.4], [10.2, 19.2], AxisScale::Linear);
    assert_eq!(labels(linear), ["12", "14", "16", "18"]);
    let logarithmic = histogram([0., 4.], [1., 10_000.], AxisScale::Log10);
    assert_eq!(labels(logarithmic), ["10", "100", "1,000"]);
}

#[test]
fn histogram_ticks_leave_room_for_both_ends_and_each_other() {
    let spans = |starts: &[f32], width: f32| -> Vec<std::ops::Range<Pixels>> {
        starts.iter().map(|&x| px(x)..px(x + width)).collect()
    };
    let clear = px(40.)..px(160.);
    let fitting = |spans: &[_]| fitting_ticks(spans, clear.clone(), px(200.));
    // The outer two would touch the labels at the ends.
    assert_eq!(
        fitting(&spans(&[30., 65., 100., 135., 150.], 20.)),
        Some(1..4)
    );
    // Neighbors need a gap as well.
    assert_eq!(fitting(&spans(&[50., 75., 100.], 20.)), None);
    // A single tick only reads as part of a scale in the middle.
    assert_eq!(fitting(&spans(&[90.], 20.)), Some(0..1));
    assert_eq!(fitting(&spans(&[60.], 20.)), None);
    assert_eq!(fitting(&[]), None);
}

#[test]
fn large_histogram_tick_and_endpoint_labels_agree() {
    let histogram = histogram([0., 2_000_000.], [0., 1_999_999.], AxisScale::Linear);
    assert_eq!(round_ticks(&histogram, 3), [(0.5, "1,000,000".into())]);
    assert_eq!(histogram_label("1999999"), "1,999,999");
    assert_eq!(histogram_label("-1200.5"), "-1,200.5");
    assert_eq!(histogram_peak_label(50_000, false), "Peak 50,000 rows");
    assert_eq!(histogram_peak_label(1, false), "Peak 1 row");
    assert_eq!(histogram_peak_label(50_000, true), "Peak 50,000 rows · log");
}
