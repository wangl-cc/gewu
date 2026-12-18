//! Document commands and their availability on the current table.
use gewu_core::ColumnId;
use gpui_kit::*;

use super::Document;
use crate::{
    actions,
    panels::{Inspector, InspectorPage},
    preferences::Preferences,
    shell::{GetInfo, ImportOptions, export::ExportController, info},
    table::TableView,
};

impl Document {
    /// Import options are available even if the first load failed. Other commands
    /// need a table and follow its current state in both menus and shortcuts.
    pub(super) fn bind_actions(&self, mut view: Div, cx: &mut Context<Self>) -> Div {
        // The dialog and its children own input, including Cancel. Unregistering
        // document commands also keeps menu availability in step with shortcuts.
        if self
            .table
            .as_ref()
            .is_some_and(|table| table.read(cx).has_modal_panel())
        {
            return view;
        }
        if self.header_available {
            view = view.on_action(
                cx.listener(|this, _: &ImportOptions, w, cx| this.import_options(w, cx)),
            );
        }
        let Some(table) = &self.table else {
            return view;
        };
        let state = table.read(cx);
        let clear_filters = state.has_requested_filters();
        let step_find = state.can_step_find(cx);
        let selected = state.selected_column();
        let analyzable = state.analyzable_column();
        let export = self.can_export(state, cx);
        let (info_table, escape_table) = (table.clone(), table.clone());
        let mut view = view
            .on_action(cx.listener(Self::reveal_scatter_point))
            .on_action(
                cx.listener(|doc, _: &actions::ShowInspector, _, cx| doc.toggle_inspector(cx)),
            )
            .on_action(cx.listener(|doc, a: &actions::AnalyzeColumn, _, cx| {
                doc.analyze_column(a.column, cx)
            }))
            .on_action(cx.listener(|doc, _: &actions::ShowChartInspector, _, cx| {
                doc.show_inspector_page(InspectorPage::Chart, cx)
            }))
            .on_action(|_: &actions::ToggleRowNumbers, _, cx| {
                let show = !Preferences::get(cx).show_row_numbers;
                Preferences::update(cx, |p| p.show_row_numbers = show);
            })
            .on_action(move |_: &GetInfo, _, cx| {
                let dataset = info_table.read(cx).snapshot().applied().dataset().clone();
                info::open(&dataset, cx);
            })
            .on_action(move |_: &base::actions::Cancel, window, cx| {
                if !escape_table.update(cx, |table, cx| table.dismiss(window, cx)) {
                    cx.propagate();
                }
            });
        view = forward::<actions::Find>(view, table, TableView::open_find);
        view = forward::<actions::ManageColumns>(view, table, TableView::open_columns);
        view = forward::<actions::EditSort>(view, table, TableView::open_sort);
        if clear_filters {
            view = forward::<actions::ClearFilters>(view, table, |table, _, cx| {
                table.clear_filters(cx)
            });
        }
        if step_find {
            view = forward::<actions::FindNext>(view, table, |table, _, cx| {
                table.step_find(false, cx)
            });
            view = forward::<actions::FindPrevious>(view, table, |table, _, cx| {
                table.step_find(true, cx)
            });
        }
        if let Some(column) = selected {
            view = forward::<actions::EditFilter>(view, table, move |table, window, cx| {
                table.filter_column(column, window, cx)
            });
        }
        if let Some(column) = analyzable {
            view = view.on_action(cx.listener(
                move |doc, _: &actions::AnalyzeSelectedColumn, _, cx| {
                    doc.analyze_column(column, cx)
                },
            ));
        }
        if export {
            view = view.on_action(
                cx.listener(|doc, _: &actions::ExportTable, window, cx| doc.export(window, cx)),
            );
        }
        view
    }

    /// Export the table's displayed rows and visible columns as they are now.
    fn export(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(source) = self.table.as_ref().and_then(|t| t.read(cx).export_source()) else {
            return;
        };
        let export = self
            .export
            .get_or_insert_with(|| cx.new(|_| ExportController::Idle))
            .clone();
        export.update(cx, |export, cx| export.choose(source, window, cx));
    }

    fn reveal_scatter_point(
        &mut self,
        hit: &actions::RevealScatterPoint,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(table), Some(panel)) = (self.table.clone(), self.inspector.clone()) else {
            return;
        };
        let Some(column) = panel.read(cx).plotted_column(hit.chart) else {
            return;
        };
        if !table.update(cx, |table, cx| {
            table.reveal_source_cell(hit.source_row, column, window, cx)
        }) {
            return;
        }
        panel.update(cx, |panel, cx| {
            panel.mark_scatter(Some((column, hit.source_row)), cx)
        });
    }

    fn can_export(&self, table: &TableView, cx: &App) -> bool {
        table.can_export()
            && self
                .export
                .as_ref()
                .is_none_or(|export| !export.read(cx).is_busy())
    }

    pub(super) fn inspector_visible(&self, cx: &App) -> bool {
        self.inspector
            .as_ref()
            .is_some_and(|panel| panel.read(cx).is_visible())
    }

    pub(super) fn toggle_inspector(&mut self, cx: &mut Context<Self>) {
        self.set_inspector_visible(!self.inspector_visible(cx), cx);
    }

    fn set_inspector_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        let Some(table) = self.table.clone() else {
            return;
        };
        table.update(cx, |table, cx| table.dismiss_panels(cx));
        if visible && self.inspector.is_none() {
            let snapshot = table.read(cx).snapshot().clone();
            self.inspector = Some(cx.new(|cx| {
                Inspector::new(snapshot.applied().clone(), snapshot.columns().clone(), cx)
            }));
        }
        if let Some(panel) = &self.inspector {
            panel.update(cx, |panel, cx| panel.set_visible(visible, cx));
        }
        Preferences::update(cx, |p| p.show_inspector = visible);
        cx.notify();
    }

    fn show_inspector_page(&mut self, page: InspectorPage, cx: &mut Context<Self>) {
        self.set_inspector_visible(true, cx);
        if let Some(panel) = &self.inspector {
            panel.update(cx, |panel, cx| panel.set_page(page, cx));
        }
    }

    fn analyze_column(&mut self, column: ColumnId, cx: &mut Context<Self>) {
        self.set_inspector_visible(true, cx);
        if let Some(panel) = &self.inspector {
            panel.update(cx, |panel, cx| panel.inspect(column, cx));
        }
    }

    fn import_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.import_dialog.is_some() {
            return;
        }
        let has_conditions = self
            .table
            .as_ref()
            .is_some_and(|table| table.read(cx).has_conditions());
        let row = if self.sheets.is_empty() {
            "first row"
        } else {
            "first occupied row"
        };
        let current = if self.import.selection().has_header {
            "column names"
        } else {
            "data"
        };
        let mut detail = format!("The {row} is currently read as {current}.");
        if has_conditions {
            detail.push_str(" Changing this option will clear Find, filters and sorting.");
        }
        let answer = window.prompt(
            PromptLevel::Info,
            "Import Options",
            Some(&detail),
            &["Use as Column Names", "Read as Data", "Cancel"],
            cx,
        );
        self.import_dialog = Some(cx.spawn_in(window, async move |this, cx| {
            let selected = answer.await;
            let _ = cx.update(|window, cx| {
                this.update(cx, |this, cx| {
                    this.import_dialog = None;
                    if let Ok(answer @ (0 | 1)) = selected {
                        this.edit_import(|import| import.has_header = answer == 0, window, cx);
                    }
                })
            });
        }));
    }
}

/// Run a document command on the table.
fn forward<A: Action>(
    view: Div,
    table: &Entity<TableView>,
    run: impl Fn(&mut TableView, &mut Window, &mut Context<TableView>) + 'static,
) -> Div {
    let table = table.clone();
    view.on_action(move |_: &A, window, cx| table.update(cx, |table, cx| run(table, window, cx)))
}
