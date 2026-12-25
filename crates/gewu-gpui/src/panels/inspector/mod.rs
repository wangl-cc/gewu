//! The selection inspected here is independent of the keyboard selection in the table.
mod column;
pub(super) mod controls;
mod sections;

use std::sync::Arc;

use gewu_app::{Analyses, TableSnapshot, VisibleColumns};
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

#[derive(Clone, Copy, PartialEq, Eq)]
struct ColumnPage {
    selected: Option<ColumnId>,
    expansion: SectionExpansion,
    bins: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ChartPage {
    x: Option<ColumnId>,
    y: Option<ColumnId>,
    x_scale: AxisScale,
    y_scale: AxisScale,
    limit: u32,
}

/// Only the active page's inputs can invalidate its result.
#[derive(PartialEq, Eq)]
enum Analysis {
    Column(ColumnPage, AxisScale),
    Chart(ChartPage),
}

enum Showing {
    Empty,
    Loading {
        _task: Task<()>,
    },
    Column(ColumnResults),
    Chart {
        chart: Entity<ScatterChart>,
        _observation: Subscription,
    },
    Failed(gewu_core::Error),
}

const DEFAULT_SCATTER_LIMIT: u32 = 2048;

pub(crate) struct Inspector {
    /// Whether this document shows the panel now. A hidden panel loads nothing.
    visible: bool,
    analyses: Arc<Analyses>,
    columns: VisibleColumns,
    width: f32,
    page: Page,
    column: ColumnPage,
    chart: ChartPage,
    /// The cell revealed by a scatter click, retained across chart rebuilds until selection
    /// changes.
    marked_point: Option<(ColumnId, SourceRow)>,
    histogram: charts::HistogramDisplay,
    scatter_options_open: bool,
    showing: Showing,
}

impl Inspector {
    pub(crate) fn new(snapshot: &TableSnapshot, cx: &mut Context<Self>) -> Self {
        let mut inspector = Self::hidden(snapshot);
        inspector.set_visible(true, cx);
        inspector
    }

    pub(crate) fn hidden(snapshot: &TableSnapshot) -> Self {
        let mut inspector = Self {
            visible: false,
            analyses: snapshot.applied().analyses().clone(),
            columns: snapshot.columns().clone(),
            width: 300.,
            page: Page::Column,
            column: ColumnPage {
                selected: None,
                expansion: SectionExpansion::default(),
                bins: charts::DEFAULT_BINS,
            },
            chart: ChartPage {
                x: None,
                y: None,
                x_scale: AxisScale::Linear,
                y_scale: AxisScale::Linear,
                limit: DEFAULT_SCATTER_LIMIT,
            },
            marked_point: None,
            histogram: charts::HistogramDisplay::default(),
            scatter_options_open: false,
            showing: Showing::Empty,
        };
        inspector.repair_selection();
        inspector
    }

    pub(crate) fn is_visible(&self) -> bool {
        self.visible
    }

    pub(crate) fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.edit(cx, |p| p.visible = visible);
    }

    pub(crate) fn plotted_column(&self, chart_id: EntityId) -> Option<ColumnId> {
        match &self.showing {
            Showing::Chart { chart, .. } if chart.entity_id() == chart_id => self.chart.y,
            _ => None,
        }
    }

    pub(crate) fn marked_point(&self) -> Option<(ColumnId, SourceRow)> {
        self.marked_point
    }

    fn marked_row(&self) -> Option<SourceRow> {
        let (column, row) = self.marked_point?;
        (self.chart.y == Some(column)).then_some(row)
    }

    pub(crate) fn mark_scatter(&mut self, cell: Option<(ColumnId, SourceRow)>, cx: &mut App) {
        self.marked_point = cell;
        if let Showing::Chart { chart, .. } = &self.showing {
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
    pub(crate) fn set_dataset(&mut self, snapshot: &TableSnapshot, cx: &mut Context<Self>) {
        (self.column.selected, self.chart.x, self.chart.y) = (None, None, None);
        self.marked_point = None;
        self.histogram.open = false;
        self.scatter_options_open = false;
        self.set_context(snapshot, cx);
    }

    pub(crate) fn set_context(&mut self, snapshot: &TableSnapshot, cx: &mut Context<Self>) {
        self.edit(cx, |panel| {
            panel.analyses = snapshot.applied().analyses().clone();
            panel.columns = snapshot.columns().clone();
            panel.repair_selection();
        });
    }

    fn repair_selection(&mut self) {
        if self.info(self.column.selected).is_none() {
            self.column.selected = self.columns.iter().next().map(|c| c.id);
        }
        let plottable = |c: &ColumnInfo| c.capabilities.scatter;
        if !self.info(self.chart.x).is_some_and(plottable) {
            self.chart.x = None;
        }
        if !self.info(self.chart.y).is_some_and(plottable) {
            self.chart.y = self.columns.iter().find(|c| plottable(c)).map(|c| c.id);
        }
    }

    pub(crate) fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.edit(cx, |p| {
            p.visible = true;
            p.page = page;
        });
    }

    pub(crate) fn inspect(&mut self, column: ColumnId, cx: &mut Context<Self>) {
        if self.info(Some(column)).is_some() {
            self.edit(cx, |p| {
                p.visible = true;
                p.page = Page::Column;
                p.column.selected = Some(column);
            });
        }
    }

    fn info(&self, id: Option<ColumnId>) -> Option<&ColumnInfo> {
        let id = id?;
        self.columns.iter().find(|col| col.id == id)
    }

    fn analysis(&self) -> Analysis {
        match self.page {
            Page::Column => Analysis::Column(self.column, self.histogram.scale),
            Page::Chart => Analysis::Chart(self.chart),
        }
    }

    fn edit(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Self)) {
        let rows = self.analyses.clone();
        let before = self.analysis();
        edit(self);
        let changed = !Arc::ptr_eq(&rows, &self.analyses) || before != self.analysis();
        if changed || (!self.visible && matches!(self.showing, Showing::Loading { .. })) {
            self.showing = Showing::Empty;
        }
        if self.visible && matches!(self.showing, Showing::Empty) {
            self.load(cx);
        }
        cx.notify();
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.showing = Showing::Empty;
        let rows = self.analyses.clone();
        let scale = |col: Option<&ColumnInfo>, value| {
            if col.is_some_and(|c| c.capabilities.logarithmic) {
                value
            } else {
                AxisScale::Linear
            }
        };
        let task = match self.analysis() {
            Analysis::Column(page, scale_choice) => {
                let Some(column) = self.info(page.selected).cloned() else {
                    return;
                };
                let scale = scale(Some(&column), scale_choice);
                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_spawn(async move {
                            ColumnResults::load(&rows, column, page.expansion, page.bins, scale)
                        })
                        .await;
                    let _ = this.update(cx, |panel, cx| {
                        panel.showing = Showing::Column(result);
                        cx.notify();
                    });
                })
            }
            Analysis::Chart(page) => {
                let Some(column) = self.info(page.y) else {
                    return;
                };
                let y = column.id;
                let x_scale = scale(self.info(page.x), page.x_scale);
                let y_scale = scale(Some(column), page.y_scale);
                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_spawn(async move {
                            rows.scatter(page.x, y, page.limit, x_scale, y_scale)
                        })
                        .await;
                    let _ = this.update(cx, |panel, cx| {
                        panel.showing = match result {
                            Ok(sample) => panel.show_chart(sample, x_scale, y_scale, cx),
                            Err(error) => Showing::Failed(error),
                        };
                        cx.notify();
                    });
                })
            }
        };
        self.showing = Showing::Loading { _task: task };
    }

    fn show_chart(
        &self,
        sample: Arc<ScatterResult>,
        x_scale: AxisScale,
        y_scale: AxisScale,
        cx: &mut Context<Self>,
    ) -> Showing {
        let chart = cx.new(|cx| {
            let mut chart = ScatterChart::new(sample, x_scale, y_scale, cx);
            chart.mark(self.marked_row());
            chart
        });
        Showing::Chart {
            _observation: cx.observe(&chart, |_, _, cx| cx.notify()),
            chart,
        }
    }

    fn select(&mut self, picker: Picker, column: Option<ColumnId>, cx: &mut Context<Self>) {
        self.edit(cx, |p| match picker {
            Picker::Column => p.column.selected = column,
            Picker::X => p.chart.x = column,
            Picker::Y => p.chart.y = column,
        });
    }
}

struct ResizeInspector;

impl Render for Inspector {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = crate::theme::GewuPalette::get(cx);
        // The handle draws the line that separates the panel from the table.
        let resize = base::resize_handle("inspector-resize", Axis::Horizontal)
            .inside(base::HandleEdge::Leading)
            .on_drag(ResizeInspector, |_, _, _, cx| cx.new(|_| Empty));
        div()
            .id("inspector")
            .relative()
            .h_full()
            .w(px(self.width))
            .max_w(relative(0.60))
            .flex_none()
            .bg(colors.surface)
            .on_drag_move::<ResizeInspector>(cx.listener(
                |panel, event: &DragMoveEvent<ResizeInspector>, _, cx| {
                    panel.width = (event.bounds.right() - event.event.position.x)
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
            let selected = self.page == page;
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
        match self.page {
            Page::Column => {
                pane = pane.child(self.picker(
                    Picker::Column,
                    "Inspect column",
                    self.column.selected,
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
                        .child(self.picker(Picker::X, "X axis", self.chart.x, window, cx))
                        .child(self.picker(Picker::Y, "Y axis", self.chart.y, window, cx)),
                );
            }
        }
        pane = match &self.showing {
            Showing::Empty => pane.child("No plottable columns"),
            Showing::Loading { .. } => pane.child("Loading analysis…"),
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
            Showing::Chart { chart, .. } => {
                let has_plot = chart.read(cx).has_plot();
                let summary = has_plot.then(|| chart.read(cx).summary_text());
                let omissions = chart.read(cx).omissions(self.analyses.row_count());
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
