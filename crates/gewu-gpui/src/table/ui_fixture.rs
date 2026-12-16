use std::path::Path;

use gpui_kit::{
    Entity, Modifiers, OperatingSystem, Pixels, PlatformInfo, PlatformTarget, Point,
    TestAppContext, VisualTestContext, point, px, size, test::TestWindowExt,
};

use super::{HEADER_HEIGHT, ROW_HEIGHT, TableView};
use crate::table::{columns::fixture::col, selection::Selection};

/// A document window opened the way the app opens a file, driven through its table.
pub(super) struct TableWindow {
    pub app: TestAppContext,
    pub ui: VisualTestContext,
    pub table: Entity<TableView>,
}

impl TableWindow {
    pub fn open(path: &Path) -> Self {
        Self::open_in(path, TestAppContext::single())
    }

    /// Open `path` in an app that reports `os`, so its key bindings and modifiers apply.
    pub fn open_on(path: &Path, os: OperatingSystem) -> Self {
        let mut app = TestAppContext::single();
        app.set_platform_info(PlatformInfo {
            os,
            target: PlatformTarget::Native,
        });
        Self::open_in(path, app)
    }

    fn open_in(path: &Path, app: TestAppContext) -> Self {
        let (window, document) = app.update(|cx| {
            crate::shell::init_session(
                crate::preferences::Preferences {
                    row_height: ROW_HEIGHT,
                    show_inspector: false,
                    copy_includes_headers: false,
                    ..Default::default()
                },
                cx,
            );
            crate::shell::open_document_with_size(
                path.to_path_buf(),
                Some(size(px(680.), px(420.))),
                cx,
            )
            .unwrap()
        });
        app.run_until_parked();
        let table = app.read(|cx| document.read(cx).table().unwrap());
        let ui = VisualTestContext::from_window(window, &app);
        let mut window = Self { app, ui, table };
        window.settle();
        window
    }

    pub fn read<R>(&self, f: impl FnOnce(&TableView) -> R) -> R {
        self.app.read(|cx| f(self.table.read(cx)))
    }

    pub fn settle(&mut self) {
        // A newly installed query may request Find highlights for its visible rows.
        self.ui.run_until_parked();
        self.ui.update(|window, cx| window.render_frame(cx));
        self.ui.run_until_parked();
        self.ui.update(|window, cx| window.render_frame(cx));
        self.ui.run_until_parked();
    }

    pub fn type_in_find(&mut self, text: &str) {
        self.ui.update(|window, cx| window.input(text, cx));
        self.ui.run_until_parked();
        self.app
            .executor()
            .advance_clock(crate::table::find::TYPING_DELAY);
        self.settle();
    }

    pub fn keys(&mut self, keys: &str) {
        self.ui.simulate_keystrokes(keys);
        self.settle();
    }

    pub fn click(&mut self, point: Point<Pixels>, modifiers: Modifiers) {
        self.ui.simulate_click(point, modifiers);
        self.settle();
    }

    pub fn cell(&self, row: u64, column: usize) -> Point<Pixels> {
        self.read(|t| {
            t.layouts.drawn().bounds.origin
                + point(
                    px(t.layouts.drawn().column_left(col(column)).unwrap() + 10.),
                    px(HEADER_HEIGHT
                        + t.layouts.drawn().vertical.row_top(row) as f32
                        + ROW_HEIGHT / 2.),
                )
        })
    }

    pub fn header(&self, column: usize) -> Point<Pixels> {
        self.read(|t| {
            t.layouts.drawn().bounds.origin
                + point(
                    px(t.layouts.drawn().column_left(col(column)).unwrap() + 10.),
                    px(HEADER_HEIGHT / 2.),
                )
        })
    }

    pub fn selection(&self) -> Option<Selection> {
        self.read(|t| t.grid.selection().cloned())
    }

    /// The selected rows and visible column positions, as tests name them.
    pub fn ranges(&self) -> Option<(std::ops::Range<u64>, std::ops::Range<usize>)> {
        self.selection().map(|s| {
            let columns = s.columns();
            (
                s.rectangle_rows(),
                columns.start.index()..columns.end.index(),
            )
        })
    }

    pub fn source_rows(&self) -> Vec<u64> {
        self.read(|t| {
            t.data
                .view()
                .source_rows(gewu_core::ViewRow(0), u32::MAX)
                .map(|r| r.0)
                .collect::<Vec<_>>()
        })
    }

    pub fn clipboard(&self) -> Option<String> {
        self.app.read_from_clipboard()?.text()
    }
}

impl Drop for TableWindow {
    fn drop(&mut self) {
        self.app.quit();
    }
}
