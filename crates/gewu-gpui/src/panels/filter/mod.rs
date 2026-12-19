//! Per-column editor. All counts and range bounds come from this column's facet.
mod choices;
mod range;
mod render;

use std::sync::Arc;

use choices::ChoiceSearch;
use gewu_app::{Analyses, AppliedView};
use gewu_core::{ColumnId, ColumnInfo, Filter, FilterChoices, RangeHistogram, TextMatch};
use gpui_kit::{
    base::{
        self,
        input::{Input, InputEvent, InputState},
    },
    *,
};

use super::{
    charts,
    draft::{Draft, FilterFields, MissingControl, MissingPolicy, Mode},
    row,
};

pub(crate) enum FilterEvent {
    Apply(ColumnId, Option<Filter>),
    Close,
}

#[derive(Copy, Clone, PartialEq)]
enum Brush {
    Minimum {
        last: usize,
    },
    Maximum {
        first: usize,
    },
    Extend {
        anchor: usize,
    },
    Pan {
        start: usize,
        lower: usize,
        upper: usize,
    },
}

impl Brush {
    /// Only the endpoints controlled by this gesture snap to bin edges.
    fn edits(self, at: usize, n: usize) -> (Option<usize>, Option<usize>) {
        match self {
            Self::Minimum { last } => (Some(at.min(last)), None),
            Self::Maximum { first } => (None, Some(at.max(first))),
            Self::Extend { anchor } => (Some(anchor.min(at)), Some(anchor.max(at))),
            Self::Pan {
                start,
                lower,
                upper,
            } => {
                let shift = (at as isize - start as isize)
                    .clamp(-(lower as isize), (n - 1 - upper) as isize);
                (
                    Some(lower.saturating_add_signed(shift)),
                    Some(upper.saturating_add_signed(shift)),
                )
            }
        }
    }
}

/// A typed bound may fall between bins. Its opposite handle can still follow the brush.
#[derive(Default)]
struct BinEdges {
    first: Option<usize>,
    last: Option<usize>,
}

impl BinEdges {
    fn span(&self) -> Option<(usize, usize)> {
        self.first.zip(self.last).filter(|(a, b)| a <= b)
    }
}

enum Preview {
    Idle,
    Loading { _task: Task<()> },
    Ready(Arc<Option<RangeHistogram>>),
    Failed(gewu_core::Error),
}

pub(crate) struct FilterEditor {
    analyses: Arc<Analyses>,
    applied_filter: Option<Filter>,
    column: ColumnInfo,
    draft: Draft,
    search: ChoiceSearch,
    choices: Task<()>,
    choice_error: Option<gewu_core::Error>,
    preview: Preview,
    drag: Option<Brush>,
    /// The histogram is one stop in the tab order. The keyboard moves between its bins.
    bins_focus: FocusHandle,
    focused_bin: usize,
    hovered_handle: Option<&'static str>,
    display: charts::HistogramDisplay,
    value_search: Entity<InputState>,
    text: Entity<InputState>,
    low: Entity<InputState>,
    high: Entity<InputState>,
    _bound_changes: [Subscription; 2],
    _value_search_changes: Subscription,
}

impl EventEmitter<FilterEvent> for FilterEditor {}

impl FilterEditor {
    pub(crate) fn new(
        snapshot: &AppliedView,
        column: ColumnInfo,
        requested_filter: Option<&Filter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (draft, fields) = Draft::from_filter(requested_filter);
        let mut field = |placeholder: &'static str, value: &str| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .default_value(value.to_owned())
            })
        };
        let value_search = field("Search values", "");
        let text = field("Text to match", fields.text);
        let low = field("No minimum", fields.low);
        let high = field("No maximum", fields.high);
        let bound_changes = [(0, &low), (1, &high)].map(|(index, input)| {
            cx.subscribe(
                input,
                move |editor: &mut Self, input, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        editor.draft.range.edit(index, &input.read(cx).value());
                    }
                    if matches!(
                        event,
                        InputEvent::Change | InputEvent::Focus | InputEvent::Blur
                    ) {
                        cx.notify();
                    }
                },
            )
        });
        let value_search_changes = cx.subscribe(
            &value_search,
            |editor: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    editor.search_choices(cx);
                    cx.notify();
                }
            },
        );
        Self {
            choices: Self::load_choices(snapshot.analyses().clone(), column.id, cx),
            analyses: snapshot.analyses().clone(),
            applied_filter: snapshot.query().filter(column.id).cloned(),
            column,
            draft,
            search: ChoiceSearch::default(),
            choice_error: None,
            preview: Preview::Idle,
            display: charts::HistogramDisplay::default(),
            drag: None,
            bins_focus: cx.focus_handle().tab_stop(true),
            focused_bin: 0,
            hovered_handle: None,
            value_search,
            text,
            low,
            high,
            _bound_changes: bound_changes,
            _value_search_changes: value_search_changes,
        }
    }

    fn current_filter(&self, cx: &App) -> Option<Filter> {
        self.draft.filter(
            FilterFields {
                text: &self.text.read(cx).value(),
                low: &self.low.read(cx).value(),
                high: &self.high.read(cx).value(),
            },
            self.column.floating_point,
        )
    }

    pub(crate) fn set_snapshot(&mut self, snapshot: &AppliedView, cx: &mut Context<Self>) {
        if !Arc::ptr_eq(snapshot.analyses(), &self.analyses) {
            self.analyses = snapshot.analyses().clone();
            self.applied_filter = snapshot.query().filter(self.column.id).cloned();
            self.draft.set_facet(None);
            self.search = ChoiceSearch::default();
            self.choice_error = None;
            self.preview = Preview::Idle;
            self.drag = None;
            self.hovered_handle = None;
            self.choices = Self::load_choices(self.analyses.clone(), self.column.id, cx);
            cx.notify();
        }
    }

    fn load_choices(cache: Arc<Analyses>, id: ColumnId, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { cache.filter_choices(id) })
                .await;
            let _ = this.update(cx, |editor, cx| {
                match result {
                    Ok(facet) => {
                        let modes = Draft::modes(
                            editor.column.capabilities,
                            facet.values.is_some() || editor.draft.has_exact_condition(),
                        );
                        if !modes.contains(&editor.draft.mode) {
                            editor.draft.mode = modes[0];
                        }
                        editor.draft.set_facet(Some(facet));
                        editor.search_choices(cx);
                        if editor.draft.mode == Mode::Range {
                            editor.load_preview(cx);
                        }
                    }
                    Err(error) => editor.choice_error = Some(error),
                }
                cx.notify();
            });
        })
    }

    fn load_preview(&mut self, cx: &mut Context<Self>) {
        let cache = self.analyses.clone();
        let id = self.column.id;
        let scale = self.display.scale;
        self.drag = None;
        self.hovered_handle = None;
        self.preview = Preview::Loading {
            _task: cx.spawn(async move |this, cx| {
                let result = cx
                    .background_spawn(async move {
                        cache.filter_distribution(id, charts::DEFAULT_BINS, scale)
                    })
                    .await;
                let _ = this.update(cx, |editor, cx| {
                    editor.preview = match result {
                        Ok(histogram) => Preview::Ready(histogram),
                        Err(error) => Preview::Failed(error),
                    };
                    cx.notify();
                });
            }),
        };
    }

    fn preview(&self) -> Option<&RangeHistogram> {
        match &self.preview {
            Preview::Ready(preview) => preview.as_ref().as_ref(),
            _ => None,
        }
    }

    fn bin_edges(&self, cx: &App) -> BinEdges {
        let Some(h) = self.preview() else {
            return BinEdges::default();
        };
        let low = self.low.read(cx).value();
        let high = self.high.read(cx).value();
        if !self.draft.range.visible(&low, &high) {
            return BinEdges::default();
        }
        let first = if low.is_empty() {
            Some(0)
        } else {
            h.ranges.iter().position(|b| {
                b.min
                    .as_ref()
                    .is_some_and(|v| self.draft.range.matches(0, &low, v))
            })
        };
        let last = if high.is_empty() {
            h.ranges.len().checked_sub(1)
        } else {
            h.ranges.iter().rposition(|b| {
                b.max
                    .as_ref()
                    .is_some_and(|v| self.draft.range.matches(1, &high, v))
            })
        };
        BinEdges { first, last }
    }

    fn start_brush(
        &mut self,
        at: usize,
        extend: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drag = Some(match self.bin_edges(cx).span() {
            Some((a, b)) if extend => Brush::Extend {
                anchor: if at.abs_diff(a) < at.abs_diff(b) {
                    b
                } else {
                    a
                },
            },
            Some((a, b)) if a != b && at == a => Brush::Extend { anchor: b },
            Some((a, b)) if a != b && at == b => Brush::Extend { anchor: a },
            Some((a, b)) if a < at && at < b => Brush::Pan {
                start: at,
                lower: a,
                upper: b,
            },
            _ => Brush::Extend { anchor: at },
        });
        self.brush(at, window, cx);
    }

    /// Move the keyboard to the bin `to` picks from the current one and the bin count.
    fn step_bin(&mut self, to: impl FnOnce(usize, usize) -> usize, cx: &mut Context<Self>) {
        let n = self.preview().map_or(0, |h| h.ranges.len());
        let Some(last) = n.checked_sub(1) else {
            return;
        };
        self.focused_bin = to(self.focused_bin.min(last), n).min(last);
        cx.notify();
    }

    /// The keyboard's counterpart of clicking the focused bin, or Shift-clicking it.
    fn choose_focused_bin(&mut self, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.preview().map_or(0, |h| h.ranges.len());
        if n == 0 {
            return;
        }
        let at = self.focused_bin.min(n - 1);
        self.start_brush(at, extend, window, cx);
        self.drag = None;
    }

    fn brush(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(drag), Some(histogram)) = (self.drag, self.preview()) else {
            return;
        };
        let (first, last) = drag.edits(index, histogram.ranges.len());
        let low = first
            .and_then(|i| histogram.ranges.get(i))
            .map(|bin| bin.min.clone());
        let high = last
            .and_then(|i| histogram.ranges.get(i))
            .map(|bin| bin.max.clone());
        for (index, (input, edit)) in [(&self.low, low), (&self.high, high)]
            .into_iter()
            .enumerate()
        {
            if let Some(edge) = edit {
                self.draft.range.brush(index, edge.map(Into::into));
                let text = self
                    .draft
                    .range
                    .edge(index)
                    .map_or("", gewu_core::RangeInput::text);
                if input.read(cx).value().as_ref() != text {
                    input.update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
                }
            }
        }
        cx.notify();
    }

    fn select_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.draft.mode = mode;
        self.hovered_handle = None;
        if mode == Mode::Range && matches!(self.preview, Preview::Idle | Preview::Failed(_)) {
            self.load_preview(cx);
        }
        cx.notify();
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(facet) = self.draft.facet() else {
            return;
        };
        let modes = Draft::modes(self.column.capabilities, facet.values.is_some());
        self.draft.reset();
        self.drag = None;
        for input in [&self.value_search, &self.text, &self.low, &self.high] {
            input.update(cx, |field, cx| field.set_value("", window, cx));
        }
        self.search_choices(cx);
        self.select_mode(modes[0], cx);
    }
}
