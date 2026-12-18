use std::sync::Arc;

use gewu_app::TableSession;
use gewu_core::{AxisScale, ColumnInfo};

use super::{ColumnResults, Section, SectionData, SectionExpansion};

#[test]
fn scatter_reports_missing_and_nonpositive_pairs_with_and_without_a_plot() {
    use gewu_app::AppliedView;
    use gpui_kit::{AppContext, TestAppContext, VisualTestContext, test::TestWindowExt};

    use super::super::{Inspector, Page};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("omissions.csv");
    for (last, plotted) in [(1, true), (0, false)] {
        std::fs::write(&path, format!("x,y\n0,\n1,0\n2,{last}\n")).unwrap();
        let snapshot = AppliedView::new(Arc::new(gewu_core::Dataset::open(&path).unwrap()));
        let columns = snapshot.dataset().column_infos();
        let app = TestAppContext::single();
        let (window, _) = crate::ui_fixture::open_window(&app, |cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(Default::default(), cx, move |_, cx| {
                cx.new(|cx| {
                    let mut panel = Inspector::new(TableSession::new(snapshot).snapshot(), cx);
                    panel.chart.y = Some(columns[1].id);
                    panel.chart.y_scale = AxisScale::Log10;
                    panel.set_page(Page::Chart, cx);
                    panel
                })
            })
        });
        let mut ui = VisualTestContext::from_window(window, &app);
        ui.run_until_parked();
        ui.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(w.try_find("scatter-plot").is_some(), plotted);
            let expected = if plotted {
                "1 missing or non-finite pair, 1 nonpositive pair omitted"
            } else {
                "1 missing or non-finite pair, 2 nonpositive pairs omitted"
            };
            assert_eq!(w.find("scatter-omissions").label(), Some(expected));
        });
    }
}

#[test]
fn expanded_sections_follow_capabilities_and_keep_unaffected_cached_analysis() {
    let snapshot = crate::panels::tests::dataset();
    let schema = snapshot.dataset().column_infos();
    let numeric = &schema[1];
    let text = &schema[0];
    let mut expansion = SectionExpansion::default();
    let selected = |col: &ColumnInfo, s: SectionExpansion| {
        s.available(col)
            .filter_map(|(section, expanded)| expanded.then_some(section))
            .collect::<Vec<_>>()
    };
    assert_eq!(selected(numeric, expansion), [
        Section::Overview,
        Section::Statistics,
        Section::Distribution
    ]);
    assert_eq!(selected(text, expansion), [
        Section::Overview,
        Section::Values
    ]);
    let snapshots = |expansion, bins| {
        ColumnResults::load(
            snapshot.analyses(),
            numeric.clone(),
            expansion,
            bins,
            AxisScale::Linear,
        )
    };
    let result = snapshots(expansion, super::charts::DEFAULT_BINS);
    let stats = |r: &ColumnResults| {
        r.sections
            .iter()
            .find_map(|(_, data)| {
                if let Some(Ok(SectionData::Statistics(s))) = data {
                    Some(s.clone())
                } else {
                    None
                }
            })
            .unwrap()
    };
    let original = stats(&result);
    let changed = snapshots(expansion, 2);
    assert!(Arc::ptr_eq(&stats(&changed), &original));
    expansion.set(Section::Statistics, false);
    expansion.set(Section::Values, true);
    assert_eq!(selected(numeric, expansion), [
        Section::Overview,
        Section::Distribution,
        Section::Values
    ]);
    assert!(
        snapshots(expansion, 2)
            .sections
            .iter()
            .any(|(s, d)| *s == Section::Statistics && d.is_none())
    );
}

#[test]
fn hidden_inspector_defers_analysis_until_its_current_rows_are_shown() {
    use gewu_app::TableQuery;
    use gewu_core::Filter;
    use gpui_kit::{AppContext, TestAppContext};

    use super::super::{Inspector, Showing};

    let original = crate::panels::tests::dataset();
    let columns = original.dataset().column_infos();
    let mut query = TableQuery::default();
    query.set_filter(
        columns[0].id,
        Filter::exact(vec!["keep".into()], false, false),
    );
    let filtered = original.applying(Arc::new(query)).unwrap();
    let app = TestAppContext::single();
    let inspector =
        app.update(|cx| cx.new(|cx| Inspector::new(TableSession::new(original).snapshot(), cx)));
    app.update(|cx| {
        inspector.update(cx, |panel, cx| {
            panel.set_visible(false, cx);
            panel.set_context(TableSession::new(filtered).snapshot(), cx);
            assert!(matches!(panel.showing, Showing::Empty));
        })
    });
    app.run_until_parked();
    app.read(|cx| assert!(matches!(inspector.read(cx).showing, Showing::Empty)));
    app.update(|cx| inspector.update(cx, |panel, cx| panel.set_visible(true, cx)));
    app.run_until_parked();
    app.read(|cx| {
        let Showing::Column(result) = &inspector.read(cx).showing else {
            panic!("expected the current filtered column analysis");
        };
        assert!(result.sections.iter().any(|(_, data)| {
            matches!(data, Some(Ok(SectionData::Values { distinct: 1, rows })) if rows == &[("keep".into(), 3)])
        }));
    });
}

#[test]
fn changing_rows_column_and_bin_count_only_displays_the_final_analysis() {
    use gewu_app::TableQuery;
    use gewu_core::Filter;
    use gpui_kit::{AppContext, TestAppContext};

    use super::super::{Inspector, Page, Showing};

    let original = crate::panels::tests::dataset();
    let columns = original.dataset().column_infos();
    let score = columns[1].id;
    let mut query = TableQuery::default();
    query.set_filter(
        columns[0].id,
        Filter::exact(vec!["keep".into()], false, false),
    );
    let filtered = original.applying(Arc::new(query)).unwrap();
    let app = TestAppContext::single();
    let inspector =
        app.update(|cx| cx.new(|cx| Inspector::new(TableSession::new(original).snapshot(), cx)));
    app.update(|cx| inspector.update(cx, |panel, cx| panel.set_page(Page::Chart, cx)));
    app.run_until_parked();
    let old_chart = app.read(|cx| {
        let panel = inspector.read(cx);
        let Showing::Chart { chart, .. } = &panel.showing else {
            panic!("expected chart")
        };
        assert_eq!(panel.plotted_column(chart.entity_id()), Some(score));
        chart.entity_id()
    });
    app.update(|cx| {
        inspector.update(cx, |panel, cx| {
            panel.inspect(score, cx);
            panel.set_page(Page::Chart, cx);
            panel.inspect(columns[0].id, cx);
            panel.set_context(TableSession::new(filtered.clone()).snapshot(), cx);
            panel.column.bins = 4;
            panel.inspect(score, cx);
        })
    });
    app.run_until_parked();
    app.read(|cx| {
        assert_eq!(inspector.read(cx).plotted_column(old_chart), None);
        let Showing::Column(result) = &inspector.read(cx).showing else {
            panic!("expected column analysis")
        };
        let histogram = result
            .sections
            .iter()
            .find_map(|(_, data)| {
                if let Some(Ok(SectionData::Distribution(histogram))) = data {
                    Some(histogram)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(histogram.histogram.counts.iter().sum::<u64>(), 3);
        let expected = filtered
            .analyses()
            .distribution_with_ranges(score, 4, AxisScale::Linear)
            .unwrap();
        assert!(Arc::ptr_eq(histogram, &expected));
    });
}

#[test]
fn common_values_bound_each_label_and_preserve_frequencies_and_full_cached_values() {
    let (snapshot, chosen) = crate::panels::tests::long_values();
    let col = &snapshot.dataset().column_infos()[0];
    let data = ColumnResults::load(
        snapshot.analyses(),
        col.clone(),
        Default::default(),
        super::charts::DEFAULT_BINS,
        AxisScale::Linear,
    );
    let rows = data
        .sections
        .iter()
        .find_map(|(_, d)| {
            if let Some(Ok(SectionData::Values { rows, .. })) = d {
                Some(rows)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(rows.len(), 3);
    assert!(
        rows.iter().all(|(label, count)| label.len() < 100
            && !label.contains(['\r', '\n'])
            && *count == 1)
    );
    let preview = crate::ui::preview::value_preview(&chosen);
    assert_eq!(
        rows.iter().filter(|(label, _)| *label == preview).count(),
        2
    );
    assert!(
        snapshot
            .analyses()
            .values(col.id)
            .unwrap()
            .values
            .iter()
            .any(|v| v.label == chosen)
    );
}
