//! Bounded display labels are independent of the full values used for searching and selection.
use std::rc::Rc;

use base::{CheckboxState, TestSupportExt};
use gpui_kit::prelude::FluentBuilder;

use super::*;
use crate::ui::{checkbox_row, compact, style::RoleStyles};

/// The value list scrolls beyond this height, so the editor keeps its buttons in view.
const LIST_HEIGHT: Pixels = px(210.);

/// Replacing the search drops its pending task and invalidates actions
/// from the previous set of matches, even on the same facet.
#[derive(Default)]
pub(super) struct ChoiceSearch {
    matches: Rc<[usize]>,
    task: Option<Task<()>>,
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
        self.draft.set_facet(Some(facet));
        self.search_choices(cx);
    }

    pub(super) fn search_choices(&mut self, cx: &mut Context<Self>) {
        self.search = ChoiceSearch::default();
        let Some(facet) = self.draft.facet().cloned() else {
            return;
        };
        let query = self.value_search.read(cx).value();
        if query.is_empty() {
            self.search.matches = (0..self.draft.rows().len()).collect();
            return;
        }
        self.search.task = Some(cx.spawn(async move |this, cx| {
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
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |editor, cx| {
                editor.search.matches = matches.into();
                cx.notify();
            });
        }));
    }

    pub(super) fn choices(
        &self,
        facet: &Arc<FilterChoices>,
        missing: MissingControl,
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
        for &index in self.search.matches.iter() {
            let choice = &self.draft.rows()[index];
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
        let show_missing = missing == MissingControl::Checkbox;
        // A search narrows Select All to the values it lists. Missing values never match one.
        let searching = !self.value_search.read(cx).value().is_empty();
        let (label, state, covers_nothing) = if searching {
            (
                crate::ui::messages::ALL_MATCHING,
                crate::ui::aggregate_state(
                    self.search
                        .matches
                        .iter()
                        .map(|&i| self.draft.value_checked(i)),
                ),
                self.search.matches.is_empty(),
            )
        } else {
            let missing = self.draft.missing != MissingPolicy::Exclude;
            (
                "Select All",
                crate::ui::aggregate_state(
                    (0..self.draft.rows().len())
                        .map(|i| self.draft.value_checked(i))
                        .chain(show_missing.then_some(missing)),
                ),
                self.draft.rows().is_empty() && !show_missing,
            )
        };
        let selected = state != CheckboxState::Checked;
        let source = facet.clone();
        let matches = self.search.matches.clone();
        let select_all = crate::ui::checkbox_state(
            "all-values",
            label,
            state,
            cx,
            cx.listener(move |editor, _, _, cx| {
                if !Rc::ptr_eq(&matches, &editor.search.matches) {
                    return;
                }
                if searching {
                    editor.draft.select_values(&source, &matches, selected);
                } else {
                    editor.draft.select_all(selected);
                }
                cx.notify();
            }),
        )
        .disabled(covers_nothing);
        let search_field =
            crate::ui::search_input("Search values", &self.value_search, window, cx).h_compact();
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
