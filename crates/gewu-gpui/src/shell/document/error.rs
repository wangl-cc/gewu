//! Import failure views for a first open and a failed table replacement.
use gpui_kit::{base::Theme, *};

use super::Document;
use crate::{
    shell::{REVEAL_FILE_LABEL, choose_files, import::Import},
    ui::{button, disclosure, style::RoleStyles},
};

/// An error that takes the whole window.
const MESSAGE_WIDTH: Pixels = px(475.);
const DETAILS_HEIGHT: Pixels = px(135.);

impl Document {
    pub(super) fn failed_open(
        &self,
        import: &Import,
        error: &gewu_core::Error,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = crate::theme::GewuPalette::get(cx);
        let import = import.clone();
        let retry =
            cx.listener(move |this, _, window, cx| this.request(import.clone(), window, cx));
        // A failed replacement preserves the table and worksheet controls.
        if self.table.is_some() {
            return div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .text_body()
                .child(crate::ui::errors::warning_icon())
                .child(button("retry-open", "Retry", false, cx).on_click(retry))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(crate::ui::errors::message(error)),
                )
                .into_any_element();
        }
        let reason = crate::ui::errors::open_reason(error);
        let recovery_button =
            |id, label, primary| button(id, label, primary, cx).px_3().flex().items_center();
        let mut content = div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .px_4()
            .w_full()
            .max_w(MESSAGE_WIDTH)
            .child(
                div()
                    .text_empty_title()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(crate::ui::errors::warning_icon())
                    .child("Could not open this file"),
            )
            .child(
                div()
                    .id("open-error-reason")
                    .role(Role::Alert)
                    .aria_label(reason.clone())
                    .text_body()
                    .text_color(colors.muted_foreground)
                    .child(reason),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        recovery_button("open-another-file", "Open Another File…", true)
                            .on_click(|_, _, cx| choose_files(cx)),
                    )
                    .child(recovery_button("retry-open", "Retry", false).on_click(retry))
                    .child(
                        recovery_button("reveal-failed-file", REVEAL_FILE_LABEL, false).on_click(
                            cx.listener(|doc, _, _, cx| {
                                cx.reveal_path(dunce::simplified(&doc.path))
                            }),
                        ),
                    ),
            )
            .child(
                disclosure(
                    "open-error-details",
                    "Technical details",
                    self.show_error_details,
                    cx,
                )
                .on_click(cx.listener(|doc, _, _, cx| {
                    doc.show_error_details = !doc.show_error_details;
                    cx.notify();
                })),
            );
        if self.show_error_details {
            let details = error.to_string();
            content = content.child(
                div()
                    .id("open-error-text")
                    .aria_label(details.clone())
                    .max_h(DETAILS_HEIGHT)
                    .w_full()
                    .overflow_y_scroll()
                    .p_3()
                    .rounded_control()
                    .border_1()
                    .border_color(colors.border)
                    .bg(colors.surface)
                    .font_family(Theme::global(cx).tokens.typography.mono.clone())
                    .text_secondary()
                    .test_support()
                    .child(details),
            );
        }
        div()
            .id("open-error")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .py_4()
            .child(content)
            .into_any_element()
    }
}
