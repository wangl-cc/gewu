//! One set of axes, bin geometry, accessible labels and visual cues for both histograms.
//! The filter editor adds its own keyboard and pointer handling to these elements.
use gewu_core::{AxisScale, Histogram};
use gpui_kit::{base, prelude::FluentBuilder, *};

use super::{histogram_axis, histogram_peak_label};
use crate::{
    theme::{GewuPalette, VisualCues},
    ui::{messages::omitted_values, style::RoleStyles},
};

const INSPECTOR_HEIGHT: Pixels = px(96.);
/// Leave a clear margin above the tallest bar. The grid line marks half that height.
const PEAK_HEIGHT: f32 = 0.90;
/// A column with a single value has one bin across the whole plot. Its bar stays a bar,
/// centered over the value's label.
const SINGLE_BAR_WIDTH: Pixels = px(40.);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::panels) enum BinStyle {
    Inspector,
    Brushed,
    Unbrushed,
}

pub(in crate::panels) struct HistogramPlot<'a> {
    data: &'a Histogram,
    log_counts: bool,
    peak: u64,
    colors: GewuPalette,
    cues: VisualCues,
    hairline: Pixels,
}

impl<'a> HistogramPlot<'a> {
    pub(in crate::panels) fn new(
        data: &'a Histogram,
        log_counts: bool,
        window: &Window,
        cx: &App,
    ) -> Self {
        Self {
            data,
            log_counts,
            peak: data.counts.iter().copied().max().unwrap_or(0),
            colors: GewuPalette::get(cx),
            cues: VisualCues::get(cx),
            hairline: px(1. / window.scale_factor()),
        }
    }

    /// Place the header before the bins so its controls precede the plot in the tab order.
    pub(in crate::panels) fn render<E: IntoElement>(
        &self,
        height: Pixels,
        options: Option<base::Popover>,
        draw: impl FnOnce(Div) -> E,
    ) -> Div {
        let data = self.data;
        let has_bins = data.lo.is_some() && data.hi.is_some() && !data.counts.is_empty();
        let peak =
            (has_bins && self.peak > 0).then(|| histogram_peak_label(self.peak, self.log_counts));
        let mut body = div()
            .flex()
            .flex_col()
            .gap_1()
            .font_features(crate::theme::tabular_digits())
            .text_color(self.colors.muted_foreground)
            .text_secondary();
        if options.is_some() || peak.is_some() {
            body = body.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().children(peak))
                    .children(options),
            );
        }
        if has_bins {
            let plot = div()
                .relative()
                .w_full()
                .h(height)
                .border_b(self.hairline)
                .border_color(self.colors.grid)
                .child(
                    div()
                        .absolute()
                        .top(relative(1. - PEAK_HEIGHT / 2.))
                        .w_full()
                        .h(self.hairline)
                        .bg(self.colors.grid),
                );
            body = body.child(draw(plot)).child(histogram_axis(data));
        } else {
            body = body.child(if data.scale == AxisScale::Log10 {
                "No positive finite values to plot"
            } else {
                "No values to plot"
            });
        }
        body.children(omitted_values(data.non_positive_count, data.infinite_count))
    }

    pub(in crate::panels) fn hint(&self, index: usize, interval: String) -> String {
        format!(
            "{interval} · {}",
            crate::counted(self.data.counts[index], "row")
        )
    }

    pub(in crate::panels) fn bin(
        &self,
        index: usize,
        interval: String,
        style: BinStyle,
        show_tooltip: bool,
    ) -> Stateful<Div> {
        let colors = self.colors;
        let count = self.data.counts[index];
        let (start, end) = self.fraction(index);
        let hint = self.hint(index, interval);
        let height = bar_height(count, self.peak, self.log_counts) * PEAK_HEIGHT;
        let group = if style == BinStyle::Inspector {
            "inspector-histogram-bin"
        } else {
            "range-bin"
        };
        let (fill, outline) = match style {
            BinStyle::Inspector | BinStyle::Brushed => (colors.chart_primary, colors.accent_ink),
            BinStyle::Unbrushed => (colors.chart_muted, colors.muted_foreground),
        };
        div()
            .id((group, index))
            .group(group)
            .absolute()
            .left(relative(start))
            .w(relative(end - start))
            .h_full()
            .flex()
            .items_end()
            .justify_center()
            .pr(self.hairline)
            .when(style == BinStyle::Brushed, |bin| bin.bg(colors.brush_fill))
            .role(Role::Image)
            .aria_label(hint.clone())
            .when(show_tooltip, |bin| bin.tooltip(crate::ui::tooltip(hint)))
            .child(
                div()
                    .w_full()
                    .when(self.data.counts.len() == 1, |bar| {
                        bar.max_w(SINGLE_BAR_WIDTH)
                    })
                    .h(relative(height))
                    .rounded_t(px(1.))
                    .bg(fill)
                    .when(style != BinStyle::Brushed && count > 0, |bar| {
                        bar.border(self.cues.unselected_bin_outline)
                            .border_color(outline)
                    })
                    .group_hover(group, move |style| style.bg(colors.chart_primary_hover)),
            )
    }

    pub(in crate::panels) fn fraction(&self, i: usize) -> (f32, f32) {
        let h = self.data;
        let n = h.counts.len();
        if h.bin_edges.len() == n + 1 && h.bin_edges[n] > h.bin_edges[0] {
            let lo = h.bin_edges[0];
            let span = h.bin_edges[n] - lo;
            (
                ((h.bin_edges[i] - lo) / span) as f32,
                ((h.bin_edges[i + 1] - lo) / span) as f32,
            )
        } else {
            (i as f32 / n as f32, (i + 1) as f32 / n as f32)
        }
    }
}

fn bar_height(count: u64, peak: u64, logarithmic: bool) -> f32 {
    if count == 0 || peak == 0 {
        return 0.;
    }
    if logarithmic {
        // Leave the zero baseline empty and keep equal frequency ratios equally spaced.
        ((1. + (count as f64).log10()) / (1. + (peak as f64).log10())) as f32
    } else {
        (count as f64 / peak as f64) as f32
    }
}

pub(in crate::panels) fn histogram(
    histogram: &Histogram,
    log_counts: bool,
    interval: impl Fn(usize) -> String,
    window: &Window,
    cx: &App,
) -> Div {
    let plot = HistogramPlot::new(histogram, log_counts, window, cx);
    plot.render(INSPECTOR_HEIGHT, None, |bars| {
        bars.children((0..histogram.counts.len()).map(|i| {
            plot.bin(i, interval(i), BinStyle::Inspector, true)
                .test_support()
        }))
    })
}

#[cfg(test)]
#[path = "histogram_tests.rs"]
mod tests;
