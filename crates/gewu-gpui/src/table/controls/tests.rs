//! Shared controls fixtures and workflows spanning the table and its document.

use gpui_kit::{Action, ElementId, Modifiers, test::TestWindowExt};

use crate::{
    actions::ManageColumns,
    table::{
        columns::fixture::col,
        ui_fixture::{TableWindow, workflow as window},
    },
};

#[path = "columns_tests.rs"]
mod columns;
#[path = "export_tests.rs"]
mod export;
#[path = "filter_tests.rs"]
mod filter;
#[path = "menus_tests.rs"]
mod menus;
#[path = "overlays_tests.rs"]
mod overlays;
#[path = "sorting_tests.rs"]
mod sorting;

fn action(w: &mut TableWindow, action: impl Action) {
    w.ui.update(|window, cx| window.dispatch_action(Box::new(action), cx));
    w.settle();
}

/// Choose `command` from the context menu of `column`'s row in the Columns dialog.
fn move_column(w: &mut TableWindow, column: gewu_core::ColumnId, command: &str) {
    let raw = column.into_raw() as usize;
    w.ui.update(|window, cx| window.right_click(("column-rule", raw), cx));
    w.settle();
    crate::ui_fixture::click_open_item(&mut w.ui, command);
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
    w.filter_by_cell(0, 0);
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
    assert!(w.read(|table| table.layouts.drawn().vertical.visible_rows().contains(&59)));
    w.ui.update(|window, _| {
        assert_eq!(
            window.find("scatter-plot").label(),
            Some("Scatter plot, 60 points, row 25 selected")
        );
    });
    action(&mut w, ManageColumns);
    let score = w.read(|t| t.snapshot().columns().ids()[1]);
    move_column(&mut w, score, "Move Up");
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
fn replacing_the_selected_column_at_the_same_position_clears_the_scatter_mark() {
    use gpui_kit::{point, px, size};

    let mut w = window();
    w.ui.simulate_resize(size(px(800.), px(720.)));
    let columns = w.read(|t| t.snapshot().columns().ids());
    let (group, score) = (columns[0], columns[1]);
    action(&mut w, ManageColumns);
    move_column(&mut w, score, "Move Up");
    click(&mut w, "close-dialog");
    action(&mut w, crate::actions::ShowChartInspector);
    let plot = w.ui.update(|win, _| win.find("scatter-plot").bounds());
    let data = crate::panels::scatter_data_bounds(plot);
    w.click(point(data.left(), data.bottom()), Modifiers::default());
    let selection = w.selection().unwrap();
    assert_eq!(w.read(|t| t.selected_column()), Some(score));
    w.ui.update(|win, _| {
        assert_eq!(
            win.find("scatter-plot").label(),
            Some("Scatter plot, 5 points, row 1 selected")
        );
    });
    action(&mut w, ManageColumns);
    let toggle = ("toggle-column", score.into_raw() as usize);
    click(&mut w, toggle);
    click(&mut w, toggle);
    click(&mut w, "close-dialog");
    assert_eq!(w.selection(), Some(selection));
    assert_eq!(w.read(|t| t.selected_column()), Some(group));
    w.ui.update(|win, _| {
        assert_eq!(
            win.find("scatter-plot").label(),
            Some("Scatter plot, 5 points")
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
    assert!(w.read(|table| table.layouts.drawn().bounds.size.width >= px(120.)));
}
