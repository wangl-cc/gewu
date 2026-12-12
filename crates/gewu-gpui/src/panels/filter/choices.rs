//! Bounded display labels are independent of the full values used for searching and selection.
use base::{CheckboxState, TestSupportExt};
use gpui_kit::prelude::FluentBuilder;

use super::*;
use crate::ui::{checkbox_row, compact, style::RoleStyles};

/// The value list scrolls beyond this height, so the editor keeps its buttons in view.
const LIST_HEIGHT: Pixels = px(210.);

pub(super) struct ChoiceRow {
    label: SharedString,
    accessible: SharedString,
    count: SharedString,
}

impl FilterEditor {
    pub(super) fn install_choices(&mut self, facet: Arc<FilterChoices>, cx: &mut Context<Self>) {
        if self
            .draft
            .facet()
            .is_some_and(|old| Arc::ptr_eq(old, &facet))
        {
            return;
        }
        self.rows = facet
            .values
            .iter()
            .flatten()
            .map(|choice| {
                let label = crate::panels::value_preview(&choice.label);
                ChoiceRow {
                    accessible: format!("{label}, {}", crate::counted(choice.count, "row")).into(),
                    label,
                    count: crate::ui::messages::format_count(choice.count).into(),
                }
            })
            .collect();
        self.draft.set_facet(Some(facet));
        self.search_choices(cx);
    }

    pub(super) fn search_choices(&mut self, cx: &mut Context<Self>) {
        self.search_task = None;
        self.matches.clear();
        let Some(facet) = self.draft.facet().cloned() else {
            return;
        };
        let query = self.search.read(cx).value();
        if query.is_empty() {
            self.matches.extend(0..self.rows.len());
            return;
        }
        self.search_task = Some(cx.spawn(async move |this, cx| {
            let matches = cx
                .background_spawn(async move {
                    let pattern = regex::RegexBuilder::new(&regex::escape(&query))
                        .case_insensitive(true)
                        .build()
                        // Extremely long queries can exceed the regex compiler's size limit.
                        .map_err(|_| query.to_lowercase());
                    facet
                        .values
                        .iter()
                        .flatten()
                        .enumerate()
                        .filter_map(|(i, choice)| {
                            let matches = match &pattern {
                                Ok(pattern) => pattern.is_match(&choice.label),
                                Err(query) => choice.label.to_lowercase().contains(query),
                            };
                            matches.then_some(i)
                        })
                        .collect()
                })
                .await;
            let _ = this.update(cx, |editor, cx| {
                editor.matches = matches;
                cx.notify();
            });
        }));
    }

    pub(super) fn choices(
        &self,
        facet: &Arc<FilterChoices>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let colors = crate::theme::GewuPalette::get(cx);
        let mut list = div()
            .id("facet-list")
            .max_h(LIST_HEIGHT)
            .overflow_y_scroll()
            .flex()
            .flex_col();
        for &index in &self.matches {
            let choice = &self.rows[index];
            let checked = self.draft.value_checked(index);
            let source = facet.clone();
            let toggle = cx.listener(move |editor, _: &ClickEvent, _, cx| {
                editor.draft.toggle(&source, index);
                cx.notify();
            });
            let row =
                crate::ui::checkbox(("facet", index), choice.label.clone(), checked, cx, toggle)
                    .accessibility_label(choice.accessible.clone());
            list = list.child(
                checkbox_row(row, cx).child(
                    div()
                        .ml_auto()
                        .flex_none()
                        .text_secondary()
                        .font_features(crate::theme::tabular_digits())
                        .text_color(colors.muted_foreground)
                        .child(choice.count.clone()),
                ),
            );
        }
        let show_missing = facet.null_count > 0
            || self.applied_has_missing_rule()
            || self.draft.missing == MissingPolicy::Only;
        // A search narrows Select All to the values it lists. Missing values never match one.
        let searching = !self.search.read(cx).value().is_empty();
        let (label, state, covers_nothing) = if searching {
            (
                crate::ui::messages::ALL_MATCHING,
                crate::ui::aggregate_state(
                    self.matches.iter().map(|&i| self.draft.value_checked(i)),
                ),
                self.matches.is_empty(),
            )
        } else {
            let missing = self.draft.missing != MissingPolicy::Exclude;
            (
                "Select All",
                crate::ui::aggregate_state(
                    (0..self.rows.len())
                        .map(|i| self.draft.value_checked(i))
                        .chain(show_missing.then_some(missing)),
                ),
                self.rows.is_empty() && !show_missing,
            )
        };
        let selected = state != CheckboxState::Checked;
        let select_all = crate::ui::checkbox_state(
            "all-values",
            label,
            state,
            cx,
            cx.listener(move |editor, _, _, cx| {
                if searching {
                    editor.draft.select_values(&editor.matches, selected);
                } else {
                    editor.draft.select_all(selected);
                }
                cx.notify();
            }),
        )
        .disabled(covers_nothing);
        let search_field =
            crate::ui::search_input("Search values", &self.search, window, cx).h_menu_row();
        div().flex().flex_col().gap_2().child(search_field).child(
            div()
                .id("value-selection")
                .role(Role::Group)
                .aria_label("Value selection")
                .flex()
                .flex_col()
                .child(checkbox_row(select_all, cx))
                .child(compact::separator(window, cx))
                .child(list)
                .when(show_missing, |group| {
                    group
                        .child(compact::separator(window, cx))
                        .child(checkbox_row(self.include_missing(facet.null_count, cx), cx))
                })
                .test_support(),
        )
    }
}
