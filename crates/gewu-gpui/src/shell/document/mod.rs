//! A document window: one file's import requests and its replaceable table, framed by the
//! state that outlives a replacement — the title bar, Inspector, export job, worksheet tabs
//! and status bar. Document-wide commands are handled here and forwarded to the table.
use std::path::PathBuf;

use gewu_app::import::{Import, ImportSession};
use gewu_core::Dataset;
use gpui_kit::*;

use self::worksheets::WorksheetTabs;
use super::{export::ExportController, record_recent};
use crate::{
    panels::Inspector,
    platform::window::WindowFrame,
    preferences::Preferences,
    table::{TableEvent, TableView},
};

mod actions;
mod error;
mod render;
mod worksheets;

pub(crate) struct Document {
    path: PathBuf,
    frame: WindowFrame,
    table: Option<Entity<TableView>>,
    _table_events: Option<Subscription>,
    inspector: Option<Entity<Inspector>>,
    export: Entity<ExportController>,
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
        let frame = WindowFrame::new(title, window, cx, Self::focus_target);
        window.set_document_path(Some(&path));
        let header_available = super::supports_header(&path);
        let initial = Import {
            sheet: None,
            has_header,
        };
        let mut document = Self {
            path,
            frame,
            table: None,
            _table_events: None,
            inspector: None,
            export: cx.new(|_| ExportController::default()),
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

    #[cfg(any(test, feature = "dev-tools"))]
    pub(crate) fn table(&self) -> Option<Entity<TableView>> {
        self.table.clone()
    }

    /// Where focus returns when the focused element goes away: the table, or the window itself
    /// before a table opens. Panels return focus to themselves when they change.
    fn focus_target(&self, cx: &App) -> FocusHandle {
        self.table.as_ref().map_or_else(
            || self.frame.focus.clone(),
            |table| table.read(cx).focus.clone(),
        )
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
        self.import.request(import);
        self.read_requested(window, cx);
    }

    pub(super) fn source_changed(&mut self, cx: &mut Context<Self>) {
        self.import.source_changed();
        self.load_changed(cx);
    }

    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.import.reload();
        self.read_requested(window, cx);
    }

    fn read_requested(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load_changed(cx);
        if self.reader.is_none() {
            self.start_reader(window, cx);
        }
    }

    fn start_reader(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        self.reader = Some(cx.spawn_in(window, async move |this, cx| {
            while let Ok(Some(job)) = this.read_with(cx, |doc, _| doc.import.pending()) {
                let path = path.clone();
                let result = cx.background_spawn(async move { job.run(&path) }).await;
                if this
                    .update_in(cx, |doc, window, cx| {
                        if let Some(dataset) = doc.import.finish(result) {
                            doc.install(dataset, window, cx);
                        }
                        doc.ensure_worksheet_tabs(cx);
                        doc.load_changed(cx);
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = this.update(cx, |doc, _| doc.reader = None);
        }));
    }

    fn install(&mut self, dataset: Dataset, window: &mut Window, cx: &mut Context<Self>) {
        self.header_available = dataset.format().has_header_choice();
        let table = cx.new(|cx| TableView::new(dataset, window, cx));
        self._table_events = Some(cx.subscribe(&table, Self::on_table_event));
        let snapshot = table.read(cx).snapshot().clone();
        if let Some(panel) = &self.inspector {
            panel.update(cx, |panel, cx| panel.set_dataset(&snapshot, cx));
        } else if self.table.is_none() && Preferences::get(cx).show_inspector {
            self.inspector = Some(cx.new(|cx| Inspector::new(&snapshot, cx)));
        }
        window.focus(&table.read(cx).focus.clone(), cx);
        if self.table.is_none() {
            record_recent(&self.path, cx);
        }
        self.table = Some(table);
    }

    fn on_table_event(
        &mut self,
        table: Entity<TableView>,
        event: &TableEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = &self.inspector else {
            return;
        };
        // A column can move with its selection or be replaced at the same position.
        if let Some(mark) = panel.read(cx).marked_point()
            && table.read(cx).selected_source_cell() != Some(mark)
        {
            panel.update(cx, |panel, cx| panel.mark_scatter(None, cx));
        }
        if matches!(event, TableEvent::ContextChanged) {
            let table = table.read(cx);
            let snapshot = table.snapshot().clone();
            panel.update(cx, |panel, cx| panel.set_context(&snapshot, cx));
        }
    }
}

#[cfg(test)]
mod tests;
