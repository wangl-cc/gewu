//! A filter being edited: its mode, values and missing-value policy, converted to and from a
//! Core filter. Pure state, tested without a window.
use std::{collections::BTreeSet, sync::Arc};

use gewu_core::{
    ColumnCapabilities, ExactValue, Filter, FilterChoices, FilterCondition, RangeInput, TextMatch,
};
use gpui_kit::SharedString;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Mode {
    Values,
    Range,
    Text,
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MissingPolicy {
    Exclude,
    Include,
    Only,
}

impl MissingPolicy {
    fn from_filter(filter: Option<&Filter>) -> Self {
        match filter {
            None => Self::Include,
            Some(Filter::OnlyNulls) => Self::Only,
            Some(Filter::NotNull) => Self::Exclude,
            Some(Filter::Condition { include_nulls, .. }) => Self::include(*include_nulls),
        }
    }

    fn include(include: bool) -> Self {
        if include {
            Self::Include
        } else {
            Self::Exclude
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum MissingControl {
    Hidden,
    Checkbox,
    Policy,
}

/// Initial values borrow the requested filter. At submission the editor reads the live
/// fields, which retain their contents across mode changes.
#[derive(Clone, Copy, Default)]
pub(super) struct FilterFields<'a> {
    pub text: &'a str,
    pub low: &'a str,
    pub high: &'a str,
}

/// Edges retain their native inputs until the corresponding field changes. Selecting
/// the full plot is also meaningful when neither side has a finite endpoint.
#[derive(Default)]
pub(super) struct RangeDraft {
    selected: bool,
    edges: [Option<RangeInput>; 2],
}

impl RangeDraft {
    pub fn visible(&self, low: &str, high: &str) -> bool {
        self.selected || !low.trim().is_empty() || !high.trim().is_empty()
    }

    pub fn edge(&self, index: usize) -> Option<&RangeInput> {
        self.edges[index].as_ref()
    }

    pub fn matches(&self, index: usize, text: &str, bound: &gewu_core::RangeBound) -> bool {
        if let Some(edge) = self.edge(index).filter(|edge| edge.text() == text)
            && let Some(native) = edge.bound()
        {
            return native == bound;
        }
        bound.filter_text() == text
    }

    pub fn brush(&mut self, index: usize, edge: Option<RangeInput>) {
        self.selected = true;
        self.edges[index] = edge;
    }

    pub fn edit(&mut self, index: usize, text: &str) {
        if self.edge(index).map_or("", RangeInput::text) != text {
            self.selected = false;
            self.edges[index] = None;
        }
    }

    fn condition(&self, fields: FilterFields<'_>, floating_point: bool) -> Option<FilterCondition> {
        let bound = |index, text: &str| {
            if let Some(edge) = self.edge(index).filter(|e| e.text() == text) {
                Some(edge.clone())
            } else {
                let text = text.trim();
                (!text.is_empty()).then(|| text.into())
            }
        };
        let min = bound(0, fields.low);
        let max = bound(1, fields.high);
        // Only a floating-point range can reject a present value (NaN)
        // without either bound. Missing values are handled independently.
        let excludes_nan = floating_point && self.selected;
        (min.is_some() || max.is_some() || excludes_nan)
            .then_some(FilterCondition::Range { min, max })
    }
}

/// Display labels and membership are derived together from a single facet.
/// The source retains full literals for searching and applying selections.
pub(super) struct ChoiceRow {
    pub label: SharedString,
    pub accessible: SharedString,
    pub count: SharedString,
    listed: bool,
}

/// Exact selections may contain values currently absent from the facet.
pub(super) struct Draft {
    pub mode: Mode,
    pub missing: MissingPolicy,
    pub range: RangeDraft,
    excluded: bool,
    values: BTreeSet<ExactValue>,
    facet: Option<Arc<FilterChoices>>,
    rows: Vec<ChoiceRow>,
    pub comparison: TextMatch,
    pub case_sensitive: bool,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            mode: Mode::Missing,
            missing: MissingPolicy::Include,
            range: RangeDraft::default(),
            excluded: true,
            facet: None,
            rows: Vec::new(),
            values: BTreeSet::new(),
            comparison: TextMatch::Contains,
            case_sensitive: false,
        }
    }
}

impl Draft {
    pub fn from_filter(requested: Option<&Filter>) -> (Self, FilterFields<'_>) {
        let mut draft = Self {
            missing: MissingPolicy::from_filter(requested),
            ..Self::default()
        };
        let mut fields = FilterFields::default();
        let Some(Filter::Condition { condition, .. }) = requested else {
            return (draft, fields);
        };
        match condition {
            FilterCondition::Exact { values, exclude } => {
                draft.mode = Mode::Values;
                draft.values.extend(values.iter().cloned());
                draft.excluded = *exclude;
            }
            FilterCondition::Text {
                text,
                mode,
                case_sensitive,
            } => {
                draft.mode = Mode::Text;
                fields.text = text;
                draft.comparison = *mode;
                draft.case_sensitive = *case_sensitive;
            }
            FilterCondition::Range { min, max } => {
                draft.mode = Mode::Range;
                draft.range = RangeDraft {
                    selected: true,
                    edges: [min.clone(), max.clone()],
                };
                fields.low = min.as_ref().map_or("", RangeInput::text);
                fields.high = max.as_ref().map_or("", RangeInput::text);
            }
        }
        (draft, fields)
    }

    pub fn missing_control(&self, applied: Option<&Filter>) -> MissingControl {
        let Some(facet) = self.facet() else {
            return MissingControl::Hidden;
        };
        let has_nulls_or_rule =
            facet.null_count > 0 || MissingPolicy::from_filter(applied) != MissingPolicy::Include;
        if self.mode == Mode::Values && facet.values.is_some() {
            // Deselect All also excludes missing values. That alone should not add a new row.
            if has_nulls_or_rule || self.missing == MissingPolicy::Only {
                MissingControl::Checkbox
            } else {
                MissingControl::Hidden
            }
        } else if has_nulls_or_rule
            || self.mode == Mode::Missing
            || self.missing != MissingPolicy::Include
        {
            MissingControl::Policy
        } else {
            MissingControl::Hidden
        }
    }

    pub fn has_exact_condition(&self) -> bool {
        !self.excluded || !self.values.is_empty()
    }

    pub fn modes(cap: ColumnCapabilities, offer_values: bool) -> Vec<Mode> {
        let mut modes = Vec::new();
        if cap.exact && offer_values {
            modes.push(Mode::Values);
        }
        if cap.range {
            modes.push(Mode::Range);
        }
        if cap.text_match {
            modes.push(Mode::Text);
        }
        if modes.is_empty() {
            modes.push(Mode::Missing);
        }
        modes
    }

    pub fn facet(&self) -> Option<&Arc<FilterChoices>> {
        self.facet.as_ref()
    }

    pub fn set_facet(&mut self, facet: Option<Arc<FilterChoices>>) {
        self.rows = facet
            .as_ref()
            .and_then(|f| f.values.as_ref())
            .into_iter()
            .flatten()
            .map(|choice| {
                let label = crate::ui::preview::value_preview(&choice.label);
                ChoiceRow {
                    accessible: format!("{label}, {}", crate::counted(choice.count, "row")).into(),
                    label,
                    count: crate::ui::messages::format_count(choice.count).into(),
                    listed: self.values.contains(&choice.value),
                }
            })
            .collect();
        self.facet = facet;
    }

    pub fn exact_description(&self) -> String {
        crate::ui::preview::exact_description(self.values.iter(), self.excluded)
    }

    pub fn rows(&self) -> &[ChoiceRow] {
        &self.rows
    }

    pub fn value_checked(&self, index: usize) -> bool {
        self.missing != MissingPolicy::Only && (self.rows[index].listed != self.excluded)
    }

    pub fn reset(&mut self) {
        self.clear_values();
        *self = Self {
            facet: self.facet.take(),
            rows: std::mem::take(&mut self.rows),
            ..Self::default()
        };
    }

    fn clear_values(&mut self) {
        self.values.clear();
        for row in &mut self.rows {
            row.listed = false;
        }
    }

    pub fn toggle_include_missing(&mut self) {
        self.begin_value_edit();
        self.missing = MissingPolicy::include(self.missing == MissingPolicy::Exclude);
    }

    pub fn select_all(&mut self, selected: bool) {
        self.clear_values();
        self.excluded = selected;
        self.missing = MissingPolicy::include(selected);
    }

    /// Checks or unchecks the listed values at `indices` and leaves the other values and the
    /// missing-value choice as they are.
    pub fn select_values(
        &mut self,
        source: &Arc<FilterChoices>,
        indices: &[usize],
        selected: bool,
    ) {
        let Some(choices) = self.current_choices(source) else {
            return;
        };
        self.mode = Mode::Values;
        self.begin_value_edit();
        let listed = selected != self.excluded;
        for &index in indices {
            let value = &choices[index].value;
            if listed {
                self.values.insert(value.clone());
            } else {
                self.values.remove(value);
            }
            self.rows[index].listed = listed;
        }
    }

    /// The Only policy shows all present values unchecked. An edit starts from that selection.
    fn begin_value_edit(&mut self) {
        if self.missing == MissingPolicy::Only {
            self.clear_values();
            self.excluded = false;
            self.missing = MissingPolicy::Include;
        }
    }

    // A row or All Matching click can arrive after a new facet has replaced the list.
    fn current_choices<'a>(
        &self,
        source: &'a Arc<FilterChoices>,
    ) -> Option<&'a [gewu_core::ValueChoice]> {
        self.facet()
            .filter(|current| Arc::ptr_eq(current, source))?;
        source.values.as_deref()
    }

    pub fn toggle(&mut self, source: &Arc<FilterChoices>, index: usize) {
        let Some(choices) = self.current_choices(source) else {
            return;
        };
        let value = &choices[index].value;
        self.mode = Mode::Values;
        self.begin_value_edit();
        self.rows[index].listed = if self.values.remove(value) {
            false
        } else {
            self.values.insert(value.clone())
        };
    }

    pub fn filter(&self, fields: FilterFields<'_>, floating_point: bool) -> Option<Filter> {
        if self.missing == MissingPolicy::Only {
            return Some(Filter::OnlyNulls);
        }
        let condition = match self.mode {
            Mode::Values if self.has_exact_condition() => Some(FilterCondition::Exact {
                values: self.values.iter().cloned().collect(),
                exclude: self.excluded,
            }),
            Mode::Text if !fields.text.is_empty() => Some(FilterCondition::Text {
                text: fields.text.to_owned(),
                mode: self.comparison,
                case_sensitive: self.case_sensitive,
            }),
            Mode::Range => self.range.condition(fields, floating_point),
            _ => None,
        };
        condition
            .map(|condition| Filter::Condition {
                condition,
                include_nulls: self.missing == MissingPolicy::Include,
            })
            .or((self.missing == MissingPolicy::Exclude).then_some(Filter::NotNull))
    }
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
