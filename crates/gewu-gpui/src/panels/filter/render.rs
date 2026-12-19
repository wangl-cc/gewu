//! The filter editor's element tree: mode tabs, the controls of each mode and the footer.
use base::TestSupportExt;

use super::*;
use crate::ui::{
    ButtonTone, checkbox, compact_button, container, segment, segmented_radios, segmented_tabs,
    style::RoleStyles,
};

impl FilterEditor {
    pub(super) fn input(
        label: &'static str,
        input: &Entity<InputState>,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        crate::ui::input_frame(div().id(label), true, &input.focus_handle(cx), window, cx)
            .h_compact()
            .px_2()
            .flex()
            .items_center()
            .child(div().flex_1().min_w_0().child(Input::new(input)))
            .test_support()
    }

    pub(super) fn field(
        label: &'static str,
        input: &Entity<InputState>,
        window: &Window,
        cx: &App,
    ) -> Div {
        Self::labeled(label, Self::input(label, input, window, cx), cx)
    }

    pub(super) fn labeled(label: &'static str, control: impl IntoElement, cx: &App) -> Div {
        let colors = crate::theme::GewuPalette::get(cx);
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap_1()
            .child(
                div()
                    .text_secondary()
                    .text_color(colors.muted_foreground)
                    .child(label),
            )
            .child(control)
    }

    fn note(text: impl Into<SharedString>, cx: &App) -> Div {
        div()
            .text_secondary()
            .text_color(crate::theme::GewuPalette::get(cx).muted_foreground)
            .child(text.into())
    }

    pub(super) fn include_missing(
        &self,
        count: u64,
        cx: &mut Context<Self>,
    ) -> crate::ui::Checkbox {
        crate::ui::checkbox(
            "include-missing",
            format!(
                "Include missing ({})",
                crate::ui::messages::format_count(count)
            ),
            self.draft.missing != MissingPolicy::Exclude,
            cx,
            cx.listener(|editor, _, _, cx| {
                editor.draft.toggle_include_missing();
                cx.notify();
            }),
        )
    }
}

impl Render for FilterEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = crate::theme::GewuPalette::get(cx);
        let mut panel = container::edit_popover(
            "filter-editor",
            format!("Filter {}", self.column.name),
            window,
            cx,
        );
        let applied = self.applied_filter.as_ref();
        if self.draft.mode == Mode::Values
            && self
                .draft
                .facet()
                .is_some_and(|facet| facet.values.is_none())
        {
            panel = panel.child(Self::note(self.draft.exact_description(), cx));
        } else if let Some(filter) = applied {
            panel = panel.child(Self::note(
                crate::ui::preview::filter_description(&self.column, filter),
                cx,
            ));
        }
        if let Some(error) = &self.choice_error {
            panel = panel.child(
                crate::ui::errors::inline_warning(crate::ui::errors::message(error))
                    .text_color(colors.danger_text),
            );
        }
        if let Some(facet) = self.draft.facet() {
            let has_choices = facet.values.is_some();
            let modes = Draft::modes(
                self.column.capabilities,
                has_choices || self.draft.has_exact_condition(),
            );
            if modes.len() > 1 {
                let mut tabs = segmented_tabs("filter-tabs", "Filter mode", window, cx).h_compact();
                for mode in modes {
                    let name = match mode {
                        Mode::Values if has_choices => "Values",
                        Mode::Values => "Current selection",
                        Mode::Range => "Range",
                        Mode::Text => "Text",
                        Mode::Missing => "Missing",
                    };
                    let selected = self.draft.mode == mode;
                    let tab = base::Tab::new(name)
                        .selected(selected)
                        .accessibility_label(name)
                        .on_click(
                            cx.listener(move |editor, _, _, cx| editor.select_mode(mode, cx)),
                        );
                    tabs = tabs.child(segment(tab, name, selected, cx));
                }
                panel = panel.child(tabs);
            }
            let missing = self.draft.missing_control(applied);
            panel = match self.draft.mode {
                Mode::Values if has_choices => {
                    panel.child(self.choices(facet, missing, window, cx))
                }
                Mode::Values => panel,
                Mode::Range => panel.child(self.range(window, cx)),
                Mode::Text => panel
                    .child(Self::field("Match text", &self.text, window, cx))
                    .child(
                        row()
                            .gap_3()
                            .child(checkbox(
                                "whole",
                                "Whole value",
                                self.draft.comparison == TextMatch::Equals,
                                cx,
                                cx.listener(|editor, _, _, cx| {
                                    editor.draft.comparison = match editor.draft.comparison {
                                        TextMatch::Contains => TextMatch::Equals,
                                        TextMatch::Equals => TextMatch::Contains,
                                    };
                                    cx.notify();
                                }),
                            ))
                            .child(checkbox(
                                "case",
                                "Match case",
                                self.draft.case_sensitive,
                                cx,
                                cx.listener(|editor, _, _, cx| {
                                    editor.draft.case_sensitive = !editor.draft.case_sensitive;
                                    cx.notify();
                                }),
                            )),
                    ),
                Mode::Missing => panel,
            };
            if missing == MissingControl::Policy {
                let mut choices =
                    segmented_radios("missing-policy", "Missing values", window, cx).h_compact();
                for (id, label, policy) in [
                    ("exclude-missing", "Exclude", MissingPolicy::Exclude),
                    ("include-missing", "Include", MissingPolicy::Include),
                    ("only-missing", "Only missing", MissingPolicy::Only),
                ] {
                    let selected = self.draft.missing == policy;
                    let select = cx.listener(move |editor, _: &ClickEvent, _, cx| {
                        editor.draft.missing = policy;
                        cx.notify();
                    });
                    let radio = base::Radio::new(id)
                        .accessibility_label(label)
                        .checked(selected)
                        .on_change(move |_, ev, w, cx| select(ev, w, cx));
                    choices = choices.child(segment(radio, label, selected, cx));
                }
                panel = panel.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_secondary()
                                .text_color(colors.muted_foreground)
                                .child(format!(
                                    "Missing values ({})",
                                    crate::ui::messages::format_count(facet.null_count)
                                )),
                        )
                        .child(choices),
                );
            }
        } else if self.choice_error.is_none() {
            panel = panel.child(Self::note("Loading filter choices…", cx));
        }
        panel
            .child(
                row()
                    .w_full()
                    .child(
                        compact_button(
                            "reset-filter",
                            "Reset",
                            ButtonTone::Ghost,
                            self.draft.facet().is_none(),
                            cx,
                        )
                        // Without a fill, its label aligns with the fields above.
                        .ml(px(-8.))
                        .on_click(cx.listener(|editor, _, window, cx| editor.reset(window, cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        compact_button("cancel-filter", "Cancel", ButtonTone::Ghost, false, cx)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(FilterEvent::Close))),
                    )
                    .child(
                        compact_button(
                            "apply-filter",
                            "Apply",
                            ButtonTone::Primary,
                            self.draft.facet().is_none(),
                            cx,
                        )
                        .on_click(cx.listener(|editor, _, _, cx| {
                            cx.emit(FilterEvent::Apply(
                                editor.column.id,
                                editor.current_filter(cx),
                            ));
                        })),
                    ),
            )
            .test_support()
    }
}
