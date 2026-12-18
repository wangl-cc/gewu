//! The table's contributions to the document status bar: counts, query state, notices and
//! the applied-condition summaries with their popovers.
use gpui_kit::{assets::IconName, base::TestSupportExt, prelude::FluentBuilder};

use super::*;
use crate::{
    table::Notice,
    ui::{
        compact, container,
        marks::{MARK_SIZE, Mark},
        messages::format_count,
        style::RoleStyles,
    },
};

/// A column name beside its condition truncates at this width.
const NAME_WIDTH: Pixels = px(140.);

/// The applied conditions a status-bar popover lists.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Summary {
    Filters,
    Sorts,
}

impl TableView {
    /// Counts, query progress and operation notices for the document's status bar.
    pub(crate) fn status_items(&self, cx: &App) -> Vec<AnyElement> {
        let colors = crate::theme::GewuPalette::get(cx);
        let rows = self.data.row_count();
        let columns = crate::counted(self.data.columns().len() as u64, "column");
        let row_count = if self.data.applied_query().filters().is_empty() {
            crate::counted(rows, "row")
        } else {
            format!(
                "{} / {}",
                format_count(rows),
                crate::counted(self.data.snapshot().dataset().n_rows() as u64, "row")
            )
        };
        let mut items = vec![
            div()
                .min_w_0()
                .truncate()
                .child(format!("{row_count} · {columns}"))
                .into_any_element(),
        ];
        if let Some(selection) = self.grid.selection() {
            items.push(
                div()
                    .min_w_0()
                    .truncate()
                    .child(format!("{} selected", format_count(selection.row_count())))
                    .into_any_element(),
            );
        }
        if self.data.queries().is_running() {
            items.push(
                div()
                    .min_w_0()
                    .truncate()
                    .child("Applying query…")
                    .into_any_element(),
            );
        }
        if let Some(error) = self.data.queries().error() {
            items.push(
                crate::ui::errors::inline_warning(crate::ui::errors::message(error))
                    .truncate()
                    .text_color(colors.danger_text)
                    .into_any_element(),
            );
        }
        match &self.notice {
            Some(Notice::SelectCellToFilter) if self.grid.selection().is_none() => {
                items.push(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(crate::ui::errors::SELECT_CELL_TO_FILTER)
                        .into_any_element(),
                );
            }
            Some(Notice::CopyFailed(failure)) => {
                items.push(failure_notice(failure.message(), cx));
            }
            Some(Notice::FilterFailed(error) | Notice::ReadFailed(error)) => {
                items.push(failure_notice(crate::ui::errors::message(error), cx));
            }
            _ => {}
        }
        items
    }

    /// Status-bar triggers for the applied filter and sort summaries. The sort summary also
    /// opens from the menu before any rule exists, with a trigger for as long as it stays open.
    pub(crate) fn condition_summaries(
        table: &Entity<Self>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let state = table.read(cx);
        let applied = state.data.applied_query();
        let sorting = state.summary_focus(Summary::Sorts).is_some();
        [
            (Summary::Filters, applied.filters().len()),
            (Summary::Sorts, applied.sorts().len()),
        ]
        .into_iter()
        .filter(|(summary, count)| *count > 0 || (*summary == Summary::Sorts && sorting))
        .map(|(summary, count)| Self::condition_summary(table, summary, count, window, cx))
        .collect()
    }

    fn condition_summary(
        table: &Entity<Self>,
        summary: Summary,
        count: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let colors = crate::theme::GewuPalette::get(cx);
        let focus = table.read(cx).summary_focus(summary).cloned();
        let open = focus.is_some();
        let content = focus.as_ref().map(|focus| match summary {
            Summary::Filters => table.read(cx).filter_summary(table, focus, window, cx),
            Summary::Sorts => Self::sort_summary(table, focus, window, cx),
        });
        let (id, noun, mark) = match summary {
            Summary::Filters => (
                "filter-count",
                "filter",
                Mark::Filtered.element(colors.accent_ink).into_any_element(),
            ),
            Summary::Sorts => (
                "sort-count",
                "sort",
                compact::icon(IconName::ArrowUpDown, cx)
                    .size(px(MARK_SIZE))
                    .into_any_element(),
            ),
        };
        let label = if count == 0 {
            "Not sorted".into()
        } else {
            crate::counted(count as u64, noun)
        };
        base::Popover::new(id)
            .anchor(Anchor::BottomRight)
            .offset(px(4.))
            .open(open)
            .overlay_closable(table.read(cx).controls.menu().is_none())
            .when_some(focus.as_ref(), |popup, focus| popup.track_focus(focus))
            .trigger(crate::ui::status_trigger(id, mark, label, open, cx))
            .on_open_change(window.listener_for(table, move |t, open: &bool, w, cx| {
                if *open {
                    let panel = match summary {
                        Summary::Filters => Panel::Filters,
                        Summary::Sorts => Panel::Sort,
                    };
                    t.open_panel(panel, w, cx);
                } else if t.summary_focus(summary).is_some() {
                    t.close_panel(w, cx);
                }
                cx.notify();
            }))
            .content(move |_, _, _| div().children(content))
            .into_any_element()
    }

    fn summary_focus(&self, summary: Summary) -> Option<&FocusHandle> {
        let panel = self.controls.active_panel()?;
        match (summary, &panel.content) {
            (Summary::Filters, Panel::Filters) | (Summary::Sorts, Panel::Sort) => {
                Some(&panel.focus)
            }
            _ => None,
        }
    }

    fn filter_summary(
        &self,
        table: &Entity<Self>,
        focus: &FocusHandle,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let colors = crate::theme::GewuPalette::get(cx);
        let mut panel =
            container::list_popover("filter-summary", "Active filters", focus, window, cx);
        for entry in self.data.applied_query().filters() {
            let id = entry.column;
            let Some(column) = self.data.columns().iter().find(|c| c.id == id) else {
                continue;
            };
            let raw = id.into_raw() as usize;
            let description = crate::ui::preview::filter_description(column, &entry.filter);
            let edit = compact::row_button(
                ("edit-filter", raw),
                format!("Edit filter on {}, {description}", column.name),
                cx,
            )
            .tooltip(crate::ui::tooltip(description.clone()))
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex_none()
                    .max_w(NAME_WIDTH)
                    .truncate()
                    .child(crate::ui::preview::preview_with_limit(&column.name, 36)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_secondary()
                    .line_height(px(16.))
                    .text_color(colors.muted_foreground)
                    .child(description),
            )
            .on_click(window.listener_for(table, move |t, _, w, cx| {
                t.edit_summarized_filter(id, w, cx)
            }));
            let clear = compact::icon_button(
                ("clear-filter", raw),
                format!("Clear filter on {}", column.name),
                IconName::X,
                cx,
            )
            .on_click(window.listener_for(table, move |t, _, w, cx| {
                t.set_filter(id, None, cx);
                let emptied = t.data.requested_query().filters().is_empty();
                t.summary_edited(emptied, w, cx);
            }));
            panel = panel.child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(edit)
                    .child(clear),
            );
        }
        if self.data.applied_query().filters().len() > 1 {
            panel = panel.child(compact::separator(window, cx)).child(
                compact::row_button("clear-all-filters", "Clear All Filters", cx)
                    .child("Clear All Filters")
                    .on_click(window.listener_for(table, |t, _, w, cx| {
                        t.clear_filters(cx);
                        t.summary_edited(true, w, cx);
                    })),
            );
        }
        panel.into_any_element()
    }

    /// Leave the summary for the column's own filter editor, under its header.
    fn edit_summarized_filter(
        &mut self,
        id: ColumnId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_panel(window, cx);
        let layout = self.layout(cx);
        if let Some(column) = self.data.columns().position(id) {
            self.reveal_column(column, &layout);
        }
        self.filter_column(id, window, cx);
    }

    /// A summary closes with its last condition. Otherwise it keeps focus, which the control
    /// that made the edit may take with it.
    pub(super) fn summary_edited(
        &mut self,
        emptied: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if emptied {
            self.close_panel(window, cx);
        } else if let Some(panel) = self.controls.active_panel() {
            window.focus(&panel.focus, cx);
        }
    }
}

/// A failed operation, announced to assistive technology.
fn failure_notice(message: String, cx: &App) -> AnyElement {
    let colors = crate::theme::GewuPalette::get(cx);
    crate::ui::errors::inline_warning(message.clone())
        .id("operation-notice")
        .role(Role::Alert)
        .aria_label(message)
        .text_color(colors.danger_text)
        .min_w_0()
        .truncate()
        .test_support()
        .into_any_element()
}
