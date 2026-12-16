//! Histogram display options. Scale and bin count require a new distribution.
//! Switching the frequency axis only changes how the same counts are drawn.
use gewu_core::AxisScale;
use gpui_kit::{base, *};

use super::DEFAULT_BINS;
use crate::ui::{self, container, style::RoleStyles};

const OPTIONS_WIDTH: Pixels = px(176.);
const OPTIONS_WITH_BINS_WIDTH: Pixels = px(236.);

#[derive(Clone, Copy)]
pub(in crate::panels) struct HistogramDisplay {
    pub scale: AxisScale,
    pub log_counts: bool,
    pub open: bool,
}

impl Default for HistogramDisplay {
    fn default() -> Self {
        Self {
            scale: AxisScale::Linear,
            log_counts: false,
            open: false,
        }
    }
}

/// Only the Inspector lets the user choose how many bins to request.
pub(in crate::panels) struct BinChoices<T> {
    pub count: u32,
    pub set: fn(&mut T, u32),
}

impl<T: 'static> BinChoices<T> {
    fn element(
        self,
        window: &mut Window,
        cx: &mut Context<T>,
        reload: fn(&mut T, &mut Context<T>),
    ) -> Div {
        let colors = crate::theme::GewuPalette::get(cx);
        let mut choices =
            ui::segmented_radios("histogram-bins", "Number of bins", window, cx).h_compact();
        for bins in [10u32, 20, DEFAULT_BINS, 60, 100] {
            let selected = self.count == bins;
            let pick = cx.listener(move |owner, _, _, cx| {
                (self.set)(owner, bins);
                reload(owner, cx);
                cx.notify();
            });
            let radio = base::Radio::new(("bins", bins as usize))
                .checked(selected)
                .accessibility_label(format!("{bins} bins"))
                .on_change(move |_, ev, w, cx| pick(ev, w, cx));
            choices = choices.child(ui::segment(radio, bins.to_string(), selected, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_secondary()
                    .text_color(colors.muted_foreground)
                    .child("Bins"),
            )
            .child(choices)
    }
}

impl HistogramDisplay {
    pub(in crate::panels) fn popover<T: 'static>(
        self,
        supports_log: bool,
        bins: Option<BinChoices<T>>,
        window: &mut Window,
        cx: &mut Context<T>,
        display: fn(&mut T) -> &mut Self,
        reload: fn(&mut T, &mut Context<T>),
    ) -> base::Popover {
        let (trigger, bin_id, count_id, width) = if bins.is_some() {
            (
                "histogram-options",
                "inspector-log-bins",
                "inspector-log-counts",
                OPTIONS_WITH_BINS_WIDTH,
            )
        } else {
            (
                "range-display-options",
                "filter-log-bins",
                "filter-log-counts",
                OPTIONS_WIDTH,
            )
        };
        let custom = bins.as_ref().is_some_and(|bins| bins.count != DEFAULT_BINS)
            || self.log_counts
            || (supports_log && self.scale == AxisScale::Log10);
        let content = self.open.then(|| {
            let mut flags = div().flex().flex_col().gap_2();
            if supports_log {
                flags = flags.child(ui::checkbox(
                    bin_id,
                    "Log bins",
                    self.scale == AxisScale::Log10,
                    cx,
                    cx.listener(move |owner, _, _, cx| {
                        let state = display(owner);
                        state.scale = super::toggle_scale(state.scale);
                        reload(owner, cx);
                        cx.notify();
                    }),
                ));
            }
            flags = flags.child(ui::checkbox(
                count_id,
                "Log frequency",
                self.log_counts,
                cx,
                cx.listener(move |owner, _, _, cx| {
                    let state = display(owner);
                    state.log_counts = !state.log_counts;
                    cx.notify();
                }),
            ));
            container::content_popover("histogram-settings", "Display options", window, cx)
                .w(container::fit_width(width, window))
                .children(bins.map(|choices| choices.element(window, cx, reload)))
                .child(flags)
        });
        base::Popover::new("histogram-options-popover")
            .anchor(Anchor::TopRight)
            .offset(px(4.))
            .open(self.open)
            .trigger(ui::options_trigger(trigger, custom, self.open, cx))
            .on_open_change(cx.listener(move |owner, open: &bool, _, cx| {
                display(owner).open = *open;
                cx.notify();
            }))
            .content(move |_, _, _| div().children(content))
    }
}
