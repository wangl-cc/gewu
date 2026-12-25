use gpui_kit::{Modifiers, px, size, test::TestWindowExt};

use super::{TableWindow, action, click, window};
use crate::{actions::EditFilter, table::columns::fixture::col, ui_fixture::tab_to};

#[test]
fn filter_popover_centers_on_its_column_and_stays_inside_the_window() {
    use gpui_kit::{ScrollDelta, ScrollEvent, TouchPhase, point};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("columns.csv");
    std::fs::write(&path, "a,b,c,d,e,f,g,h,i,j\n1,2,3,4,5,6,7,8,9,10\n").unwrap();
    let mut w = TableWindow::open(&path);
    w.ui.simulate_resize(size(px(640.), px(720.)));
    w.settle();

    for index in [3, 0, 6] {
        let header = w.header_bounds(index);
        let center = header.center().x;
        let bottom = header.bottom();
        w.click(w.funnel(index), Modifiers::default());
        w.ui.update(|window, _| {
            let panel = window.find("filter-editor").bounds();
            let width = window.viewport_size().width;
            let expected =
                (center - panel.size.width / 2.).clamp(px(6.), width - panel.size.width - px(6.));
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
    let header = w.header_bounds(3).center().x;
    let after =
        w.ui.update(|window, _| window.find("filter-editor").bounds());
    assert!(after.left() < before.left());
    assert!((after.center().x - header).abs() <= px(1.));

    // It narrows and scrolls rather than touch the edges of a small window.
    for window_size in [size(px(300.), px(720.)), size(px(640.), px(160.))] {
        w.ui.simulate_resize(window_size);
        w.settle();
        w.ui.update(|window, _| {
            let panel = window.find("filter-editor").bounds();
            let inside = gpui_kit::Bounds::new(Default::default(), window_size).inset(px(6.));
            assert_eq!(panel.union(&inside), inside, "{panel:?} in {window_size:?}");
        });
    }
}

#[test]
fn duplicate_headers_identify_distinct_filters_but_export_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("duplicate.csv");
    std::fs::write(&path, "v,v\n1,1\n1,2\n2,1\n").unwrap();
    let mut w = TableWindow::open(&path);
    w.filter_by_cell(0, 0);
    w.filter_by_cell(0, 1);
    click(&mut w, "filter-count");
    w.ui.update(|window, _| {
        for index in 0..2usize {
            let label = format!("Clear filter on Column {} · v", index + 1);
            assert_eq!(
                window.find(("clear-filter", index)).label(),
                Some(label.as_str())
            );
        }
    });
    w.keys("escape");
    action(&mut w, crate::actions::ExportTable);
    let out = dir.path().join("filtered.csv");
    w.app.simulate_new_path_selection(|_| Some(out.clone()));
    w.settle();
    assert_eq!(
        std::fs::read_to_string(out).unwrap().lines().next(),
        Some("v,v")
    );
}

#[test]
fn filter_summary_edits_and_clears_applied_conditions() {
    let mut w = window();
    let ids = w.read(|t| t.snapshot().columns().ids()[..3].to_vec());
    action(&mut w, EditFilter);
    click(&mut w, "all-values");
    click(&mut w, ("facet", 0usize));
    click(&mut w, "apply-filter");
    assert!(w.read(|t| t.row_count() < 5));
    click(&mut w, "filter-count");
    w.ui.update(|window, _| {
        assert!(
            window.find("filter-summary").bounds().bottom()
                <= window.find("filter-count").bounds().top()
        );
        assert!(window.try_find("clear-all-filters").is_none());
    });
    click(&mut w, ("edit-filter", ids[0].index()));
    w.ui.update(|window, _| assert!(window.try_find("filter-summary").is_none()));
    assert_eq!(w.read(|t| t.filter_panel_column()), Some(ids[0]));
    w.keys("escape");
    assert_eq!(w.read(|t| t.filter_panel_column()), None);
    w.filter_by_cell(0, 1);
    click(&mut w, "filter-count");
    let grid = w.read(|t| t.focus.clone());
    click(&mut w, ("clear-filter", ids[0].index()));
    w.ui.update(|window, _| {
        assert!(window.find("filter-summary").visible());
        assert!(window.try_find("clear-all-filters").is_none());
    });
    w.keys("escape");
    w.ui.update(|window, _| {
        assert!(window.try_find("filter-summary").is_none());
        assert!(grid.is_focused(window));
    });
    w.filter_by_cell(0, 0);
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

#[test]
fn a_full_integer_range_leaves_only_the_missing_value_policy() {
    use gewu_core::Filter;

    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), "value,id\n3,0\n3,1\n,2\n").unwrap();
    let mut w = TableWindow::open(file.path());
    w.ui.simulate_resize(size(px(980.), px(860.)));
    w.settle();
    for (policy, expected, rows) in [
        ("exclude-missing", Some(Filter::NotNull), vec![0, 1]),
        ("include-missing", None, vec![0, 1, 2]),
    ] {
        w.click(w.cell(0, 0), Modifiers::default());
        action(&mut w, EditFilter);
        click(&mut w, "Range");
        click(&mut w, ("range-bin", 0usize));
        click(&mut w, policy);
        click(&mut w, "apply-filter");
        assert_eq!(w.source_rows(), rows);
        let applied = w.read(|t| {
            t.applied_query()
                .filters()
                .first()
                .map(|f| f.filter.clone())
        });
        assert_eq!(applied, expected);
        w.ui.update(|window, _| {
            assert_eq!(
                window.try_find("filter-count").is_some(),
                expected.is_some()
            )
        });
    }
}

#[test]
fn selecting_all_log_bins_keeps_the_positive_finite_domain() {
    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(
        file.path(),
        "value,id\n3.0,0\n-1.0,1\n0.0,2\nNaN,3\n,4\ninf,5\n",
    )
    .unwrap();
    let mut w = TableWindow::open(file.path());
    w.ui.simulate_resize(size(px(980.), px(860.)));
    w.settle();
    w.click(w.cell(0, 0), Modifiers::default());
    action(&mut w, EditFilter);
    click(&mut w, "Range");
    click(&mut w, "range-display-options");
    let log_bins = w.ui.update(|window, _| {
        let log_bins = window.find("filter-log-bins").bounds().center();
        assert!(
            !window.find("filter-editor").bounds().contains(&log_bins),
            "the options reach past the editor"
        );
        log_bins
    });
    w.click(log_bins, Modifiers::default());
    w.keys("escape");
    click(&mut w, ("range-bin", 0usize));
    click(&mut w, "apply-filter");
    assert_eq!(w.source_rows(), [0, 4]);
}

#[test]
fn a_full_range_keeps_missing_values_but_excludes_nan_until_reset() {
    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), "value,id\n3.0,0\nNaN,1\n3.0,2\n,3\n").unwrap();
    let mut w = TableWindow::open(file.path());
    w.ui.simulate_resize(size(px(980.), px(860.)));
    w.settle();
    w.click(w.cell(0, 0), Modifiers::default());
    action(&mut w, EditFilter);
    click(&mut w, "Range");
    click(&mut w, ("range-bin", 0usize));
    click(&mut w, "apply-filter");
    assert_eq!(w.source_rows(), [0, 2, 3]);

    action(&mut w, EditFilter);
    click(&mut w, "apply-filter");
    assert_eq!(w.source_rows(), [0, 2, 3]);

    action(&mut w, EditFilter);
    click(&mut w, "reset-filter");
    click(&mut w, "apply-filter");
    assert_eq!(w.source_rows(), [0, 1, 2, 3]);
}

#[test]
fn range_display_options_dismiss_before_the_filter_and_preserve_its_draft() {
    let mut w = window();
    w.click(w.cell(0, 1), Modifiers::default());
    action(&mut w, EditFilter);
    click(&mut w, "Range");
    click(&mut w, ("range-bin", 0usize));
    click(&mut w, "range-display-options");
    click(&mut w, "filter-log-counts");
    w.ui.update(|window, _| {
        assert_eq!(window.find("filter-log-counts").checked(), Some(true));
        assert!(
            window.find("histogram-settings").bounds().bottom()
                < window.find(("range-bin", 0usize)).bounds().top(),
            "the options must not cover the histogram they change"
        );
    });
    w.keys("escape");
    w.ui.update(|window, _| {
        assert!(window.try_find("filter-log-counts").is_none());
        assert!(window.find("filter-editor").visible());
    });
    click(&mut w, "apply-filter");
    assert_eq!(w.source_rows(), [0]);
}

#[test]
fn a_press_outside_the_range_options_and_their_filter_closes_both() {
    use gpui_kit::point;

    let mut w = window();
    w.ui.simulate_resize(size(px(980.), px(860.)));
    w.settle();
    w.click(w.cell(0, 1), Modifiers::default());
    action(&mut w, EditFilter);
    click(&mut w, "Range");
    click(&mut w, "range-display-options");
    w.click(point(px(900.), px(700.)), Modifiers::default());
    w.ui.update(|window, _| {
        assert!(window.try_find("histogram-settings").is_none());
        assert!(window.try_find("filter-editor").is_none());
    });
}

fn open_many_distinct_values() -> TableWindow {
    use std::io::Write;

    let mut file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    writeln!(file, "tag,id\n,0").unwrap();
    for i in 1..=300 {
        writeln!(file, "station{i},{i}").unwrap();
    }
    let mut w = TableWindow::open(file.path());
    w.ui.simulate_resize(size(px(980.), px(860.)));
    w.settle();
    w
}

#[test]
fn reapplying_an_exact_filter_without_a_value_list_preserves_its_rows() {
    let mut w = open_many_distinct_values();
    w.filter_by_cell(1, 0);
    assert_eq!(w.source_rows(), [1]);
    w.keys("secondary-alt-f");
    click(&mut w, "apply-filter");
    assert_eq!(w.source_rows(), [1]);

    w.keys("secondary-alt-f");
    w.ui.update(|window, cx| {
        assert_eq!(window.find("Current selection").selected(), Some(true));
        window.click("Text", cx);
        window.click("only-missing", cx);
        window.click("Current selection", cx);
        assert_eq!(window.find("include-missing").checked(), Some(false));
        window.click("include-missing", cx);
        window.click("apply-filter", cx);
    });
    w.settle();
    assert_eq!(w.source_rows(), [0, 1]);

    w.keys("secondary-alt-f");
    w.ui.update(|window, cx| {
        window.click("reset-filter", cx);
        window.click("apply-filter", cx);
    });
    w.settle();
    assert_eq!(w.source_rows().len(), 301);
}

#[test]
fn resetting_a_numeric_exact_filter_loads_its_range_preview() {
    let mut w = open_many_distinct_values();
    w.filter_by_cell(1, 1);
    w.click(w.cell(0, 1), Modifiers::default());
    w.keys("secondary-alt-f");
    w.ui.update(|window, cx| {
        assert_eq!(window.find("Current selection").selected(), Some(true));
        window.click("reset-filter", cx);
    });
    w.settle();
    w.ui.update(|window, _| assert!(window.try_find(("range-bin", 0usize)).is_some()));
    assert_eq!(w.source_rows(), [1]);
}

#[test]
fn only_missing_survives_a_round_trip_through_the_values_checklist() {
    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), "number,id\n10,0\n,1\n20,2\n").unwrap();
    let mut w = TableWindow::open(file.path());
    w.ui.simulate_resize(size(px(980.), px(860.)));
    w.keys("secondary-alt-f");
    w.ui.update(|window, cx| {
        window.click("Range", cx);
        window.click("only-missing", cx);
        window.click("Values", cx);
        assert_eq!(window.find(("facet", 0usize)).checked(), Some(false));
        assert_eq!(window.find("include-missing").checked(), Some(true));
        window.click("Range", cx);
        assert_eq!(window.find("only-missing").checked(), Some(true));
        window.click("apply-filter", cx);
    });
    w.settle();
    assert_eq!(w.source_rows(), [1]);
}

#[test]
fn clicking_include_missing_after_only_missing_includes_rows_of_both_kinds() {
    use std::io::Write;

    let mut file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    writeln!(file, "tag,id\nfound,1\n,2").unwrap();
    let mut w = TableWindow::open(file.path());
    w.ui.simulate_resize(size(px(980.), px(860.)));
    w.settle();
    w.keys("secondary-alt-f");
    w.ui.update(|window, cx| {
        window.click("Text", cx);
        window.click("only-missing", cx);
        assert_eq!(window.find("include-missing").checked(), Some(false));
        window.click("include-missing", cx);
        assert_eq!(window.find("include-missing").checked(), Some(true));
        assert_eq!(window.find("only-missing").checked(), Some(false));
        window.click("apply-filter", cx);
    });
    w.settle();
    assert_eq!(w.source_rows(), [0, 1]);
}

fn apply_score_range(w: &mut TableWindow, minimum: &str, maximum: Option<&str>) {
    w.click(w.cell(0, 1), Modifiers::default());
    action(w, EditFilter);
    click(w, "Range");
    w.ui.update(|window, cx| {
        window.click("Minimum", cx);
        window.input(minimum, cx);
        if let Some(value) = maximum {
            window.click("Maximum", cx);
            window.input(value, cx);
        }
        window.click("apply-filter", cx);
    });
    w.settle();
}

#[test]
fn invalid_filter_preserves_the_displayed_query_and_recovers_on_edit() {
    use std::sync::Arc;

    let mut w = window();
    let original = w.read(|t| t.view().clone());
    apply_score_range(&mut w, "20", Some("3"));
    w.read(|t| {
        assert!(Arc::ptr_eq(&original, t.view()));
        assert!(t.session.requested().filters().is_empty());
        assert_eq!(
            t.session.error().map(crate::ui::errors::message).as_deref(),
            Some("The minimum 20 is greater than the maximum 3.")
        );
        assert!(!t.session.is_running());
    });
    w.filter_by_cell(0, 1);
    assert!(w.read(|t| t.session.error().is_none()));
    assert_eq!(w.source_rows(), [0]);
}

#[test]
fn a_filter_that_keeps_every_row_stays_in_the_summary_until_its_replacement_applies() {
    let mut w = window();
    let base_footer_height =
        w.ui.update(|window, _| window.find("document-footer").bounds().size.height);
    let score = w.read(|t| t.columns()[col(1)].id);
    let raw = score.index();
    apply_score_range(&mut w, "0", None);
    assert_eq!(w.source_rows().len(), 5);
    w.ui.update(|window, cx| {
        let footer = window.find("document-footer").bounds();
        let pill = window.find("filter-count").bounds();
        assert_eq!(footer.size.height, base_footer_height);
        assert!(pill.top() > footer.top() && pill.bottom() < footer.bottom());
        assert_eq!(window.find("filter-count").label(), Some("1 filter"));
        window.click("filter-count", cx);
    });
    w.settle();
    click(&mut w, ("edit-filter", raw));
    assert_eq!(w.read(|t| t.filter_panel_column()), Some(score));
    w.keys("escape");
    click(&mut w, "filter-count");
    w.ui.update(|window, cx| {
        window.click(("clear-filter", raw), cx);
        let table = w.table.read(cx);
        assert!(table.session.is_running());
        assert!(table.session.requested().filters().is_empty());
        assert_eq!(table.applied_query().filters().len(), 1);
        window.render_frame(cx);
        assert_eq!(window.find("filter-count").label(), Some("1 filter"));
    });
    w.settle();
    assert!(w.ui.update(|window, _| window.try_find("filter-count").is_none()));
    assert_eq!(w.source_rows().len(), 5);
}

/// Whether a line runs down the grid at the right edge of a column.
fn has_column_line(w: &mut TableWindow, column: usize) -> bool {
    let header = w.header_bounds(column);
    w.ui.update(|window, cx| {
        window.render_frame(cx);
        let scale = window.scale_factor();
        window.painted_quads().iter().any(|quad| {
            let bounds = quad.bounds.map(|edge| px(edge.0 / scale));
            bounds.size.width <= px(1.)
                && bounds.top() >= header.bottom() - px(1.)
                && (bounds.right() - header.right()).abs() <= px(1.)
        })
    })
}

#[test]
fn empty_filtered_grid_recovers_only_when_the_reset_draft_is_applied() {
    let mut w = window();
    assert!(has_column_line(&mut w, 0));
    action(&mut w, EditFilter);
    click(&mut w, "all-values");
    click(&mut w, "apply-filter");
    assert!(w.source_rows().is_empty());
    assert!(
        !has_column_line(&mut w, 0),
        "column lines would run through the message"
    );
    w.keys("secondary-a down end");
    assert_eq!(w.selection(), None);
    w.keys("secondary-f");
    w.type_in_find("marker");
    w.ui.update(|window, _| assert_eq!(window.find("find-notice").label(), Some("No matches")));
    w.keys("escape");
    click(&mut w, "empty-edit-filter");
    click(&mut w, "reset-filter");
    click(&mut w, "cancel-filter");
    assert!(w.source_rows().is_empty());
    action(&mut w, EditFilter);
    click(&mut w, "reset-filter");
    click(&mut w, "apply-filter");
    assert_eq!(w.source_rows(), [0, 1, 2, 3, 4]);
    action(&mut w, EditFilter);
    click(&mut w, "all-values");
    click(&mut w, "apply-filter");
    click(&mut w, "empty-clear-filters");
    assert_eq!(w.source_rows(), [0, 1, 2, 3, 4]);
}
