//! A document window: one file's import requests and its replaceable table, framed by the
//! state that outlives a replacement — the title bar, Inspector, export job, worksheet tabs
//! and status bar. Document-wide commands are handled here and forwarded to the table.
use std::{path::PathBuf, sync::Arc};

use gewu_core::{Dataset, FileMetadata, FileType, OpenOptions};
use gpui_kit::*;

use self::worksheets::WorksheetTabs;
use super::{
    export::ExportController,
    import::{Import, ImportSession, ReadOutcome},
    record_recent,
};
use crate::{
    panels::Inspector,
    platform,
    preferences::Preferences,
    table::{TableEvent, TableView, data::TableData},
};

mod actions;
mod error;
mod render;
mod worksheets;

pub(crate) struct Document {
    path: PathBuf,
    focus: FocusHandle,
    _restore_focus: Subscription,
    title: SharedString,
    table: Option<Entity<TableView>>,
    _table_events: Option<Subscription>,
    inspector: Option<Entity<Inspector>>,
    export: Option<Entity<ExportController>>,
    sheets: Vec<String>,
    worksheet_tabs: Option<Entity<WorksheetTabs>>,
    header_available: bool,
    import: ImportSession,
    reader: Option<Task<()>>,
    import_dialog: Option<Task<()>>,
    show_error_details: bool,
}

impl Document {
    pub(super) fn new(
        path: PathBuf,
        has_header: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title: SharedString = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned()
            .into();
        window.set_window_title(&title);
        window.set_document_path(Some(&path));
        platform::follow_appearance(window, cx);
        let header_available = super::supports_header(&path);
        let initial = Import {
            sheet: None,
            has_header,
        };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut document = Self {
            path,
            focus,
            _restore_focus: platform::restore_focus(window, cx, Self::focus_target),
            title,
            table: None,
            _table_events: None,
            inspector: None,
            export: None,
            sheets: Vec::new(),
            worksheet_tabs: None,
            header_available,
            import: ImportSession::new(initial),
            reader: None,
            import_dialog: None,
            show_error_details: false,
        };
        document.start_reader(window, cx);
        document
    }

    pub(crate) fn table(&self) -> Option<Entity<TableView>> {
        self.table.clone()
    }

    /// Where focus returns when the focused element goes away: the table, or the window itself
    /// before a table opens. Panels return focus to themselves when they change.
    fn focus_target(&self, cx: &App) -> FocusHandle {
        self.table
            .as_ref()
            .map_or_else(|| self.focus.clone(), |table| table.read(cx).focus.clone())
    }

    fn edit_import(
        &mut self,
        edit: impl FnOnce(&mut Import),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut import = self.import.selection().clone();
        edit(&mut import);
        self.request(import, window, cx);
    }

    /// The load state changed: technical details of an earlier failure collapse.
    fn load_changed(&mut self, cx: &mut Context<Self>) {
        self.show_error_details = false;
        cx.notify();
    }

    fn request(&mut self, import: Import, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.import.request(import);
        self.load_changed(cx);
        if start {
            self.start_reader(window, cx);
        }
    }

    /// Read the latest requested import in the background. See [`ImportSession`].
    fn start_reader(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let list_sheets = self.sheets.is_empty()
            && FileType::from_path(&path).is_some_and(FileType::has_worksheets);
        self.reader = Some(cx.spawn_in(window, async move |this, cx| {
            // Several clicks may arrive before GPUI schedules the reader.
            let Ok(Some(import)) = this.update(cx, |this, _| this.import.begin_read()) else {
                return;
            };
            let options = import.clone();
            let (sheets, dataset) = cx
                .background_spawn(async move {
                    let sheets = if list_sheets {
                        match gewu_core::xlsx_sheet_names(&path) {
                            Ok(names) => Some(names),
                            Err(error) => return (None, Err(error)),
                        }
                    } else {
                        None
                    };
                    let sheet = options.sheet.or_else(|| sheets.as_ref()?.first().cloned());
                    let options = OpenOptions {
                        sheet,
                        has_header: options.has_header,
                        ..Default::default()
                    };
                    (sheets, Dataset::open_with_options(&path, &options))
                })
                .await;
            let _ = cx.update(|window, cx| {
                this.update(cx, |this, cx| {
                    this.reader = None;
                    if let Some(sheets) = sheets {
                        this.set_sheets(sheets, cx);
                    }
                    match this.import.read_finished(import.clone(), dataset) {
                        ReadOutcome::Install(dataset) => this.install(dataset, import, window, cx),
                        ReadOutcome::Failed => this.load_changed(cx),
                        ReadOutcome::Next => this.start_reader(window, cx),
                        ReadOutcome::Withdrawn => {}
                    }
                    cx.notify();
                })
            });
        }));
    }

    fn install(
        &mut self,
        dataset: Dataset,
        mut import: Import,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.header_available = dataset.format().has_header_choice();
        if let FileMetadata::Xlsx { sheet, sheets } = dataset.metadata() {
            self.set_sheets(sheets.clone(), cx);
            import.sheet = Some(sheet.clone());
        }
        self.import.installed(import);
        let table =
            cx.new(|cx| TableView::new(TableData::from_dataset(Arc::new(dataset)), window, cx));
        self._table_events = Some(cx.subscribe(&table, Self::on_table_event));
        let (snapshot, columns) = {
            let table = table.read(cx);
            (table.snapshot(), table.visible_columns())
        };
        if let Some(panel) = &self.inspector {
            panel.update(cx, |panel, cx| panel.set_dataset(snapshot, columns, cx));
        } else if self.table.is_none() && Preferences::get(cx).show_inspector {
            self.inspector = Some(cx.new(|cx| Inspector::new(snapshot, columns, cx)));
        }
        window.focus(&table.read(cx).focus.clone(), cx);
        if self.table.is_none() {
            record_recent(&self.path, cx);
        }
        self.table = Some(table);
        self.load_changed(cx);
    }

    fn on_table_event(
        &mut self,
        table: Entity<TableView>,
        event: &TableEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            TableEvent::ContextChanged => {
                if let Some(panel) = &self.inspector {
                    let (snapshot, columns) = {
                        let table = table.read(cx);
                        (table.snapshot(), table.visible_columns())
                    };
                    panel.update(cx, |panel, cx| panel.set_context(snapshot, columns, cx));
                }
            }
            TableEvent::SelectionChanged => {
                // Reordering visible columns moves the cell's coordinates but keeps its identity.
                if let Some(panel) = &self.inspector
                    && let Some(mark) = panel.read(cx).marked_point()
                    && table.read(cx).selected_source_cell() != Some(mark)
                {
                    panel.update(cx, |panel, cx| panel.mark_scatter(None, cx));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
