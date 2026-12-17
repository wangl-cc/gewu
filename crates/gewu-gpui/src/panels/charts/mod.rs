//! Charts drawn for the Inspector and the filter editor: histograms and the scatter plot.
mod axis;
mod histogram;
mod labels;
mod options;
mod scatter;

use gewu_core::{AxisScale, Histogram, RangeBounds};
use gpui_kit::*;
pub(super) use histogram::{BinStyle, HistogramPlot, histogram};
pub(super) use labels::significant_digits;
pub(super) use options::{BinChoices, HistogramDisplay};
pub(super) use scatter::ScatterChart;
pub use scatter::scatter_data_bounds;

use crate::ui::style::RoleStyles;

/// The filter preview and the initial Inspector distribution share a bin count.
pub(super) const DEFAULT_BINS: u32 = 40;

pub(super) fn toggle_scale(scale: AxisScale) -> AxisScale {
    match scale {
        AxisScale::Linear => AxisScale::Log10,
        AxisScale::Log10 => AxisScale::Linear,
    }
}

pub(super) fn bin_interval(ranges: &[RangeBounds], index: usize, floating_point: bool) -> String {
    let bounds = &ranges[index];
    if floating_point
        && let Some(upper) = &bounds.max
        && let Some(cut) = ranges.get(index + 1).and_then(|next| next.min.as_ref())
        && cut.axis_value().next_down() == upper.axis_value()
    {
        // The next bin starts at the true cut. Showing it exclusively avoids exposing
        // the float predecessor that encodes this same interval in a filter.
        return match &bounds.min {
            Some(lower) => format!("[{}, {})", lower.display(), cut.display()),
            None => format!("< {}", cut.display()),
        };
    }
    match (&bounds.min, &bounds.max) {
        (Some(a), Some(b)) if a.display() == b.display() => a.display().to_owned(),
        (Some(a), Some(b)) => format!("{} – {}", a.display(), b.display()),
        (Some(a), None) => format!("≥ {}", a.display()),
        (None, Some(b)) => format!("≤ {}", b.display()),
        (None, None) => "All plotted values".into(),
    }
}

fn histogram_peak_label(peak: u64, log_counts: bool) -> String {
    format!(
        "max {}{}",
        crate::ui::messages::format_count(peak),
        if log_counts { " · log" } else { "" }
    )
}

fn histogram_tick(label: String) -> impl IntoElement {
    use gpui_kit::base::TestTextExt;
    let text = SharedString::from(label);
    text.clone().test_text(text)
}

fn histogram_axis(h: &Histogram) -> Div {
    let mut axis = div().flex().flex_col().gap_1().text_secondary();
    if let (Some(a), Some(b)) = (&h.min_label, &h.max_label) {
        let endpoints = labels::endpoints(a, b);
        let lower = histogram_tick(histogram_label(&endpoints.lower));
        // Integer plot edges span min..max+1. Compare the exact labels before compaction.
        if a == b {
            return axis.items_center().child(lower).children(endpoints.context);
        }
        axis = axis.child(
            div()
                .relative()
                .flex()
                .justify_between()
                .child(lower)
                .child(histogram_tick(histogram_label(&endpoints.upper)))
                .children(middle_tick(h, a, b).map(|(at, text)| {
                    div()
                        .absolute()
                        .left(relative(at))
                        .ml(px(-44.))
                        .w(px(88.))
                        .text_center()
                        .truncate()
                        .child(histogram_tick(text))
                })),
        );
        if let Some(context) = endpoints.context {
            axis = axis.child(context);
        }
    }
    axis
}

fn middle_tick(h: &Histogram, minimum: &str, maximum: &str) -> Option<(f32, String)> {
    let (low, high) = (h.lo?, h.hi?);
    // Histogram coordinates for dates and times use native units. Keep those labels in
    // their original format until the chart can format positions in that same unit.
    let (min_value, max_value) = (minimum.parse::<f64>().ok()?, maximum.parse::<f64>().ok()?);
    let span = high - low;
    if min_value >= max_value || !span.is_finite() || span <= 0. {
        return None;
    }
    let tick = if h.scale == AxisScale::Log10 {
        (low + span / 2.).round()
    } else {
        axis::numeric_ticks(low, high, 4, h.integer)
            .into_iter()
            .min_by(|a, b| {
                (a - low - span / 2.)
                    .abs()
                    .total_cmp(&(b - low - span / 2.).abs())
            })?
    };
    let fraction = ((tick - low) / span) as f32;
    if !(0.3..=0.7).contains(&fraction) {
        return None;
    }
    let value = if h.scale == AxisScale::Log10 {
        10f64.powf(tick)
    } else {
        tick
    };
    (min_value < value && value < max_value).then(|| {
        let mut label = value.to_string();
        if value.fract() != 0. && label.len() > 12 {
            // Axis coordinates are approximate, and generating a tick can introduce a
            // floating-point tail. Keep ordinary tick labels clear of that noise.
            label = significant_digits(value, 12);
        }
        (fraction, histogram_label(&label))
    })
}

fn histogram_label(text: &str) -> String {
    if text.len() <= 12 {
        crate::ui::messages::format_grouped_number(text)
    } else {
        labels::compact(text)
    }
}

#[cfg(test)]
mod histogram_labels_tests;
