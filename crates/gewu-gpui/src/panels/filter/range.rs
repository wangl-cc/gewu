//! The filter editor's range mode: bound inputs and the brushable distribution preview.
use gpui_kit::{base::TestSupportExt, prelude::FluentBuilder};

use super::*;
use crate::{
    actions::{ChooseBin, ExtendToBin, FirstBin, LastBin, NextBin, PreviousBin},
    theme::GewuPalette,
    ui::{
        container,
        focus::{STRADDLE, ring, shows_focus},
        style::RoleStyles,
    },
};

const PLOT_HEIGHT: f32 = 72.;
/// A single selected bin is about six points wide, so its two handles barely overlap.
const HANDLE_WIDTH: f32 = 7.;
const HANDLE_HEIGHT: f32 = 22.;
/// The line down a handle's middle.
const GRIP_HEIGHT: f32 = 10.;
/// The display options hang under the button that opens them.
const OPTIONS_TOP: Pixels = px(26.);
const OPTIONS_WIDTH: Pixels = px(176.);

/// A handle under the pointer or being dragged. Its fill stays the same.
fn lifted<T: Styled>(handle: T, colors: GewuPalette) -> T {
    handle
        .border(px(1.5))
        .border_color(colors.accent_ink)
        .shadow(colors.lifted_shadows())
}

impl FilterEditor {
    /// The preview and its full tooltip. The field keeps the exact query text. A matching
    /// histogram edge supplies its calendar or clock label even for a reopened filter.
    fn bound_preview(
        &self,
        index: usize,
        input: &InputState,
        cx: &App,
    ) -> Option<(SharedString, SharedString)> {
        if self.column.value_category == gewu_core::ValueCategory::Temporal {
            let exact = input.value();
            let bound = self
                .preview()?
                .ranges
                .iter()
                .filter_map(|bin| {
                    if index == 0 {
                        bin.min.as_ref()
                    } else {
                        bin.max.as_ref()
                    }
                })
                .find(|bound| bound.value == exact.as_ref() && bound.label != bound.value)?;
            let label: SharedString = bound.label.clone().into();
            return Some((label.clone(), label));
        }
        let brushed = self.brushed_bounds[index].as_deref()?;
        if !self.column.floating_point {
            return None;
        }
        let exact = input.value();
        if exact.as_ref() != brushed {
            return None;
        }
        let short = charts::significant_digits(
            exact.parse().ok()?,
            crate::preferences::Preferences::get(cx).statistics_digits,
        );
        (short.len() + 2 < exact.len()).then(|| (format!("≈ {short}").into(), exact))
    }

    fn range_field(&self, index: usize, window: &Window, cx: &App) -> Div {
        let (label, input) = if index == 0 {
            ("Minimum", &self.low)
        } else {
            ("Maximum", &self.high)
        };
        let focus = input.read(cx).focus_handle(cx);
        let mut control = div()
            .relative()
            .child(Self::input(label, input, window, cx));
        if !focus.is_focused(window)
            && let Some((preview, hint)) = self.bound_preview(index, input.read(cx), cx)
        {
            let colors = crate::theme::GewuPalette::get(cx);
            control = control.child(
                div()
                    .id(("brush-preview", index))
                    .aria_label(preview.clone())
                    .test_support()
                    .absolute()
                    .left(px(1.))
                    .right(px(1.))
                    .top(px(1.))
                    .bottom(px(1.))
                    .flex()
                    .items_center()
                    .px_2()
                    .rounded_control()
                    .bg(colors.canvas)
                    .cursor_text()
                    .child(div().truncate().child(preview))
                    .tooltip(crate::ui::tooltip(hint))
                    .on_mouse_down(MouseButton::Left, move |_, w, cx| w.focus(&focus, cx)),
            );
        }
        Self::labeled(label, control, cx).flex_1()
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn range(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut content = div().flex().flex_col().gap_2();
        if let Some(preview) = self.preview() {
            content = content.child(self.range_plot(preview, window, cx));
        }
        content.child(
            div()
                .flex()
                .gap_2()
                .child(self.range_field(0, window, cx))
                .child(self.range_field(1, window, cx)),
        )
    }

    fn range_plot(&self, h: &RangeHistogram, window: &Window, cx: &mut Context<Self>) -> Div {
        let colors = crate::theme::GewuPalette::get(cx);
        let cues = crate::theme::VisualCues::get(cx);
        let hairline = px(1. / window.scale_factor());
        let has_bins = h.histogram.lo.is_some() && h.histogram.hi.is_some();
        let peak = h.histogram.counts.iter().copied().max().unwrap_or(0);
        let custom = self.scale == AxisScale::Log10 || self.log_counts;
        let mut options_host = div()
            .relative()
            .flex_none()
            .child(
                crate::ui::options_trigger(
                    "range-display-options",
                    custom,
                    self.display_options,
                    cx,
                )
                .on_click(cx.listener(|editor, _, _, cx| {
                    editor.display_options = !editor.display_options;
                    cx.notify();
                })),
            )
            .on_mouse_down_out(cx.listener(|editor, _, _, cx| {
                if editor.display_options {
                    editor.display_options = false;
                    cx.notify();
                }
            }));
        if self.display_options {
            let mut popover =
                container::content_popover("range-options-popover", "Display options", window, cx)
                    .occlude()
                    .absolute()
                    .top(OPTIONS_TOP)
                    .right_0()
                    .w(OPTIONS_WIDTH)
                    .gap_2();
            if self.column.capabilities.logarithmic {
                popover = popover.child(crate::ui::checkbox(
                    "filter-log-bins",
                    "Log bins",
                    self.scale == AxisScale::Log10,
                    cx,
                    cx.listener(|editor, _, _, cx| {
                        editor.scale = charts::toggle_scale(editor.scale);
                        editor.load(cx);
                        cx.notify();
                    }),
                ));
            }
            popover = popover.child(crate::ui::checkbox(
                "filter-log-counts",
                "Log frequency",
                self.log_counts,
                cx,
                cx.listener(|editor, _, _, cx| {
                    editor.log_counts = !editor.log_counts;
                    cx.notify();
                }),
            ));
            // Painted after the plot below, which would otherwise cover it.
            options_host = options_host
                .child(deferred(popover).with_priority(container::POPOVER_PRIORITY + 1));
        }
        let header = div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(div().children(
                (has_bins && peak > 0).then(|| charts::histogram_peak_label(peak, self.log_counts)),
            ))
            .child(options_host);
        let mut body = div().flex().flex_col().gap_1();
        if has_bins {
            let bins = h.histogram.counts.len();
            let focused_bin = self.focused_bin.min(bins.saturating_sub(1));
            let keyboard = shows_focus(self.bins_focus.is_focused(window), window);
            let focused_hint = format!(
                "{} · {}",
                charts::bin_interval(&h.ranges, focused_bin, self.column.floating_point),
                crate::counted(
                    h.histogram.counts.get(focused_bin).copied().unwrap_or(0),
                    "row"
                )
            );
            let mut bars = div()
                .id("range-plot")
                .test_support()
                .track_focus(&self.bins_focus)
                .key_context(crate::keymap::context::HISTOGRAM)
                .role(Role::Slider)
                .aria_label("Distribution")
                .aria_value(focused_hint)
                .on_action(cx.listener(|editor, _: &PreviousBin, _, cx| {
                    editor.step_bin(|at, _| at.saturating_sub(1), cx)
                }))
                .on_action(
                    cx.listener(|editor, _: &NextBin, _, cx| editor.step_bin(|at, _| at + 1, cx)),
                )
                .on_action(cx.listener(|editor, _: &FirstBin, _, cx| editor.step_bin(|_, _| 0, cx)))
                .on_action(
                    cx.listener(|editor, _: &LastBin, _, cx| editor.step_bin(|_, n| n - 1, cx)),
                )
                .on_action(cx.listener(|editor, _: &ChooseBin, window, cx| {
                    editor.choose_focused_bin(false, window, cx)
                }))
                .on_action(cx.listener(|editor, _: &ExtendToBin, window, cx| {
                    editor.choose_focused_bin(true, window, cx)
                }))
                .on_a11y_action(AccessibleAction::Increment, {
                    let editor = cx.weak_entity();
                    move |_, _, cx| {
                        _ = editor.update(cx, |editor, cx| editor.step_bin(|at, _| at + 1, cx));
                    }
                })
                .on_a11y_action(AccessibleAction::Decrement, {
                    let editor = cx.weak_entity();
                    move |_, _, cx| {
                        _ = editor.update(cx, |editor, cx| {
                            editor.step_bin(|at, _| at.saturating_sub(1), cx)
                        });
                    }
                })
                .on_a11y_action(AccessibleAction::Click, {
                    let editor = cx.weak_entity();
                    move |_, window, cx| {
                        _ = editor.update(cx, |editor, cx| {
                            editor.choose_focused_bin(false, window, cx)
                        });
                    }
                })
                .relative()
                .w_full()
                .h(px(PLOT_HEIGHT))
                .flex()
                .items_end()
                .border_b(hairline)
                .border_color(colors.grid)
                .child(
                    div()
                        .absolute()
                        .top(relative(0.55))
                        .w_full()
                        .h(hairline)
                        .bg(colors.grid),
                );
            let edges = self.bin_edges(cx);
            let selected = edges.span();
            for (i, count) in h.histogram.counts.iter().enumerate() {
                let height = charts::bar_height(*count, peak, self.log_counts) * 0.90;
                let (a, b) = charts::bin_fraction(&h.histogram, i);
                let active = selected.is_some_and(|(lo, hi)| (lo..=hi).contains(&i));
                // The ring around the bin the keyboard is on also shows that the plot has focus.
                let marked = keyboard && i == focused_bin;
                let interval = charts::bin_interval(&h.ranges, i, self.column.floating_point);
                let hint = format!("{interval} · {}", crate::counted(*count, "row"));
                let cursor = match selected {
                    Some((lo, hi)) if i == lo || i == hi => CursorStyle::ResizeLeftRight,
                    Some((lo, hi)) if lo < i && i < hi => {
                        if self.drag.is_some() {
                            CursorStyle::ClosedHand
                        } else {
                            CursorStyle::OpenHand
                        }
                    }
                    _ => CursorStyle::Crosshair,
                };
                bars = bars.child(
                    div()
                        .id(("range-bin", i))
                        .flex_none()
                        .w(relative(b - a))
                        .h_full()
                        .flex()
                        .items_end()
                        .group("range-bin")
                        .when(active, |bin| bin.bg(colors.brush_fill))
                        .pr(hairline)
                        .cursor(cursor)
                        .role(Role::Image)
                        .aria_label(hint.clone())
                        // A handle over a bin would otherwise raise the bin's tooltip.
                        .when(self.hovered_handle.is_none(), |bin| {
                            bin.tooltip(crate::ui::tooltip(hint))
                        })
                        .child(
                            div()
                                .w_full()
                                .h(relative(height))
                                .rounded_t(px(1.))
                                .bg(if active {
                                    colors.chart_primary
                                } else {
                                    colors.chart_muted
                                })
                                .when(!active && *count > 0, |bar| {
                                    bar.border(cues.unselected_bin_outline)
                                        .border_color(colors.chart_muted)
                                })
                                .group_hover("range-bin", move |s| {
                                    s.bg(colors.chart_primary_hover)
                                }),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |editor, event: &MouseDownEvent, window, cx| {
                                window.focus(&editor.bins_focus, cx);
                                editor.focused_bin = i;
                                editor.start_brush(i, event.modifiers.shift, window, cx);
                            }),
                        )
                        .on_mouse_move(cx.listener(
                            move |editor, event: &MouseMoveEvent, window, cx| {
                                if editor.drag.is_some()
                                    && event.pressed_button == Some(MouseButton::Left)
                                {
                                    editor.brush(i, window, cx);
                                }
                            },
                        ))
                        .children(marked.then(|| ring(px(0.), STRADDLE, colors.focus_ring)))
                        .test_support(),
                );
            }
            let first = edges.first.unwrap_or(0);
            let last = edges.last.unwrap_or(bins - 1);
            let (left, right) = if first <= last {
                (
                    charts::bin_fraction(&h.histogram, first).0,
                    charts::bin_fraction(&h.histogram, last).1,
                )
            } else {
                // Keep both handles reachable while the typed range is reversed.
                (0., 1.)
            };
            let (edge, ink) = if selected.is_some() {
                (cues.brush_outline.max(px(1.5)), colors.accent_ink)
            } else {
                (hairline, colors.muted_foreground)
            };
            for (id, label, position, is_end) in [
                ("range-handle-min", "Adjust minimum bound", left, false),
                ("range-handle-max", "Adjust maximum bound", right, true),
            ] {
                let gesture = if is_end {
                    Brush::Maximum { first }
                } else {
                    Brush::Minimum { last }
                };
                let anchor = if is_end { first } else { last };
                let dragged = self.drag == Some(gesture)
                    || (selected.is_some() && self.drag == Some(Brush::Extend { anchor }));
                let line = div()
                    .absolute()
                    .top_0()
                    .left(relative(position))
                    .ml(-edge / 2.)
                    .w(edge)
                    .h_full()
                    .bg(ink);
                let handle = div()
                    .id(id)
                    .role(Role::Slider)
                    .aria_label(label)
                    .absolute()
                    .top(relative(0.5))
                    .mt(px(-HANDLE_HEIGHT / 2.))
                    .left(relative(position))
                    .ml(px(-HANDLE_WIDTH / 2.))
                    .w(px(HANDLE_WIDTH))
                    .h(px(HANDLE_HEIGHT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(colors.knob)
                    .border(px(1.))
                    .border_color(ink)
                    .shadow(colors.control_shadows())
                    .when(dragged, |knob| lifted(knob, colors))
                    .hover(move |knob| lifted(knob, colors))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .child(
                        div()
                            .flex_none()
                            .w(px(1.))
                            .h(px(GRIP_HEIGHT))
                            .bg(colors.muted_foreground),
                    )
                    .on_hover(cx.listener(move |editor, hovered: &bool, _, cx| {
                        if *hovered {
                            editor.hovered_handle = Some(id);
                        } else if editor.hovered_handle == Some(id) {
                            editor.hovered_handle = None;
                        }
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |editor, _, _, cx| {
                            editor.drag = Some(gesture);
                            cx.notify();
                            cx.stop_propagation();
                        }),
                    );
                bars = bars.child(line).child(handle.test_support());
            }
            bars = bars
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|editor, _, _, cx| editor.end_drag(cx)),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|editor, _, _, cx| editor.end_drag(cx)),
                );
            body = body.child(bars).child(charts::histogram_axis(&h.histogram));
        } else {
            body = body.child(if self.scale == AxisScale::Log10 {
                "No positive finite values to plot"
            } else {
                "No values to plot"
            });
        }
        body = body.children(crate::ui::messages::omitted_values(
            h.histogram.non_positive_count,
            h.histogram.infinite_count,
        ));
        // The header comes first, so the display options precede the plot in the tab order.
        div()
            .flex()
            .flex_col()
            .gap_1()
            .font_features(crate::theme::tabular_digits())
            .text_secondary()
            .text_color(colors.muted_foreground)
            .child(header)
            .child(body)
    }
}
