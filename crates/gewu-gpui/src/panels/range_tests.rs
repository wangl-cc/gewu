use std::sync::Arc;

use gewu_app::AppliedView;
use gewu_core::{AxisScale, Dataset, Filter, RangeInput};
use gpui_kit::{VisualTestContext, px, test::TestWindowExt};

use super::{filter_app, open_filter_editor, settle};

fn integers(values: impl Iterator<Item = u64>) -> AppliedView {
    use std::io::Write;

    let mut csv = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    writeln!(csv, "value").unwrap();
    for value in values {
        writeln!(csv, "{value}").unwrap();
    }
    AppliedView::new(Arc::new(Dataset::open(csv.path()).unwrap()))
}

#[test]
fn only_floating_point_range_descriptions_mention_nan() {
    use crate::ui::preview::filter_description;

    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), "count,price\n1,1.5\n2,2.5\n").unwrap();
    let dataset = Dataset::open(file.path()).unwrap();
    let columns = dataset.column_infos();
    let range = Filter::range(None, None, true);
    assert!(!filter_description(&columns[0], &range).contains("NaN"));
    assert!(filter_description(&columns[1], &range).contains("excludes NaN"));
}

#[test]
fn clearing_the_last_typed_bound_removes_a_reopened_full_range() {
    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), "value\n1.5\n2.5\nNaN\n").unwrap();
    let snapshot = AppliedView::new(Arc::new(Dataset::open(file.path()).unwrap()));
    let column = snapshot.dataset().column_infos()[0].clone();
    let app = filter_app();
    let initial = Filter::range(None, None, true);
    let (mut ui, submitted) = open_filter_editor(&app, snapshot, column, Some(&initial));
    ui.update(|w, cx| {
        w.click("Minimum", cx);
        w.input("2", cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        w.press("backspace", cx);
        w.click("apply-filter", cx);
    });
    settle(&mut ui);
    assert_eq!(submitted.take().1, None);
}

#[test]
fn brushing_range_bins_preserves_integer_bounds_beyond_f64_precision() {
    let snapshot = integers(9007199254740992..=9007199254741008);
    let column = snapshot.dataset().column_infos()[0].clone();
    let distribution = snapshot
        .analyses()
        .filter_distribution(column.id, 40, AxisScale::Linear)
        .unwrap();
    let ranges = &distribution.as_ref().as_ref().unwrap().ranges;
    let lower: RangeInput = ranges[1].min.clone().unwrap().into();
    let upper: RangeInput = ranges[3].max.clone().unwrap().into();
    let app = filter_app();
    let (mut ui, submitted) = open_filter_editor(&app, snapshot, column, None);
    ui.update(|w, cx| w.click("Range", cx));
    settle(&mut ui);
    ui.update(|w, cx| {
        assert!(w.try_find("filter-log-counts").is_none());
        w.click("range-display-options", cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        assert_eq!(
            w.find("filter-log-counts").role(),
            Some(gpui_kit::Role::CheckBox)
        );
        w.click("range-display-options", cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        assert!(w.try_find("filter-log-counts").is_none());
        let plot = w.find(("range-bin", 1usize)).bounds();
        let low = w.find("Minimum").bounds();
        let high = w.find("Maximum").bounds();
        assert!(
            plot.bottom() < low.top(),
            "bounds belong below the histogram"
        );
        assert_eq!(low.size.height, crate::theme::metrics::COMPACT_HEIGHT);
        assert_eq!(low.size.height, high.size.height);
        assert_eq!(low.top(), high.top());
        assert!(low.right() < high.left());
        w.drag_to(("range-bin", 1usize), ("range-bin", 3usize), cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| w.click("apply-filter", cx));
    settle(&mut ui);
    assert_eq!(
        submitted.take().1,
        Some(Filter::range(Some(lower), Some(upper), true))
    );
}

#[test]
fn the_histogram_is_one_tab_stop_whose_bins_the_arrow_keys_choose() {
    let snapshot = integers(0..=10);
    let column = snapshot.dataset().column_infos()[0].clone();
    let distribution = snapshot
        .analyses()
        .filter_distribution(column.id, 40, AxisScale::Linear)
        .unwrap();
    let ranges = &distribution.as_ref().as_ref().unwrap().ranges;
    let (lower, upper): (RangeInput, RangeInput) = (
        ranges[2].min.clone().unwrap().into(),
        ranges[4].max.clone().unwrap().into(),
    );
    let app = filter_app();
    let (mut ui, submitted) = open_filter_editor(&app, snapshot, column, None);
    ui.update(|w, cx| w.click("Range", cx));
    settle(&mut ui);
    // The plot comes right before the bounds in the tab order, as a single stop.
    ui.update(|w, cx| {
        w.click("Minimum", cx);
        w.focus_prev(cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        assert_eq!(w.find("range-plot").focused(), Some(true));
        w.focus_prev(cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        assert_eq!(w.find("range-display-options").focused(), Some(true));
        w.focus_next(cx);
    });
    settle(&mut ui);
    ui.update(|w, _| {
        assert_eq!(w.find(("range-bin", 0usize)).focused(), None);
    });
    for key in ["right", "right", "space", "right", "right", "shift-space"] {
        ui.update(|w, cx| w.press(key, cx));
        settle(&mut ui);
    }
    ui.update(|w, cx| {
        assert!(w.find("range-plot").value().unwrap().contains("1 row"));
        w.focus_next(cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        assert_eq!(w.find("range-plot").focused(), Some(false));
        w.click("apply-filter", cx);
    });
    settle(&mut ui);
    assert_eq!(
        submitted.take().1,
        Some(Filter::range(Some(lower), Some(upper), true))
    );
}

#[test]
fn dragging_range_handles_adjusts_bounds_independently() {
    let snapshot = integers(0..=10);
    let column = snapshot.dataset().column_infos()[0].clone();
    let distribution = snapshot
        .analyses()
        .filter_distribution(column.id, 40, AxisScale::Linear)
        .unwrap();
    let ranges = &distribution.as_ref().as_ref().unwrap().ranges;
    let last = ranges.len() - 1;
    let lower: RangeInput = ranges[2].min.clone().unwrap().into();
    let upper: RangeInput = ranges[4].max.clone().unwrap().into();
    let app = filter_app();
    let (mut ui, submitted) = open_filter_editor(&app, snapshot, column, None);
    ui.update(|w, cx| w.click("Range", cx));
    settle(&mut ui);
    ui.update(|w, cx| {
        let min_handle = w.find("range-handle-min").bounds();
        let max_handle = w.find("range-handle-max").bounds();
        let first_bin = w.find(("range-bin", 0usize)).bounds();
        let last_bin = w.find(("range-bin", last)).bounds();
        for (handle, edge) in [
            (min_handle, first_bin.left()),
            (max_handle, last_bin.right()),
        ] {
            assert!((handle.center().x - edge).abs() <= gpui_kit::px(1.));
        }
        w.click(("range-bin", 5usize), cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        // Both stay reachable around a single bin.
        let min_handle = w.find("range-handle-min").bounds();
        let max_handle = w.find("range-handle-max").bounds();
        assert!(min_handle.right() - max_handle.left() <= gpui_kit::px(2.));
        w.drag_to("range-handle-min", ("range-bin", 2usize), cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        w.drag_to("range-handle-max", ("range-bin", 4usize), cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| w.click("apply-filter", cx));
    settle(&mut ui);
    assert_eq!(
        submitted.take().1,
        Some(Filter::range(Some(lower), Some(upper), true))
    );
}

#[test]
fn range_handles_keep_manual_bounds_between_bin_edges() {
    let snapshot = integers(0..400);
    let column = snapshot.dataset().column_infos()[0].clone();
    let app = filter_app();
    let initial = Filter::range(Some("13".into()), Some("76".into()), true);
    let (mut ui, submitted) = open_filter_editor(&app, snapshot.clone(), column, Some(&initial));
    let apply = |ui: &mut VisualTestContext| {
        ui.update(|w, cx| w.click("apply-filter", cx));
        settle(ui);
        submitted.take()
    };
    let row_count = |(column, filter): (_, Option<Filter>)| {
        let filter = gewu_core::ColumnFilter {
            column,
            filter: filter.unwrap(),
        };
        snapshot.dataset().filter(&[filter]).unwrap().row_count()
    };
    ui.update(|w, cx| w.click("range-handle-min", cx));
    settle(&mut ui);
    assert_eq!(apply(&mut ui).1, Some(initial));

    // The lower endpoint lies inside the second bin. Only the maximum snaps to 59.
    ui.update(|w, cx| w.drag_to("range-handle-max", ("range-bin", 5usize), cx));
    settle(&mut ui);
    assert_eq!(row_count(apply(&mut ui)), 47);
    ui.update(|w, cx| {
        let handle = w.find("range-handle-max").bounds();
        let bin = w.find(("range-bin", 5usize)).bounds();
        assert!((handle.center().x - bin.right()).abs() <= px(1.));
        w.click("Maximum", cx);
        w.press("secondary-a", cx);
        w.input("76", cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| w.drag_to("range-handle-min", ("range-bin", 2usize), cx));
    settle(&mut ui);
    assert_eq!(row_count(apply(&mut ui)), 57);

    // Crossing a snapped minimum clamps the maximum to that bin, preserving the minimum.
    ui.update(|w, cx| w.drag_to("range-handle-max", ("range-bin", 0usize), cx));
    settle(&mut ui);
    assert_eq!(row_count(apply(&mut ui)), 10);
}

#[test]
fn brushed_dates_show_calendar_labels_and_submit_exact_bounds_after_reopening() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("dates.csv");
    std::fs::write(
        &path,
        "day\n2024-03-15\n2024-03-16\n2024-03-17\n2024-03-18\n",
    )
    .unwrap();
    let snapshot = AppliedView::new(Arc::new(Dataset::open(path).unwrap()));
    let column = snapshot.dataset().column_infos()[0].clone();
    let distribution = snapshot
        .analyses()
        .filter_distribution(column.id, 40, AxisScale::Linear)
        .unwrap();
    let ranges = &distribution.as_ref().as_ref().unwrap().ranges;
    let low: RangeInput = ranges[1].min.clone().unwrap().into();
    let high: RangeInput = ranges[2].max.clone().unwrap().into();
    assert_eq!((low.text(), high.text()), ("@19798", "@19799"));
    let expected = Filter::range(Some(low), Some(high), true);
    for requested in [None, Some(&expected)] {
        let app = filter_app();
        let brush = requested.is_none();
        let (mut ui, submitted) =
            open_filter_editor(&app, snapshot.clone(), column.clone(), requested);
        if brush {
            ui.update(|w, cx| w.click("Range", cx));
            settle(&mut ui);
            ui.update(|w, cx| w.drag_to(("range-bin", 1usize), ("range-bin", 2usize), cx));
            settle(&mut ui);
        }
        ui.update(|w, cx| {
            assert_eq!(
                w.find(("brush-preview", 0usize)).label(),
                Some("2024-03-16")
            );
            assert_eq!(
                w.find(("brush-preview", 1usize)).label(),
                Some("2024-03-17")
            );
            w.click("apply-filter", cx);
        });
        assert_eq!(submitted.take(), (column.id, Some(expected.clone())));
    }
}

#[test]
fn brushed_float_preview_preserves_exact_bounds_and_yields_to_manual_edits() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("float.csv");
    std::fs::write(&path, "temperature\n10.2\n12.7\n19.2\n").unwrap();
    let snapshot = AppliedView::new(Arc::new(Dataset::open(path).unwrap()));
    let column = snapshot.dataset().column_infos()[0].clone();
    let distribution = snapshot
        .analyses()
        .filter_distribution(column.id, 40, AxisScale::Linear)
        .unwrap();
    let ranges = &distribution.as_ref().as_ref().unwrap().ranges;
    let index = ranges
        .iter()
        .position(|bin| {
            bin.min.is_some()
                && bin
                    .max
                    .as_ref()
                    .is_some_and(|bound| bound.filter_text().len() > 14)
        })
        .expect("a bin with a long inclusive maximum");
    let lower: RangeInput = ranges[index].min.clone().unwrap().into();
    let upper: RangeInput = ranges[index].max.clone().unwrap().into();

    let app = filter_app();
    let (mut ui, submitted) = open_filter_editor(&app, snapshot, column, None);
    ui.update(|w, cx| w.click("Range", cx));
    settle(&mut ui);
    ui.update(|w, cx| w.click(("range-bin", index), cx));
    settle(&mut ui);
    ui.update(|w, cx| {
        assert!(w.try_find(("brush-preview", 1usize)).is_some());
        w.click("apply-filter", cx);
    });
    assert_eq!(
        submitted.take().1,
        Some(Filter::range(Some(lower.clone()), Some(upper), true))
    );
    ui.update(|w, cx| w.click(("brush-preview", 1usize), cx));
    settle(&mut ui);
    ui.update(|w, cx| {
        assert!(w.try_find(("brush-preview", 1usize)).is_none());
        w.press("secondary-a", cx);
        w.input("19.212345678901234", cx);
        w.click("Minimum", cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        assert!(w.try_find(("brush-preview", 1usize)).is_none());
        w.click("apply-filter", cx);
    });
    assert_eq!(
        submitted.take().1,
        Some(Filter::range(
            Some(lower),
            Some("19.212345678901234".into()),
            true
        ))
    );
}
