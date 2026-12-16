use gpui_kit::{Modifiers, test::TestWindowExt};

use super::{TableWindow, action, click, window};
use crate::{actions::EditFilter, table::columns::fixture::col, ui_fixture::tab_to};

#[test]
fn filter_popover_centers_on_its_column_and_stays_inside_the_window() {
    use gpui_kit::{ScrollDelta, ScrollEvent, TouchPhase, point, px, size};

    use crate::table::HEADER_HEIGHT;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("columns.csv");
    std::fs::write(&path, "a,b,c,d,e,f,g,h,i,j\n1,2,3,4,5,6,7,8,9,10\n").unwrap();
    let mut w = TableWindow::open(&path);
    w.ui.simulate_resize(size(px(640.), px(720.)));
    w.settle();

    for index in [3, 0, 6] {
        let column = col(index);
        let (center, right, bottom) = w.read(|t| {
            let left = t.layouts.drawn().bounds.left()
                + px(t.layouts.drawn().column_left(column).unwrap());
            let width = px(t.column_width(column));
            (
                left + width / 2.,
                left + width,
                t.layouts.drawn().bounds.top() + px(HEADER_HEIGHT),
            )
        });
        w.click(
            point(right - px(11.), bottom - px(16.)),
            Modifiers::default(),
        );
        w.ui.update(|window, _| {
            let panel = window.find("filter-editor").bounds();
            let width = window.viewport_size().width;
            let expected = (center - panel.size.width / 2.).clamp(px(0.), width - panel.size.width);
            assert!(
                (panel.left() - expected).abs() <= px(1.),
                "column {index}: panel left {}, expected {expected}",
                panel.left()
            );
            assert!((panel.top() - bottom).abs() <= px(1.));
        });
        click(&mut w, "cancel-filter");
    }

    // Keep an open editor attached when the grid scrolls under it.
    w.click(w.cell(0, 3), Modifiers::default());
    action(&mut w, EditFilter);
    let before =
        w.ui.update(|window, _| window.find("filter-editor").bounds());
    w.ui.simulate_event(ScrollEvent {
        position: point(px(90.), px(380.)),
        delta: ScrollDelta::Pixels(point(px(-80.), px(0.))),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    w.settle();
    let header = w.read(|t| {
        t.layouts.drawn().bounds.left()
            + px(t.layouts.drawn().column_left(col(3)).unwrap() + t.column_width(col(3)) / 2.)
    });
    let after =
        w.ui.update(|window, _| window.find("filter-editor").bounds());
    assert!(after.left() < before.left());
    assert!((after.center().x - header).abs() <= px(1.));

    w.ui.simulate_resize(size(px(300.), px(720.)));
    w.settle();
    w.ui.update(|window, _| {
        let panel = window.find("filter-editor").bounds();
        assert!(panel.left() >= px(0.) && panel.right() <= window.viewport_size().width);
    });
}

#[test]
fn filter_summary_edits_and_clears_applied_conditions() {
    let mut w = window();
    let ids = w.read(|t| t.data.columns.ids()[..3].to_vec());
    action(&mut w, EditFilter);
    click(&mut w, "all-values");
    click(&mut w, ("facet", 0usize));
    click(&mut w, "apply-filter");
    assert!(w.read(|t| t.data.row_count() < 5));
    click(&mut w, "filter-count");
    w.ui.update(|window, _| {
        assert!(
            window.find("filter-summary").bounds().bottom()
                <= window.find("filter-count").bounds().top()
        );
        assert!(window.try_find("clear-all-filters").is_none());
    });
    click(&mut w, ("edit-filter", ids[0].into_raw() as usize));
    w.ui.update(|window, _| assert!(window.try_find("filter-summary").is_none()));
    assert_eq!(w.read(|t| t.filter_panel_column()), Some(ids[0]));
    w.keys("escape");
    assert_eq!(w.read(|t| t.filter_panel_column()), None);
    w.click(w.cell(0, 1), Modifiers::default());
    w.keys("secondary-alt-shift-l");
    click(&mut w, "filter-count");
    let grid = w.read(|t| t.focus.clone());
    click(&mut w, ("clear-filter", ids[0].into_raw() as usize));
    w.ui.update(|window, _| {
        assert!(window.find("filter-summary").visible());
        assert!(window.try_find("clear-all-filters").is_none());
    });
    w.keys("escape");
    w.ui.update(|window, _| {
        assert!(window.try_find("filter-summary").is_none());
        assert!(grid.is_focused(window));
    });
    w.click(w.cell(0, 0), Modifiers::default());
    w.keys("secondary-alt-shift-l");
    click(&mut w, "filter-count");
    click(&mut w, "clear-all-filters");
    w.ui.update(|window, _| assert!(grid.is_focused(window)));
    assert_eq!(w.source_rows(), [0, 1, 2, 3, 4]);
}

/// Press and release `key`, as a button needs to activate.
fn press(w: &mut TableWindow, key: &str) {
    w.ui.update(|window, cx| window.press(key, cx));
    w.settle();
}

#[test]
fn tab_still_moves_after_the_focused_button_removes_itself() {
    let mut w = window();
    let grid = w.read(|t| t.focus.clone());
    action(&mut w, EditFilter);
    click(&mut w, "all-values");
    click(&mut w, "apply-filter");
    tab_to(&mut w.ui, "empty-clear-filters");
    press(&mut w, "space");
    w.ui.update(|window, _| {
        assert!(window.try_find("empty-clear-filters").is_none());
        assert!(grid.is_focused(window));
    });
    w.keys("tab");
    w.ui.update(|window, cx| {
        assert!(!grid.is_focused(window) && window.focused(cx).is_some());
    });
}
