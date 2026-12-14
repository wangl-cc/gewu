//! Shared controls fixtures and workflows spanning the table and its document.
use std::path::Path;

use gpui_kit::{Action, ElementId, Modifiers, test::TestWindowExt};

use crate::{
    actions::{ExportTable, ManageColumns},
    table::{columns::fixture::col, ui_fixture::TableWindow},
};

#[path = "columns_tests.rs"]
mod columns;
#[path = "filter_tests.rs"]
mod filter;
#[path = "menus_tests.rs"]
mod menus;
#[path = "sorting_tests.rs"]
mod sorting;

fn window() -> TableWindow {
    TableWindow::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/workflow.csv"))
}

fn action(w: &mut TableWindow, action: impl Action) {
    w.ui.update(|window, cx| window.dispatch_action(Box::new(action), cx));
    w.settle();
}

/// The commands of a column's context menu in the Columns dialog, in menu order.
#[derive(Clone, Copy)]
enum ColumnMove {
    Up,
    Down,
    ToTop,
    ToBottom,
}

/// Choose `command` from the context menu of `column`'s row in the Columns dialog.
fn move_column(w: &mut TableWindow, column: gewu_core::ColumnId, command: ColumnMove) {
    let raw = column.into_raw() as usize;
    w.ui.update(|window, cx| window.right_click(("column-rule", raw), cx));
    w.settle();
    w.ui.update(|window, cx| {
        window
            .within("popup-menu")
            .within(command as usize)
            .click("menu-content", cx)
    });
    w.settle();
}

fn click(w: &mut TableWindow, id: impl Into<ElementId>) {
    let id = id.into();
    w.ui.update(|window, cx| {
        let target = window.find(id.clone());
        assert!(
            target.visible(),
            "{id:?} bounds {:?} in {:?} window",
            target.bounds(),
            window.viewport_size()
        );
        window.click(id, cx)
    });
    w.settle();
}

/// Tab from the current focus until `id` has it.
fn tab_to(w: &mut TableWindow, id: impl Into<ElementId>) {
    let id = id.into();
    for _ in 0..40 {
        if w.ui.update(|window, _| window.find(id.clone()).focused()) == Some(true) {
            return;
        }
        w.keys("tab");
    }
    panic!("Tab never reached {id:?}");
}

#[test]
fn clicking_a_scatter_point_reveals_its_source_row_in_the_filtered_sort_order() {
    use std::fmt::Write as _;

    use gpui_kit::{point, px, size};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("measurements.csv");
    let mut csv = String::from("group,score\n");
    for row in 0..120 {
        let group = if row % 2 == 0 { "even" } else { "odd" };
        let score = if row == 24 { 10_000 } else { row };
        writeln!(csv, "{group},{score}").unwrap();
    }
    std::fs::write(&path, csv).unwrap();
    let mut w = TableWindow::open(&path);
    w.ui.simulate_resize(size(px(800.), px(720.)));
    w.settle();
    w.click(w.cell(0, 0), Modifiers::default());
    w.keys("secondary-alt-shift-l");
    w.click(w.header(1), Modifiers::default());
    assert_eq!(w.source_rows().len(), 60);
    assert_eq!(w.source_rows()[59], 24);
    action(&mut w, crate::actions::ShowChartInspector);
    let plot = w.ui.update(|win, _| win.find("scatter-plot").bounds());
    let data = crate::panels::scatter_data_bounds(plot);
    let x = data.left() + data.size.width * (24. / 118.);
    let hit = point(x, data.top());
    let miss = plot.center();
    let before = w.selection();
    w.click(miss, Modifiers::default());
    assert_eq!(w.selection(), before);
    w.ui.update(|win, cx| win.drag(miss, hit, cx));
    w.settle();
    assert_eq!(w.selection(), before);
    w.ui.update(|win, cx| win.drag(hit, miss, cx));
    w.settle();
    assert_eq!(w.selection(), before);
    w.click(hit, Modifiers::default());
    let head = w.selection().unwrap().head;
    assert_eq!((head.row.0, head.column.index()), (59, 1));
    assert!(w.read(|table| table.layout.vertical.visible_rows().contains(&59)));
    w.ui.update(|window, _| {
        assert_eq!(
            window.find("scatter-plot").label(),
            Some("Scatter plot, 60 points, row 25 selected")
        );
    });
    action(&mut w, ManageColumns);
    let score = w.read(|t| t.data.columns.ids()[1]);
    move_column(&mut w, score, ColumnMove::Up);
    click(&mut w, "close-dialog");
    assert_eq!(w.selection().unwrap().head.column, col(0));
    w.ui.update(|window, _| {
        assert_eq!(
            window.find("scatter-plot").label(),
            Some("Scatter plot, 60 points, row 25 selected")
        );
    });
    click(&mut w, "Column");
    click(&mut w, "Chart");
    assert_eq!(w.selection().unwrap().head.row.0, 59);
    w.ui.update(|window, cx| {
        assert_eq!(
            window.find("scatter-plot").label(),
            Some("Scatter plot, 60 points, row 25 selected")
        );
        window.focus(&w.table.read(cx).focus.clone(), cx);
    });
    w.keys("up");
    assert_eq!(w.selection().unwrap().head.row.0, 58);
    w.ui.update(|window, _| {
        assert_eq!(
            window.find("scatter-plot").label(),
            Some("Scatter plot, 60 points")
        );
    });
}

#[test]
fn inspector_drag_clamps_width_and_keeps_the_table_usable_in_a_narrow_window() {
    use gpui_kit::{point, px, size};

    let mut w = window();
    w.ui.simulate_resize(size(px(900.), px(600.)));
    action(&mut w, crate::actions::ShowChartInspector);
    let width = |w: &mut TableWindow| {
        w.ui.update(|win, _| win.find("inspector").bounds().size.width)
    };
    assert_eq!(width(&mut w), px(300.));
    for (target, expected) in [(100., 420.), (850., 240.)] {
        w.ui.update(|win, cx| {
            let handle = win.find("inspector-resize").bounds().center();
            win.drag(handle, point(px(target), handle.y), cx);
        });
        w.settle();
        assert_eq!(width(&mut w), px(expected));
    }
    w.ui.simulate_resize(size(px(300.), px(600.)));
    w.settle();
    assert!(width(&mut w) <= px(180.));
    assert!(w.read(|table| table.layout.bounds.size.width >= px(120.)));
}

#[test]
fn export_uses_the_displayed_snapshot_from_before_the_save_panel() {
    let mut w = window();
    w.click(w.cell(0, 0), Modifiers::default());
    w.keys("secondary-alt-shift-l");
    action(&mut w, ExportTable);
    assert!(w.app.did_prompt_for_new_path());
    w.ui.update(|window, cx| assert!(!window.is_action_available(&ExportTable, cx)));
    w.keys("secondary-shift-l");
    assert_eq!(w.source_rows(), [0, 1, 2, 3, 4]);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("filtered.csv");
    w.app.simulate_new_path_selection(|_| Some(dest.clone()));
    w.settle();
    w.ui.update(|window, cx| assert!(window.is_action_available(&ExportTable, cx)));
    assert_eq!(
        std::fs::read_to_string(dest)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "group,score,note",
            "keep,2,plain",
            "keep,5,marker-low",
            "keep,9,marker-high"
        ]
    );
}
