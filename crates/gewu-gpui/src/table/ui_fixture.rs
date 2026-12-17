use std::path::Path;

use gpui_kit::{
    Bounds, Entity, Modifiers, MouseButton, OperatingSystem, Pixels, PlatformInfo, PlatformTarget,
    Point, TestAppContext, VisualTestContext, point, px, size,
    test::{TestEventExt, TestWindowExt},
};

use super::{Frame, HEADER_HEIGHT, Layout, PaintCell, TableData, TableView};
use crate::table::{columns::fixture::col, selection::Selection};

pub(super) const ROW_HEIGHT: f32 = 32.;
const WORKFLOW: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/workflow.csv");

pub(super) fn workflow_dataset() -> gewu_core::Dataset {
    gewu_core::Dataset::open(WORKFLOW).unwrap()
}

pub(super) fn workflow_data() -> TableData {
    TableData::from_dataset(std::sync::Arc::new(workflow_dataset()))
}

pub(super) fn workflow() -> TableWindow {
    TableWindow::open(Path::new(WORKFLOW))
}

/// The text that will receive Find highlighting in this cell.
pub(super) fn highlights<'a>(frame: &Frame, cell: &'a PaintCell) -> Vec<&'a str> {
    frame.text_matches[cell.spans.clone()]
        .iter()
        .map(|span| &cell.text[span.clone()])
        .collect()
}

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
        let (window, document) = crate::ui_fixture::open_window(&app, |cx| {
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

    pub fn filter_by_cell(&mut self, row: u64, column: usize) {
        self.click(self.cell(row, column), Modifiers::default());
        self.keys("secondary-alt-shift-l");
    }

    /// Send the entire burst before GPUI can finish the first background sort.
    pub fn click_header_before_settling(&mut self, column: usize, count: usize) {
        let position = self.header(column);
        self.ui.update(|window, cx| {
            for _ in 0..count {
                window.pointer_down(position, MouseButton::Left, cx);
                window.pointer_up(position, MouseButton::Left, cx);
            }
        });
    }

    /// The paint data for the last settled layout, without measuring a new frame.
    pub fn frame(&mut self) -> Frame {
        self.app.update(|cx| {
            self.table.update(cx, |table, cx| {
                table.build_frame(table.layouts.drawn().clone(), cx)
            })
        })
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

    pub fn header_bounds(&self, column: usize) -> Bounds<Pixels> {
        self.read(|t| {
            let layout = t.layouts.drawn();
            let laid = layout.laid(col(column)).unwrap();
            Bounds::new(
                layout.bounds.origin + point(px(laid.x), px(0.)),
                size(px(laid.width), px(HEADER_HEIGHT)),
            )
        })
    }

    pub fn header(&self, column: usize) -> Point<Pixels> {
        self.header_bounds(column).center()
    }

    pub fn divider(&self, column: usize) -> Point<Pixels> {
        let bounds = self.header_bounds(column);
        point(bounds.right(), bounds.center().y)
    }

    pub fn funnel(&self, column: usize) -> Point<Pixels> {
        let bounds = self.header_bounds(column);
        let left = Layout::funnel_left(bounds.right().as_f32());
        point(
            px(left + crate::ui::marks::MARK_SIZE / 2.),
            bounds.center().y,
        )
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
