//! The Inspector's column page: summary metrics, distribution and value sections.
use gpui_kit::prelude::FluentBuilder;

use super::*;
use crate::ui::{button, disclosure, style::RoleStyles};

fn show_storage(col: &ColumnInfo) -> bool {
    if col.technical_type.eq_ignore_ascii_case(&col.display_type) {
        return false;
    }
    !matches!(
        (col.display_type.as_str(), col.technical_type.as_str()),
        ("bool", "Boolean") | ("string", "Utf8")
    )
}

fn metric(label: impl Into<SharedString>, value: impl Into<SharedString>, cx: &App) -> Div {
    let colors = crate::theme::GewuPalette::get(cx);
    div()
        .w_full()
        .flex()
        .items_baseline()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex_none()
                .text_color(colors.muted_foreground)
                .child(label.into()),
        )
        .child(
            div()
                .min_w_0()
                .text_right()
                .font_features(crate::theme::tabular_digits())
                .child(value.into()),
        )
}

impl Inspector {
    pub(super) fn column_view(
        &self,
        results: &ColumnResults,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let colors = crate::theme::GewuPalette::get(cx);
        let mut content = div().flex().flex_col().gap_3().flex_none();
        for (index, (section, result)) in results.sections.iter().enumerate() {
            let section = *section;
            let expanded = result.is_some();
            let header = disclosure(
                ("inspect-section", section as usize),
                section.title(),
                expanded,
                cx,
            )
            .flex_1()
            .min_w_0()
            .text_color(colors.foreground)
            .text_body()
            .font_weight(FontWeight::SEMIBOLD)
            .on_click(cx.listener(move |panel, _, _, cx| {
                panel.settings.expansion[section as usize] = Some(!expanded);
                panel.load(cx);
                cx.notify();
            }));
            let options = match result {
                Some(Ok(SectionData::Distribution(_))) => Some(self.histogram_options_popover(
                    results.column.capabilities.logarithmic,
                    window,
                    cx,
                )),
                Some(Ok(SectionData::Lengths(_))) => {
                    Some(self.histogram_options_popover(false, window, cx))
                }
                _ => None,
            };
            let mut group = div()
                .flex()
                .flex_col()
                .gap_2()
                .when(index > 0, |group| {
                    group
                        .pt_3()
                        .border_t(px(1. / window.scale_factor()))
                        .border_color(colors.border)
                })
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .child(header)
                        .children(options),
                );
            if let Some(result) = result {
                group = match result {
                    Ok(data) => group.child(self.section_data(data, &results.column, window, cx)),
                    Err(error) => group
                        .child(
                            crate::ui::errors::inline_warning(crate::ui::errors::message(error))
                                .text_color(colors.danger_text),
                        )
                        .child(
                            button(("retry-section", section as usize), "Retry", false, cx)
                                .on_click(cx.listener(|p, _, _, cx| {
                                    p.load(cx);
                                    cx.notify();
                                })),
                        ),
                };
            }
            content = content.child(group);
        }
        content
    }

    fn section_data(
        &self,
        data: &SectionData,
        col: &ColumnInfo,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        use crate::ui::messages::format_count;

        let digits = crate::preferences::Preferences::get(cx).statistics_digits;
        let count = self.snapshot.filtered().row_count();
        let mut body = div().flex().flex_col().gap_1();
        match data {
            SectionData::Overview(missing) => {
                body = body.child(metric("Type", col.display_type.clone(), cx));
                if show_storage(col) {
                    body = body.child(metric("Storage", col.technical_type.clone(), cx));
                }
                if !col.nullable {
                    body = body.child(metric("Nullable", "No", cx));
                }
                body.child(metric("Rows", format_count(count), cx))
                    .child(metric("Missing", format_count(*missing), cx))
            }
            SectionData::Structure(fields) => {
                for f in fields {
                    body = body.child(format!(
                        "{} · {}{} · {}",
                        f.name,
                        f.display_type,
                        if f.nullable { " · nullable" } else { "" },
                        f.technical_type
                    ));
                }
                body
            }
            SectionData::Statistics(s) => {
                for (name, value) in [
                    ("Minimum", &s.min_label),
                    ("Median", &s.median_label),
                    ("Maximum", &s.max_label),
                ] {
                    if let Some(value) = value {
                        let displayed = if col.floating_point {
                            value
                                .parse::<f64>()
                                .ok()
                                .map(|v| crate::ui::messages::format_numeric_statistic(v, digits))
                                .unwrap_or_else(|| value.clone())
                        } else if col.value_category == gewu_core::ValueCategory::Number {
                            crate::ui::messages::format_grouped_number(value)
                        } else {
                            value.clone()
                        };
                        let exact = value.clone();
                        body = body.child(
                            metric(name, displayed, cx)
                                .id(name)
                                .tooltip(crate::ui::tooltip(exact)),
                        );
                    }
                }
                if s.min_label.is_none() && s.max_label.is_none() {
                    body = body.child("No numeric values");
                }
                let exact_mean = s
                    .mean_label
                    .clone()
                    .or_else(|| s.mean.map(|v| v.to_string()));
                let mean = s
                    .mean_label
                    .as_ref()
                    .map(|label| format!("≈ {label}"))
                    .or_else(|| {
                        s.mean
                            .map(|v| crate::ui::messages::format_numeric_statistic(v, digits))
                    });
                if let (Some(mean), Some(exact)) = (mean, exact_mean) {
                    body = body.child(
                        metric("Mean", mean, cx)
                            .id("Mean")
                            .tooltip(crate::ui::tooltip(exact)),
                    );
                }
                if col.value_category == gewu_core::ValueCategory::Number
                    && let Some(sd) = s.std_dev
                {
                    let exact = sd.to_string();
                    body = body.child(
                        metric(
                            "Standard deviation",
                            crate::ui::messages::format_numeric_statistic(sd, digits),
                            cx,
                        )
                        .id("Standard deviation")
                        .tooltip(crate::ui::tooltip(exact)),
                    );
                }
                if s.nan_count + s.infinite_count > 0 {
                    body = body
                        .child(metric("NaN", format_count(s.nan_count), cx))
                        .child(metric("Infinite", format_count(s.infinite_count), cx));
                }
                body
            }
            SectionData::Distribution(h) => body.child(charts::histogram(
                &h.histogram,
                self.histogram.log_counts,
                |i| charts::bin_interval(&h.ranges, i, col.floating_point),
                window,
                cx,
            )),
            SectionData::Lengths(s) => {
                let units = match s.unit {
                    gewu_core::LengthUnit::Characters => "Unicode scalars",
                    gewu_core::LengthUnit::Bytes => "bytes",
                    gewu_core::LengthUnit::Elements => "elements",
                };
                body = body.child(metric("Units", units, cx)).child(metric(
                    "Empty",
                    format_count(s.empty_count),
                    cx,
                ));
                if let Some(v) = s.min {
                    body = body.child(metric("Minimum", format_count(v), cx));
                }
                if let Some(v) = s.max {
                    body = body.child(metric("Maximum", format_count(v), cx));
                }
                if let Some(v) = s.mean {
                    body = body.child(metric(
                        "Mean",
                        crate::ui::messages::format_numeric_statistic(v, digits),
                        cx,
                    ));
                }
                body.child(charts::histogram(
                    &s.histogram,
                    self.histogram.log_counts,
                    |i| match s.bin_range(i) {
                        Some(range) if range.start() == range.end() => {
                            format!("Length {} ({units})", range.start())
                        }
                        Some(range) => {
                            format!("Length {} – {} ({units})", range.start(), range.end())
                        }
                        None => "No lengths".into(),
                    },
                    window,
                    cx,
                ))
            }
            SectionData::Values { distinct, rows } => {
                let colors = crate::theme::GewuPalette::get(cx);
                body = body.child(metric("Estimated distinct", format_count(*distinct), cx));
                if !rows.is_empty() {
                    body = body.child(
                        div()
                            .mt_1()
                            .text_secondary()
                            .text_color(colors.muted_foreground)
                            .child("Common values · estimated"),
                    );
                }
                for (label, frequency) in rows {
                    let part = *frequency as f64 / count.max(1) as f64;
                    body = body
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_baseline()
                                .gap_2()
                                .child(div().min_w_0().flex_1().truncate().child(label.clone()))
                                .child(
                                    div()
                                        .flex_none()
                                        .text_secondary()
                                        .text_color(colors.muted_foreground)
                                        .font_features(crate::theme::tabular_digits())
                                        .child(format!(
                                            "{} ({:.1}%)",
                                            format_count(*frequency),
                                            part * 100.,
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .h_1()
                                .w_full()
                                .rounded_full()
                                .bg(colors.bar_track)
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_full()
                                        .w(relative(part.clamp(0., 1.) as f32))
                                        .bg(colors.chart_primary),
                                ),
                        );
                }
                body
            }
        }
    }

    fn histogram_options_popover(
        &self,
        supports_log: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> base::Popover {
        self.histogram.popover(
            supports_log,
            Some(charts::BinChoices {
                count: self.settings.bins,
                set: |panel: &mut Self, bins| panel.settings.bins = bins,
            }),
            window,
            cx,
            |panel| &mut panel.histogram,
            Self::load,
        )
    }
}
