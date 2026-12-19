use std::sync::Arc;

use gewu_core::{Dataset, HistogramAxis, HistogramExtrema};

use super::{
    AxisScale, Histogram, RangeBounds, bin_interval, histogram_label, histogram_peak_label,
    middle_tick,
};

fn ranges(values: &str) -> Vec<RangeBounds> {
    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), format!("value\n{values}\n")).unwrap();
    let dataset = Arc::new(Dataset::open(file.path()).unwrap());
    let id = dataset.column_id("value").unwrap();
    dataset
        .unfiltered()
        .distribution_with_ranges(id, 3, AxisScale::Linear)
        .unwrap()
        .ranges
}

#[test]
fn floating_histogram_hints_use_the_real_exclusive_cut() {
    let ranges = ranges("15.2\n15.8");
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

#[test]
fn large_histogram_tick_and_endpoint_labels_agree() {
    let histogram = Histogram {
        scale: AxisScale::Linear,
        lo: Some(0.),
        hi: Some(2_000_000.),
        extrema: Some(HistogramExtrema {
            min: "0".into(),
            max: "1999999".into(),
            axis: HistogramAxis::Number {
                min: 0.,
                max: 1999999.,
            },
        }),
        integer: true,
        counts: vec![1_000_000; 2],
        bin_edges: Vec::new(),
        non_positive_count: 0,
        infinite_count: 0,
    };
    assert_eq!(middle_tick(&histogram), Some((0.5, "1,000,000".into())),);
    assert_eq!(histogram_label("1999999"), "1,999,999");
    assert_eq!(histogram_label("-1200.5"), "-1,200.5");
    assert_eq!(histogram_peak_label(50_000, false), "max 50,000");
    assert_eq!(histogram_peak_label(50_000, true), "max 50,000 · log");
}
