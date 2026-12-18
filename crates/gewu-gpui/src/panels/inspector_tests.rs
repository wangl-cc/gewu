use std::sync::Arc;

use gewu_app::{AppliedView, ColumnEdit, TableSession, TableTransition, VisibleColumns};
use gpui_kit::{AppContext, TestAppContext, VisualTestContext, px, test::TestWindowExt};

use super::{dataset, options, settle};
use crate::panels::Inspector;

#[test]
fn inspector_keeps_axes_within_visible_columns_after_a_chart_switch() {
    let cx = TestAppContext::single();
    let snapshot = dataset();
    let columns = VisibleColumns::from(snapshot.dataset().column_infos());
    let (handle, inspector) = crate::ui_fixture::open_window(&cx, |cx| {
        gpui_kit::init(cx);
        let snapshot = snapshot.clone();
        let columns = columns.clone();
        gpui_kit::open_window(options(), cx, move |_, cx| {
            cx.new(|cx| Inspector::new(snapshot, columns, cx))
        })
    });
    let mut ui = VisualTestContext::from_window(handle, &cx);
    settle(&mut ui);
    ui.update(|w, cx| w.click("Chart", cx));
    settle(&mut ui);
    let numeric = columns.iter().find(|c| c.capabilities.scatter).unwrap();
    ui.update(|w, cx| {
        assert_eq!(w.find("Y axis").value(), Some(numeric.name.as_str()));
        w.click("Y axis", cx);
        assert_eq!(w.find("Y axis").expanded(), Some(true));
        w.press("escape", cx);
    });
    settle(&mut ui);
    ui.update(|_, cx| {
        inspector.update(cx, |p, cx| {
            let mut table = TableSession::new(snapshot.clone());
            let scatter = columns
                .iter()
                .filter(|c| c.capabilities.scatter)
                .map(|c| c.id)
                .collect();
            assert!(matches!(
                table.edit_columns(ColumnEdit::Hide(scatter)),
                TableTransition::Columns(_)
            ));
            p.set_context(snapshot.clone(), table.snapshot().columns().clone(), cx)
        });
    });
    settle(&mut ui);
    ui.update(|w, _| {
        assert_eq!(w.find("Y axis").disabled(), Some(true));
        assert_ne!(w.find("Y axis").value(), Some(numeric.name.as_str()));
    });
}

#[test]
fn inspector_bins_expose_the_same_interval_and_count_as_their_hover_labels() {
    let cx = TestAppContext::single();
    let snapshot = dataset();
    let columns = snapshot.dataset().column_infos();
    let (handle, _) = crate::ui_fixture::open_window(&cx, |cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options(), cx, move |_, cx| {
            cx.new(|cx| {
                let mut panel = Inspector::new(snapshot, columns.clone().into(), cx);
                panel.inspect(columns[1].id, cx);
                panel
            })
        })
    });
    let mut ui = VisualTestContext::from_window(handle, &cx);
    settle(&mut ui);
    ui.update(|w, _| {
        let bin = w.find(("inspector-histogram-bin", 0usize));
        assert_eq!(bin.role(), Some(gpui_kit::Role::Image));
        assert_eq!(bin.label(), Some("≤ 4 · 1 row"));
        assert!(bin.bounds().size.width > px(0.));
    });
}

fn chart_with_duplicate_columns(app: &TestAppContext) -> VisualTestContext {
    use std::io::Write;

    let mut file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    write!(file, "Source row,Source row\n11,22\n33,44\n").unwrap();
    let snapshot = AppliedView::new(Arc::new(gewu_core::Dataset::open(file.path()).unwrap()));
    let columns = snapshot.dataset().column_infos();
    let (handle, _inspector) = crate::ui_fixture::open_window(app, |cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options(), cx, move |_, cx| {
            cx.new(|cx| Inspector::new(snapshot, columns.into(), cx))
        })
    });
    let mut ui = VisualTestContext::from_window(handle, app);
    settle(&mut ui);
    ui.update(|w, cx| w.click("Chart", cx));
    settle(&mut ui);
    ui
}

#[test]
fn chart_limits_stay_in_place_when_a_point_readout_appears() {
    let app = TestAppContext::single();
    let mut ui = chart_with_duplicate_columns(&app);
    let (plot_bounds, limits_top_idle) = ui.update(|w, _| {
        assert_eq!(w.find("Chart").role(), Some(gpui_kit::Role::Tab));
        assert_eq!(w.find("Chart").selected(), Some(true));
        assert_eq!(w.find("Column").selected(), Some(false));
        assert_eq!(w.find("log-x").disabled(), Some(true));
        assert_eq!(w.find("log-x").checked(), Some(false));
        assert_ne!(w.find("log-y").disabled(), Some(true));
        assert_eq!(w.find("log-y").checked(), Some(false));
        assert_eq!(w.find("scatter-limits").value(), Some("2,048"));
        assert!(w.try_find(("points", 2048usize)).is_none());
        assert!(w.try_find("scatter-readout").is_none());
        (
            w.find("scatter-plot").bounds(),
            w.find("scatter-limits").bounds().top(),
        )
    });
    let data = crate::panels::scatter_data_bounds(plot_bounds);
    ui.simulate_mouse_move(
        gpui_kit::point(data.left(), data.bottom()),
        None,
        gpui_kit::Modifiers::default(),
    );
    settle(&mut ui);
    ui.update(|w, cx| {
        let readout = w.find("scatter-readout").bounds();
        let limits = w.find("scatter-limits").bounds();
        assert_eq!(limits.top(), limits_top_idle);
        assert!(limits.bottom() <= readout.top());
        w.click("scatter-limits", cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        assert_eq!(
            w.find(("points", 2048usize)).role(),
            Some(gpui_kit::Role::RadioButton)
        );
        assert_eq!(w.find(("points", 2048usize)).checked(), Some(true));
        assert_eq!(w.find(("points", 512usize)).checked(), Some(false));
        w.press("escape", cx);
    });
    settle(&mut ui);
    ui.update(|w, _| assert!(w.try_find(("points", 2048usize)).is_none()));
}

#[test]
fn chart_picker_keeps_duplicate_column_names_distinct_from_the_source_row_axis() {
    let app = TestAppContext::single();
    let mut ui = chart_with_duplicate_columns(&app);
    ui.update(|w, cx| {
        w.click("X axis", cx);
        assert_eq!(w.find("X axis").expanded(), Some(true));
        assert_eq!(w.find("X axis").role(), Some(gpui_kit::Role::ComboBox));
        assert_eq!(w.find("X axis").value(), Some("Source row"));
        w.press("down", cx);
        w.press("down", cx);
        w.press("enter", cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        assert_eq!(w.find("X axis").value(), Some("Source row · column 2"));
        assert_ne!(w.find("log-x").disabled(), Some(true));
        w.click("X axis", cx);
        w.press("up", cx);
        w.press("enter", cx);
    });
    settle(&mut ui);
    ui.update(|w, _| {
        assert_eq!(w.find("X axis").value(), Some("Source row · column 1"));
        assert_eq!(w.find("X axis").expanded(), Some(false));
    });
}

#[test]
fn column_inspector_aligns_picker_full_width_and_omits_redundant_storage() {
    let cx = TestAppContext::single();
    let snapshot = dataset();
    let columns = snapshot.dataset().column_infos();
    let (handle, _) = crate::ui_fixture::open_window(&cx, |cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options(), cx, move |_, cx| {
            cx.new(|cx| {
                let mut panel = Inspector::new(snapshot, columns.clone().into(), cx);
                panel.inspect(columns[1].id, cx);
                panel
            })
        })
    });
    let mut ui = VisualTestContext::from_window(handle, &cx);
    settle(&mut ui);
    ui.update(|w, cx| {
        let column_tab = w.find("Column").bounds();
        let chart_tab = w.find("Chart").bounds();
        let picker = w.find("Inspect column").bounds();
        assert!(picker.left() <= column_tab.left());
        assert!(picker.right() >= chart_tab.right());
        let texts = gpui_kit::base::test_support::texts(w);
        assert!(
            !texts.iter().any(|t| t.text() == "Storage"),
            "int64 column should not repeat Storage: Int64"
        );
        assert!(w.try_find(("bins", 40usize)).is_none());
        w.click("histogram-options", cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| {
        assert_eq!(
            w.find(("bins", 40usize)).role(),
            Some(gpui_kit::Role::RadioButton)
        );
        assert_eq!(w.find(("bins", 40usize)).checked(), Some(true));
        assert_eq!(
            w.find("inspector-log-counts").role(),
            Some(gpui_kit::Role::CheckBox)
        );
        w.press("escape", cx);
    });
    settle(&mut ui);
    ui.update(|w, _| assert!(w.try_find(("bins", 40usize)).is_none()));
}
