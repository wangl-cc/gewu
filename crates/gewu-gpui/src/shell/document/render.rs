//! Document layout, including the title bar, Inspector and status bar.
use gewu_app::import::Load;
use gpui_kit::{prelude::FluentBuilder, *};

use super::Document;
use crate::{
    shell::{menus, open_paths},
    table::TableView,
    ui::style::RoleStyles,
};

const TITLEBAR_HEIGHT: Pixels = px(52.);
const FOOTER_HEIGHT: Pixels = px(24.);

impl Document {
    fn titlebar(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let bar = titlebar(self.title.clone(), self.focus_target(cx), window, cx);
        let Some(table) = &self.table else {
            return bar;
        };
        let colors = crate::theme::GewuPalette::get(cx);
        let inspector_visible = self.inspector_visible(cx);
        bar.child(table.read(cx).find_bar().clone()).child(
            crate::ui::ghost_button("show-inspector", "Inspector", inspector_visible, false, cx)
                .aria_expanded(inspector_visible)
                .size_control()
                .rounded_control()
                .child(
                    div()
                        .w(px(18.))
                        .h(px(14.))
                        .flex()
                        .justify_end()
                        .rounded(px(3.))
                        .border_1()
                        .border_color(colors.foreground)
                        .child(div().mr(px(4.)).w(px(1.)).h_full().bg(colors.foreground)),
                )
                .on_click(cx.listener(|doc, _, _, cx| doc.toggle_inspector(cx))),
        )
    }

    /// The table between the title bar and the status bar, beside the visible Inspector.
    fn body(&self, table: &Entity<TableView>, cx: &App) -> Div {
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(div().flex_1().min_w_0().min_h_0().child(table.clone()))
            .children(
                self.inspector
                    .clone()
                    .filter(|panel| panel.read(cx).is_visible()),
            )
    }

    fn status_bar(
        &self,
        table: &Entity<TableView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = crate::theme::GewuPalette::get(cx);
        let (items, summaries) = table.update(cx, |table, cx| {
            (
                table.status_items(cx),
                table.condition_summaries(window, cx),
            )
        });
        let tabs = self.worksheet_tabs.clone();
        let status = div()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .children(items)
            .map(|status| {
                if tabs.is_some() {
                    // Keep a track for navigating tabs, alongside working summary controls at
                    // narrow widths.
                    status.max_w(relative(0.72)).justify_end()
                } else {
                    status.flex_1().child(div().flex_1())
                }
            })
            .children(summaries)
            .children(self.export.clone())
            .id("footer-status")
            .test_support();
        div()
            .id("document-footer")
            .test_support()
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .min_h(FOOTER_HEIGHT)
            .border_t_1()
            .border_color(colors.border)
            .bg(colors.surface)
            .text_color(colors.muted_foreground)
            .text_secondary()
            .font_features(crate::theme::tabular_digits())
            .children(tabs.map(|tabs| div().flex_1().min_w_0().child(tabs)))
            .child(status)
    }
}

impl Render for Document {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = crate::theme::GewuPalette::get(cx);
        let view = div()
            .key_context(crate::keymap::context::DOCUMENT)
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.canvas)
            .text_color(colors.foreground)
            .on_drop(|paths: &ExternalPaths, _, cx| open_paths(paths.paths().to_vec(), cx));
        let view = self.bind_actions(view, cx);
        let load = match self.import.load() {
            Load::Ready => None,
            Load::Pending(_) => Some(
                div()
                    .flex_none()
                    .px_3()
                    .py_1()
                    .text_body()
                    .child("Opening…")
                    .into_any_element(),
            ),
            Load::Failed(import, error) => Some(self.failed_open(import, error, cx)),
        };
        let view = view.child(self.titlebar(window, cx));
        if let Some(table) = &self.table {
            return view
                .child(self.body(table, cx))
                .child(self.status_bar(table, window, cx))
                .children(load);
        }
        // A workbook with an unreadable first sheet still needs a route to its other sheets.
        let tabs = self.worksheet_tabs.clone().map(|tabs| {
            div()
                .flex_none()
                .px_2()
                .bg(colors.surface)
                .border_t_1()
                .border_color(colors.border)
                .child(tabs)
        });
        view.track_focus(&self.focus).children(load).children(tabs)
    }
}

/// The native frame already shows the file name outside macOS. Use that space for menus.
fn titlebar(name: SharedString, focus: FocusHandle, window: &mut Window, cx: &mut App) -> Div {
    let colors = crate::theme::GewuPalette::get(cx);
    let title = if cx.platform_info().os == OperatingSystem::Mac {
        let pressed = window.use_state(cx, |_, _| false);
        div()
            .id("document-title")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .justify_center()
            .child(
                div()
                    .truncate()
                    .text_body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .pl(if window.is_fullscreen() {
                px(12.)
            } else {
                px(90.)
            })
            .on_mouse_down(
                MouseButton::Left,
                window.listener_for(&pressed, |pressed, ev: &MouseDownEvent, w, _| {
                    *pressed = ev.click_count == 1;
                    if ev.click_count == 2 {
                        w.titlebar_double_click();
                    }
                }),
            )
            .on_mouse_down_out(window.listener_for(&pressed, |pressed, _, _, _| *pressed = false))
            .on_mouse_move(
                window.listener_for(&pressed, |pressed, ev: &MouseMoveEvent, w, _| {
                    if std::mem::take(pressed) && ev.pressed_button == Some(MouseButton::Left) {
                        w.start_window_move();
                    }
                }),
            )
            .test_support()
            .into_any_element()
    } else {
        menus::toolbar(focus, window, cx).into_any_element()
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_2()
        .h(TITLEBAR_HEIGHT)
        .pr_3()
        .bg(colors.surface)
        .border_b_1()
        .border_color(colors.border)
        .text_body()
        .child(title)
}
