//! The selection inspected here is independent of the keyboard selection in the table.
mod column;
pub(super) mod controls;
mod sections;

use std::sync::Arc;

use gewu_app::AppliedView;
use gewu_core::{
    AnalysisField, AxisScale, ColumnId, ColumnInfo, LengthSummary, NumericStatistics,
    RangeHistogram, ScatterResult, SourceRow,
};
use gpui_kit::{
    base::{self, TestSupportExt},
    *,
};
use sections::{ColumnResults, SectionData, SectionExpansion};

use super::charts::{self, ScatterChart};
use crate::ui::{button, segment, segmented_tabs, style::RoleStyles};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Column,
    Chart,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Picker {
    Column,
    X,
    Y,
}

enum Loaded {
    Column(ColumnResults),
    Chart(Arc<ScatterResult>),
}
enum Showing {
    Empty,
    Loading,
    Column(ColumnResults),
    Chart(Entity<ScatterChart>),
    Failed(gewu_core::Error),
}

const DEFAULT_SCATTER_LIMIT: u32 = 2048;

#[derive(Clone, Copy)]
struct InspectorSettings {
    width: f32,
    expansion: SectionExpansion,
    page: Page,
    bins: u32,
    x_scale: AxisScale,
    y_scale: AxisScale,
    limit: u32,
}

impl Default for InspectorSettings {
    fn default() -> Self {
        Self {
            width: 300.,
            expansion: SectionExpansion::default(),
            page: Page::Column,
            bins: charts::DEFAULT_BINS,
            x_scale: AxisScale::Linear,
            y_scale: AxisScale::Linear,
            limit: DEFAULT_SCATTER_LIMIT,
        }
    }
}

pub(crate) struct Inspector {
    /// Whether this document shows the panel now. A hidden panel loads nothing.
    visible: bool,
    snapshot: AppliedView,
    columns: Vec<ColumnInfo>,
    selected: Option<ColumnId>,
    x: Option<ColumnId>,
    y: Option<ColumnId>,
    /// The cell revealed by a scatter click, retained across chart rebuilds until selection
    /// changes.
    marked_point: Option<(ColumnId, SourceRow)>,
    settings: InspectorSettings,
    histogram: charts::HistogramDisplay,
    scatter_options_open: bool,
    showing: Showing,
    _chart_observation: Option<Subscription>,
    task: Option<Task<()>>,
}

impl Inspector {
    pub(crate) fn new(
        snapshot: AppliedView,
        visible_columns: Vec<ColumnInfo>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut inspector = Self {
            visible: true,
            snapshot,
            columns: visible_columns,
            selected: None,
            x: None,
            y: None,
            marked_point: None,
            settings: InspectorSettings::default(),
            histogram: charts::HistogramDisplay::default(),
            scatter_options_open: false,
            showing: Showing::Empty,
            _chart_observation: None,
            task: None,
        };
        inspector.repair_selection();
        inspector.load(cx);
        inspector
    }

    pub(crate) fn is_visible(&self) -> bool {
        self.visible
    }

    pub(crate) fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.visible == visible {
            return;
        }
        self.visible = visible;
        if visible && matches!(self.showing, Showing::Empty) {
            self.load(cx);
        } else if !visible && matches!(self.showing, Showing::Loading) {
            self.task = None;
            self.showing = Showing::Empty;
        }
        cx.notify();
    }

    pub(crate) fn plotted_column(&self, chart_id: EntityId) -> Option<ColumnId> {
        match &self.showing {
            Showing::Chart(chart) if chart.entity_id() == chart_id => self.y,
            _ => None,
        }
    }

    pub(crate) fn marked_point(&self) -> Option<(ColumnId, SourceRow)> {
        self.marked_point
    }

    fn marked_row(&self) -> Option<SourceRow> {
        let (column, row) = self.marked_point?;
        (self.y == Some(column)).then_some(row)
    }

    pub(crate) fn mark_scatter(&mut self, cell: Option<(ColumnId, SourceRow)>, cx: &mut App) {
        self.marked_point = cell;
        if let Showing::Chart(chart) = &self.showing {
            let row = self.marked_row();
            // A scatter click dispatches the table action while the chart is still borrowed.
            let chart = chart.downgrade();
            cx.defer(move |cx| {
                let _ = chart.update(cx, |chart, cx| {
                    chart.mark(row);
                    cx.notify();
                });
            });
        }
    }

    /// Show another dataset. Column choices do not carry over to it; the panel's
    /// page, sizes and chart options do.
    pub(crate) fn set_dataset(
        &mut self,
        snapshot: AppliedView,
        visible_columns: Vec<ColumnInfo>,
        cx: &mut Context<Self>,
    ) {
        self.snapshot = snapshot;
        self.columns = visible_columns;
        (self.selected, self.x, self.y) = (None, None, None);
        self.marked_point = None;
        self.histogram.open = false;
        self.scatter_options_open = false;
        self.repair_selection();
        self.load(cx);
        cx.notify();
    }

    /// Follow a new query or column order of the same dataset.
    pub(crate) fn set_context(
        &mut self,
        snapshot: AppliedView,
        visible_columns: Vec<ColumnInfo>,
        cx: &mut Context<Self>,
    ) {
        let same_rows = Arc::ptr_eq(self.snapshot.filtered(), snapshot.filtered());
        let old = (self.selected, self.x, self.y);
        self.snapshot = snapshot;
        self.columns = visible_columns;
        self.repair_selection();
        if !same_rows || old != (self.selected, self.x, self.y) {
            self.load(cx);
        }
        cx.notify();
    }

    fn repair_selection(&mut self) {
        if self.info(self.selected).is_none() {
            self.selected = self.columns.first().map(|c| c.id);
        }
        if self.info(self.x).is_none_or(|c| !c.capabilities.scatter) {
            self.x = None;
        }
        if self.info(self.y).is_none_or(|c| !c.capabilities.scatter) {
            self.y = self
                .columns
                .iter()
                .find(|c| c.capabilities.scatter)
                .map(|c| c.id);
        }
    }

    pub(crate) fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.settings.page != page {
            self.settings.page = page;
            self.load(cx);
            cx.notify();
        }
    }

    pub(crate) fn inspect(&mut self, column: ColumnId, cx: &mut Context<Self>) {
        if self.info(Some(column)).is_some() {
            self.settings.page = Page::Column;
            self.selected = Some(column);
            self.load(cx);
            cx.notify();
        }
    }

    fn info(&self, id: Option<ColumnId>) -> Option<&ColumnInfo> {
        let id = id?;
        self.columns.iter().find(|col| col.id == id)
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.task = None;
        self._chart_observation = None;
        self.showing = Showing::Empty;
        if !self.visible {
            return;
        }
        let page = self.settings.page;
        let desired = if page == Page::Chart {
            self.y
        } else {
            self.selected
        };
        let Some(col) = self.info(desired).cloned() else {
            return;
        };
        let snapshot = self.snapshot.clone();
        let x = self.x;
        let source_x = x.is_none();
        let limit = self.settings.limit;
        let settings = self.settings;
        let bin_scale = if col.capabilities.logarithmic {
            self.histogram.scale
        } else {
            AxisScale::Linear
        };
        let x_scale = if self.info(x).is_some_and(|c| c.capabilities.logarithmic) {
            self.settings.x_scale
        } else {
            AxisScale::Linear
        };
        let y_scale = if col.capabilities.logarithmic {
            self.settings.y_scale
        } else {
            AxisScale::Linear
        };
        self.showing = Showing::Loading;
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    match page {
                        Page::Column => Ok(Loaded::Column(ColumnResults::load(
                            &snapshot, col, settings, bin_scale,
                        ))),
                        Page::Chart => snapshot
                            .analyses()
                            .scatter(x, col.id, limit, x_scale, y_scale)
                            .map(Loaded::Chart),
                    }
                })
                .await;
            let _ = this.update(cx, |inspector, cx| {
                inspector.task = None;
                inspector.showing = match result {
                    Ok(Loaded::Column(result)) => Showing::Column(result),
                    Ok(Loaded::Chart(result)) => {
                        let chart = cx.new(|cx| {
                            let mut chart =
                                ScatterChart::new(result, x_scale, y_scale, source_x, cx);
                            chart.mark(inspector.marked_row());
                            chart
                        });
                        inspector._chart_observation =
                            Some(cx.observe(&chart, |_, _, cx| cx.notify()));
                        Showing::Chart(chart)
                    }
                    Err(error) => Showing::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    fn select(&mut self, picker: Picker, column: Option<ColumnId>, cx: &mut Context<Self>) {
        match picker {
            Picker::Column => self.selected = column,
            Picker::X => self.x = column,
            Picker::Y => self.y = column,
        }
        self.load(cx);
        cx.notify();
    }
}

struct ResizeInspector;

impl Render for Inspector {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = crate::theme::GewuPalette::get(cx);
        let resize = base::resize_handle("inspector-resize", Axis::Horizontal)
            .inside(base::HandleEdge::Leading)
            .on_drag(ResizeInspector, |_, _, _, cx| cx.new(|_| Empty));
        div()
            .id("inspector")
            .relative()
            .h_full()
            .w(px(self.settings.width))
            .max_w(relative(0.60))
            .flex_none()
            .bg(colors.surface)
            .border_l_1()
            .border_color(colors.border)
            .on_drag_move::<ResizeInspector>(cx.listener(
                |panel, event: &DragMoveEvent<ResizeInspector>, _, cx| {
                    panel.settings.width = (event.bounds.right() - event.event.position.x)
                        .as_f32()
                        .clamp(240., 420.);
                    cx.notify();
                },
            ))
            .child(self.contents(window, cx))
            .child(resize)
            .test_support()
    }
}

impl Inspector {
    fn contents(&self, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let colors = crate::theme::GewuPalette::get(cx);
        let mut pane = div()
            .id("inspector-scroll")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .p_3()
            .text_color(colors.foreground)
            .text_body();
        let mut tabs = segmented_tabs("inspector-tabs", "Inspector", window, cx);
        for (page, label) in [(Page::Column, "Column"), (Page::Chart, "Chart")] {
            let selected = self.settings.page == page;
            let tab = base::Tab::new(label)
                .selected(selected)
                .accessibility_label(label)
                .on_click(cx.listener(move |panel, _, _, cx| panel.set_page(page, cx)));
            tabs = tabs.child(segment(tab, label, selected, cx));
        }
        pane = pane.child(tabs);
        if self.columns.is_empty() {
            return pane.child("No visible columns");
        }
        match self.settings.page {
            Page::Column => {
                pane = pane.child(self.picker(
                    Picker::Column,
                    "Inspect column",
                    self.selected,
                    window,
                    cx,
                ))
            }
            Page::Chart => {
                pane = pane.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(self.picker(Picker::X, "X axis", self.x, window, cx))
                        .child(self.picker(Picker::Y, "Y axis", self.y, window, cx)),
                );
            }
        }
        pane = match &self.showing {
            Showing::Empty => pane.child("No plottable columns"),
            Showing::Loading => pane.child("Loading analysis…"),
            Showing::Failed(error) => pane
                .child(
                    crate::ui::errors::inline_warning(crate::ui::errors::message(error))
                        .text_color(colors.danger_text),
                )
                .child(
                    button("retry-analysis", "Retry", false, cx).on_click(cx.listener(
                        |panel, _, _, cx| {
                            panel.load(cx);
                            cx.notify();
                        },
                    )),
                ),
            Showing::Column(results) => pane.child(self.column_view(results, window, cx)),
            Showing::Chart(chart) => {
                let has_plot = chart.read(cx).has_plot();
                let summary = has_plot.then(|| chart.read(cx).summary_text());
                let omissions = chart
                    .read(cx)
                    .omissions(self.snapshot.filtered().row_count());
                let readout = has_plot
                    .then(|| {
                        chart
                            .read(cx)
                            .readout(crate::preferences::Preferences::get(cx).row_number_base)
                    })
                    .flatten();
                pane.child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(chart.clone())
                        .children(omissions.map(|text| {
                            div()
                                .id("scatter-omissions")
                                .role(Role::Label)
                                .aria_label(text.clone())
                                .text_secondary()
                                .text_color(colors.muted_foreground)
                                .child(text)
                                .test_support()
                        }))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .text_secondary()
                                .text_color(colors.muted_foreground)
                                .font_features(crate::theme::tabular_digits())
                                .child(div().min_w_0().truncate().children(summary))
                                .child(self.scatter_limit_popover(window, cx)),
                        )
                        .children(has_plot.then(|| {
                            div()
                                .w_full()
                                .h_4()
                                .flex()
                                .items_center()
                                .text_secondary()
                                .font_features(crate::theme::tabular_digits())
                                .children(readout.map(|readout| {
                                    div()
                                        .id("scatter-readout")
                                        .w_full()
                                        .truncate()
                                        .text_color(colors.foreground)
                                        .aria_label(readout.clone())
                                        .child(readout)
                                        .test_support()
                                }))
                        })),
                )
            }
        };
        pane
    }
}
