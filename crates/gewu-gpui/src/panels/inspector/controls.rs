//! The Inspector's pickers and chart options popovers.
use super::*;
use crate::ui::{container, segment, style::RoleStyles, toggle_button};

/// The width of the maximum-points popover.
const LIMITS_WIDTH: Pixels = px(228.);

impl Inspector {
    pub(super) fn picker(
        &self,
        picker: Picker,
        title: &'static str,
        selected: Option<ColumnId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        use crate::ui::choice::{Choice, ChoiceField, ChoiceStyle, column_labels};

        let columns = self
            .columns
            .iter()
            .filter(|c| picker == Picker::Column || c.capabilities.scatter);
        let mut options = Vec::new();
        if picker == Picker::X {
            options.push(Choice {
                value: None,
                label: "Source row".into(),
            });
        }
        options.extend(
            column_labels(columns, (picker == Picker::X).then_some("Source row")).map(
                |(id, label)| Choice {
                    value: Some(id),
                    label,
                },
            ),
        );
        let choose = cx.listener(move |panel, value: &Option<ColumnId>, _, cx| {
            panel.select(picker, *value, cx)
        });
        let field = ChoiceField {
            id: title.into(),
            style: ChoiceStyle::Field,
            label: title,
            options,
            selected: Some(selected),
            search_prompt: Some(crate::ui::messages::FIND_COLUMN),
        }
        .element(window, cx, choose);
        if picker == Picker::Column {
            return div().min_w_0().w_full().child(field);
        }
        let colors = crate::theme::GewuPalette::get(cx);
        let (short, direction, log_id, log_label, scale) = match picker {
            Picker::X => (
                "X",
                Axis::Horizontal,
                "log-x",
                "Log X",
                self.settings.x_scale,
            ),
            Picker::Y => ("Y", Axis::Vertical, "log-y", "Log Y", self.settings.y_scale),
            Picker::Column => unreachable!(),
        };
        let supports_log = self
            .info(selected)
            .is_some_and(|c| c.capabilities.logarithmic);
        let pressed = supports_log && scale == AxisScale::Log10;
        let click_log = cx.listener(move |panel, _, _, cx| {
            let scale = match direction {
                Axis::Horizontal => &mut panel.settings.x_scale,
                Axis::Vertical => &mut panel.settings.y_scale,
            };
            *scale = charts::toggle_scale(*scale);
            panel.load(cx);
            cx.notify();
        });
        let log_toggle = toggle_button(log_id, "Log", pressed, !supports_log, cx)
            .accessibility_label(log_label)
            .on_change(move |_, ev, w, cx| click_log(ev, w, cx));
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .w(px(14.))
                    .text_secondary()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.muted_foreground)
                    .child(short),
            )
            .child(div().min_w_0().flex_1().child(field))
            .child(log_toggle)
    }

    pub(super) fn scatter_limit_popover(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> base::Popover {
        let colors = crate::theme::GewuPalette::get(cx);
        let custom = self.settings.limit != DEFAULT_SCATTER_LIMIT;
        let active = custom || self.scatter_options_open;
        let formatted_limit = crate::ui::messages::format_count(u64::from(self.settings.limit));
        let ink = if active {
            colors.accent_ink
        } else {
            colors.muted_foreground
        };
        let trigger = crate::ui::ghost_button(
            "scatter-limits",
            "Maximum points",
            self.scatter_options_open,
            false,
            cx,
        )
        .aria_value(formatted_limit.clone())
        .aria_expanded(self.scatter_options_open)
        .gap_1()
        .h_compact()
        .px_1p5()
        .rounded_compact()
        .text_secondary()
        .font_features(crate::theme::tabular_digits())
        .text_color(ink)
        .hover(move |s| s.bg(colors.fill_hover).text_color(colors.foreground))
        .child(format!("Max {formatted_limit}"))
        .child(crate::ui::chevron(crate::ui::ChevronDirection::Down, ink));
        let content = self.scatter_options_open.then(|| {
            let mut choices =
                crate::ui::segmented_radios("scatter-limit-choices", "Maximum points", window, cx)
                    .h_compact();
            for limit in [512u32, 1024, DEFAULT_SCATTER_LIMIT, 4096] {
                let selected = self.settings.limit == limit;
                let label = crate::ui::messages::format_count(u64::from(limit));
                let pick = cx.listener(move |panel, _, _, cx| {
                    panel.settings.limit = limit;
                    panel.scatter_options_open = false;
                    panel.load(cx);
                    cx.notify();
                });
                let radio = base::Radio::new(("points", limit as usize))
                    .checked(selected)
                    .accessibility_label(label.clone())
                    .on_change(move |_, ev, w, cx| pick(ev, w, cx));
                choices = choices.child(segment(radio, label, selected, cx));
            }
            container::content_popover("scatter-limit-options", "Maximum points", window, cx)
                .w(LIMITS_WIDTH)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_secondary()
                                .text_color(colors.muted_foreground)
                                .child("Maximum points"),
                        )
                        .child(choices),
                )
        });
        base::Popover::new("scatter-limit-popover")
            .anchor(Anchor::TopRight)
            .offset(px(4.))
            .open(self.scatter_options_open)
            .trigger(trigger)
            .on_open_change(cx.listener(|panel, open: &bool, _, cx| {
                panel.scatter_options_open = *open;
                cx.notify();
            }))
            .content(move |_, _, _| div().children(content))
    }
}
