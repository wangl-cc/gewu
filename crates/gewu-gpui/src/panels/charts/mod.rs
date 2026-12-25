//! Charts drawn for the Inspector and the filter editor: histograms and the scatter plot.
mod axis;
mod histogram;
mod labels;
mod options;
mod scatter;

use std::ops::Range;

use gewu_core::{AxisScale, Histogram, NumericDomain, RangeBounds};
use gpui_kit::*;
pub(super) use histogram::{BinStyle, HistogramPlot, histogram};
pub(super) use labels::significant_digits;
pub(super) use options::{BinChoices, HistogramDisplay};
pub(super) use scatter::ScatterChart;
pub use scatter::scatter_data_bounds;

use crate::{theme::metrics, ui::style::RoleStyles};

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

/// Name the height of the tallest bar, which stands in for a vertical axis.
fn histogram_peak_label(peak: u64, log_counts: bool) -> String {
    format!(
        "Peak {}{}",
        crate::counted(peak, "row"),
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
    if let Some(extrema) = &h.extrema {
        let endpoints = labels::endpoints(extrema.domain, &extrema.min, &extrema.max);
        let ends = [&endpoints.lower, &endpoints.upper].map(|label| label.clone().into());
        let lower = histogram_tick(endpoints.lower);
        // Integer plot edges span min..max+1. Compare the exact labels before compaction.
        if extrema.min == extrema.max {
            return axis.items_center().child(lower).children(endpoints.context);
        }
        axis = axis.child(
            div()
                .relative()
                .flex()
                .justify_between()
                .child(lower)
                .child(histogram_tick(endpoints.upper))
                .child(interior_ticks(h, ends)),
        );
        if let Some(context) = endpoints.context {
            axis = axis.child(context);
        }
    }
    axis
}

/// The space between neighboring labels on an axis.
const TICK_GAP: Pixels = px(8.);

/// Draw evenly spaced round values between the labels at both ends. Only painting knows how
/// many fit.
fn interior_ticks(h: &Histogram, ends: [SharedString; 2]) -> impl IntoElement + use<> {
    let candidates: Vec<_> = (2..=5).rev().map(|count| round_ticks(h, count)).collect();
    canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| {
            let style = window.text_style();
            let shape = |text: SharedString| {
                let run = style.to_run(text.len());
                window
                    .text_system()
                    .shape_line(text, metrics::TEXT_SECONDARY, &[run], None)
            };
            let [lower, upper] = ends.map(|text| shape(text).width);
            let clear = lower + TICK_GAP..bounds.size.width - upper - TICK_GAP;
            let ticks = candidates.into_iter().find_map(|ticks| {
                let placed: Vec<_> = ticks
                    .into_iter()
                    .map(|(at, label)| {
                        let line = shape(label.into());
                        (bounds.size.width * at - line.width / 2., line)
                    })
                    .collect();
                let spans: Vec<_> = placed.iter().map(|(x, line)| *x..*x + line.width).collect();
                let shown = fitting_ticks(&spans, clear.clone(), bounds.size.width)?;
                Some(placed.into_iter().skip(shown.start).take(shown.len()))
            });
            for (x, line) in ticks.into_iter().flatten() {
                let at = bounds.origin + point(x, px(0.));
                let _ = line.paint(at, bounds.size.height, TextAlign::Left, None, window, cx);
            }
        },
    )
    .absolute()
    .inset_0()
}

/// The ticks that stay clear of both ends, if they also stay clear of each other. One tick
/// alone has no neighbor to show the interval, so it has to mark the middle.
fn fitting_ticks(
    spans: &[Range<Pixels>],
    clear: Range<Pixels>,
    width: Pixels,
) -> Option<Range<usize>> {
    let start = spans.partition_point(|span| span.start < clear.start);
    let end = spans.partition_point(|span| span.end <= clear.end);
    let shown = spans.get(start..end).filter(|shown| !shown.is_empty())?;
    let fits = match shown {
        [only] => ((only.start + only.end) / 2. - width / 2.).abs() <= width * 0.1,
        _ => shown
            .windows(2)
            .all(|pair| pair[0].end + TICK_GAP <= pair[1].start),
    };
    fits.then_some(start..end)
}

/// Round values strictly inside the data's extremes, as fractions of the plot's width.
fn round_ticks(h: &Histogram, count: usize) -> Vec<(f32, String)> {
    let (Some(low), Some(high), Some(extrema)) = (h.lo, h.hi, &h.extrema) else {
        return Vec::new();
    };
    let [min, max] = extrema.coordinates;
    let span = high - low;
    if extrema.domain != NumericDomain::Number || min >= max || !span.is_finite() || span <= 0. {
        return Vec::new();
    }
    // The edges of a logarithmic plot are exponents.
    let logarithmic = h.scale == AxisScale::Log10;
    let values = if logarithmic {
        axis::logarithmic_ticks(10f64.powf(low), 10f64.powf(high), count)
    } else {
        axis::numeric_ticks(low, high, count, h.integer)
    };
    values
        .into_iter()
        .filter(|value| min < *value && *value < max)
        .map(|value| {
            let position = if logarithmic { value.log10() } else { value };
            let mut label = value.to_string();
            if value.fract() != 0. && label.len() > 12 {
                // Axis coordinates are approximate, and generating a tick can introduce a
                // floating-point tail. Keep ordinary tick labels clear of that noise.
                label = significant_digits(value, 12);
            }
            (((position - low) / span) as f32, histogram_label(&label))
        })
        .collect()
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
