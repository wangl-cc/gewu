//! Per-column editor. All counts and range bounds come from this column's facet.
mod choices;
mod range;
mod render;

use std::sync::Arc;

use choices::ChoiceRow;
use gewu_app::AppliedView;
use gewu_core::{
    AxisScale, ColumnId, ColumnInfo, Filter, FilterChoices, RangeHistogram, TextMatch,
};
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

const PREVIEW_BINS: u32 = 40;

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

/// Loading the column's facet and, for a range filter, its distribution.
enum Load {
    Loading(#[expect(dead_code, reason = "held to cancel the read when replaced")] Task<()>),
    /// The facet is in the draft. `preview` holds the distribution once a range needed it.
    Ready {
        preview: Option<Arc<Option<RangeHistogram>>>,
    },
    Failed(gewu_core::Error),
}

pub(crate) struct FilterEditor {
    snapshot: AppliedView,
    column: ColumnInfo,
    draft: Draft,
    rows: Vec<ChoiceRow>,
    matches: Vec<usize>,
    search_task: Option<Task<()>>,
    load: Load,
    drag: Option<Brush>,
    /// The histogram is one stop in the tab order. The keyboard moves between its bins.
    bins_focus: FocusHandle,
    focused_bin: usize,
    hovered_handle: Option<&'static str>,
    scale: AxisScale,
    log_counts: bool,
    display_options: bool,
    value_search: Entity<InputState>,
    text: Entity<InputState>,
    low: Entity<InputState>,
    high: Entity<InputState>,
    brushed_bounds: [Option<String>; 2],
    _bound_changes: [Subscription; 2],
    _value_search_changes: Subscription,
}

impl EventEmitter<FilterEvent> for FilterEditor {}

impl FilterEditor {
    pub(crate) fn new(
        snapshot: AppliedView,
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
                    if matches!(event, InputEvent::Change)
                        && editor.brushed_bounds[index].as_deref()
                            != Some(input.read(cx).value().as_ref())
                    {
                        editor.brushed_bounds[index] = None;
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
        let mut this = Self {
            snapshot,
            column,
            draft,
            rows: Vec::new(),
            matches: Vec::new(),
            search_task: None,
            load: Load::Ready { preview: None },
            scale: AxisScale::Linear,
            drag: None,
            bins_focus: cx.focus_handle().tab_stop(true),
            focused_bin: 0,
            hovered_handle: None,
            log_counts: false,
            display_options: false,
            value_search,
            text,
            low,
            high,
            brushed_bounds: [None, None],
            _bound_changes: bound_changes,
            _value_search_changes: value_search_changes,
        };
        this.load(cx);
        this
    }

    fn applied_filter(&self) -> Option<&Filter> {
        self.snapshot
            .query()
            .filters
            .iter()
            .find(|entry| entry.column == self.column.id)
            .map(|entry| &entry.filter)
    }

    fn current_filter(&self, cx: &App) -> Option<Filter> {
        self.draft.filter(FilterFields {
            text: &self.text.read(cx).value(),
            low: &self.low.read(cx).value(),
            high: &self.high.read(cx).value(),
        })
    }

    pub(crate) fn set_snapshot(&mut self, snapshot: AppliedView, cx: &mut Context<Self>) {
        let changed = !Arc::ptr_eq(snapshot.filtered(), self.snapshot.filtered());
        self.snapshot = snapshot;
        if changed {
            self.draft.set_facet(None);
            self.rows.clear();
            self.matches.clear();
            self.search_task = None;
            self.load(cx);
            cx.notify();
        }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let snapshot = self.snapshot.clone();
        let id = self.column.id;
        let capabilities = self.column.capabilities;
        let scale = self.scale;
        let mode = self.draft.mode;
        let keep_exact = self.draft.has_exact_condition();
        self.drag = None;
        self.hovered_handle = None;
        self.load = Load::Loading(cx.spawn(async move |this, cx| {
            let result: gewu_core::Result<_> = cx
                .background_spawn(async move {
                    let cache = snapshot.analyses();
                    let facet = cache.filter_choices(id)?;
                    let modes = Draft::modes(capabilities, facet.values.is_some() || keep_exact);
                    let mode = if modes.contains(&mode) {
                        mode
                    } else {
                        modes[0]
                    };
                    let preview = if mode == Mode::Range {
                        Some(cache.filter_distribution(id, PREVIEW_BINS, scale)?)
                    } else {
                        None
                    };
                    Ok((facet, modes, preview))
                })
                .await;
            let _ = this.update(cx, |editor, cx| {
                editor.load = match result {
                    Ok((facet, modes, preview)) => {
                        if !modes.contains(&editor.draft.mode) {
                            editor.draft.mode = modes[0];
                        }
                        editor.install_choices(facet, cx);
                        Load::Ready { preview }
                    }
                    Err(error) => Load::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    /// The range distribution, once loaded and when the column has one.
    fn preview(&self) -> Option<&RangeHistogram> {
        match &self.load {
            Load::Ready {
                preview: Some(preview),
            } => preview.as_ref().as_ref(),
            _ => None,
        }
    }

    fn load_error(&self) -> Option<&gewu_core::Error> {
        match &self.load {
            Load::Failed(error) => Some(error),
            _ => None,
        }
    }

    fn bin_edges(&self, cx: &App) -> BinEdges {
        let Some(h) = self.preview() else {
            return BinEdges::default();
        };
        let low = self.low.read(cx).value();
        let high = self.high.read(cx).value();
        if low.is_empty() && high.is_empty() {
            return BinEdges::default();
        }
        let first = if low.is_empty() {
            Some(0)
        } else {
            h.ranges
                .iter()
                .position(|b| b.min.as_ref().is_some_and(|v| v.value == low.as_ref()))
        };
        let last = if high.is_empty() {
            h.ranges.len().checked_sub(1)
        } else {
            h.ranges
                .iter()
                .rposition(|b| b.max.as_ref().is_some_and(|v| v.value == high.as_ref()))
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
        // Only the exact Core text goes back to the query, including Decimal256 and nanoseconds.
        let bound = |edge: &Option<gewu_core::RangeBound>| {
            edge.as_ref().map(|b| b.value.clone()).unwrap_or_default()
        };
        let low = first
            .and_then(|i| histogram.ranges.get(i))
            .map(|bin| bound(&bin.min));
        let high = last
            .and_then(|i| histogram.ranges.get(i))
            .map(|bin| bound(&bin.max));
        for (index, (input, edit)) in [(&self.low, low), (&self.high, high)]
            .into_iter()
            .enumerate()
        {
            if let Some(exact) = edit
                && input.read(cx).value().as_ref() != exact
            {
                self.brushed_bounds[index] = Some(exact.clone());
                input.update(cx, |input, cx| input.set_value(exact, window, cx));
                cx.notify();
            }
        }
    }

    fn select_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.draft.mode = mode;
        self.hovered_handle = None;
        if mode == Mode::Range && !matches!(self.load, Load::Ready { preview: Some(_) }) {
            self.load(cx);
        }
        cx.notify();
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.draft.reset();
        let modes = Draft::modes(
            self.column.capabilities,
            self.draft.facet().is_some_and(|f| f.values.is_some()),
        );
        self.drag = None;
        for input in [&self.value_search, &self.text, &self.low, &self.high] {
            input.update(cx, |field, cx| field.set_value("", window, cx));
        }
        self.search_choices(cx);
        self.select_mode(modes[0], cx);
    }
}
