use std::sync::Arc;

use gewu_app::AppliedView;
use gewu_core::{Dataset, Filter};
use gpui_kit::{px, test::TestWindowExt};

use super::{dataset, filter_app, long_values, open_filter_editor, settle};
use crate::ui::preview::{filter_description, value_preview};

#[test]
fn selecting_one_exact_value_submits_a_filter_and_retains_alternatives_when_reopened() {
    let cx = filter_app();
    let snapshot = dataset();
    let col = snapshot.dataset().column_infos()[0].clone();
    let (mut ui, submitted) = open_filter_editor(&cx, snapshot.clone(), col.clone(), None);
    ui.update(|w, cx| {
        assert_eq!(w.find("Values").role(), Some(gpui_kit::Role::Tab));
        assert_eq!(w.find("Values").selected(), Some(true));
        assert_eq!(w.find("Text").selected(), Some(false));
        assert!(w.try_find("include-missing").is_none());
        assert_eq!(w.find("apply-filter").checked(), None);
        let group = w.find("value-selection").bounds();
        for member in [
            w.find("all-values").bounds(),
            w.find(("facet", 0usize)).bounds(),
        ] {
            assert!(group.contains(&member.center()));
        }
        assert!(group.bottom() < w.find("apply-filter").bounds().top());
        let select_all = |w: &gpui_kit::Window| {
            let all = w.find("all-values");
            (all.checked(), all.indeterminate())
        };
        assert_eq!(select_all(w).0, Some(true));
        w.click("all-values", cx);
        assert_eq!(select_all(w).0, Some(false));
        assert!(w.try_find("include-missing").is_none());
        w.click(("facet", 0usize), cx);
        assert_eq!(select_all(w).1, Some(true));
        w.click("all-values", cx);
        assert_eq!(select_all(w).0, Some(true));
        w.click("all-values", cx);
        w.click(("facet", 0usize), cx);
        w.click("apply-filter", cx);
    });
    settle(&mut ui);
    let applied = submitted.take();
    let choices = snapshot
        .filtered()
        .filter_choices(col.id)
        .unwrap()
        .values
        .unwrap();
    assert_eq!(
        applied,
        (
            col.id,
            Some(Filter::exact(vec![choices[0].value.clone()], false, false))
        )
    );
    let filtered = snapshot
        .applying(Arc::new(gewu_app::TableQuery {
            filters: vec![gewu_core::ColumnFilter {
                column: col.id,
                filter: applied.1.clone().unwrap(),
            }],
            ..Default::default()
        }))
        .unwrap();
    let (mut reopened, _) = open_filter_editor(&cx, filtered, col, applied.1.as_ref());
    reopened.update(|w, _| assert!(w.try_find(("facet", 1usize)).is_some()));
}

#[test]
fn text_draft_survives_switching_to_values_and_back_before_apply() {
    let app = filter_app();
    let snapshot = dataset();
    let column = snapshot.dataset().column_infos()[0].clone();
    let id = column.id;
    let (mut ui, submitted) = open_filter_editor(&app, snapshot, column, None);
    ui.update(|w, cx| w.click("Text", cx));
    settle(&mut ui);
    ui.update(|w, cx| {
        w.click("Match text", cx);
        w.input("keep", cx);
    });
    settle(&mut ui);
    ui.update(|w, cx| w.click("Values", cx));
    settle(&mut ui);
    ui.update(|w, cx| w.click("Text", cx));
    settle(&mut ui);
    ui.update(|w, cx| w.click("apply-filter", cx));
    settle(&mut ui);
    assert_eq!(
        submitted.take(),
        (id, Some(Filter::contains("keep".into(), false, true)))
    );
}

#[test]
fn missing_policy_is_hidden_on_complete_columns_without_a_rule() {
    let snapshot = dataset();
    for (index, mode) in [(1, "Range"), (0, "Text")] {
        let app = filter_app();
        let column = snapshot.dataset().column_infos()[index].clone();
        let (mut ui, _) = open_filter_editor(&app, snapshot.clone(), column, None);
        ui.update(|w, cx| w.click(mode, cx));
        settle(&mut ui);
        ui.update(|w, _| {
            assert!(w.try_find("exclude-missing").is_none());
            assert!(w.try_find("only-missing").is_none());
        });
    }
}

#[test]
fn an_existing_missing_policy_remains_editable_on_a_complete_column() {
    let app = filter_app();
    let complete = dataset();
    let score = complete.dataset().column_infos()[1].clone();
    let filter = Filter::range(Some("2".into()), None, false);
    let filtered = complete
        .applying(Arc::new(gewu_app::TableQuery {
            filters: vec![gewu_core::ColumnFilter {
                column: score.id,
                filter: filter.clone(),
            }],
            ..Default::default()
        }))
        .unwrap();
    let (mut ui, _) = open_filter_editor(&app, filtered, score, Some(&filter));
    ui.update(|w, cx| w.click("Range", cx));
    settle(&mut ui);
    ui.update(|w, _| {
        assert!(w.try_find("exclude-missing").is_some());
        assert!(w.try_find("only-missing").is_some());
    });
}

#[test]
fn nullable_columns_show_a_missing_checkbox_for_values_and_policy_for_text_and_range() {
    let app = filter_app();
    let dir = tempfile::tempdir().unwrap();
    let nullable_path = dir.path().join("nullable.csv");
    std::fs::write(&nullable_path, "label,amount\na,10\n,20\nb,\n").unwrap();
    let nullable = AppliedView::new(Arc::new(Dataset::open(nullable_path).unwrap()));
    let label_col = nullable.dataset().column_infos()[0].clone();
    let amount_col = nullable.dataset().column_infos()[1].clone();
    let (mut ui, _) = open_filter_editor(&app, nullable.clone(), label_col, None);
    ui.update(|w, cx| {
        assert!(w.try_find("include-missing").is_some());
        assert!(
            w.find("value-selection")
                .bounds()
                .contains(&w.find("include-missing").bounds().center())
        );
        w.click("Text", cx);
    });
    settle(&mut ui);
    ui.update(|w, _| {
        assert!(w.try_find("exclude-missing").is_some());
        assert!(w.try_find("only-missing").is_some());
    });

    let (mut range, _) = open_filter_editor(&app, nullable, amount_col, None);
    range.update(|w, cx| w.click("Range", cx));
    settle(&mut range);
    range.update(|w, _| assert!(w.try_find("only-missing").is_some()));
}

#[test]
fn long_equal_previews_search_the_complete_label_and_submit_only_the_exact_selected_value() {
    let app = filter_app();
    let (snapshot, chosen) = long_values();
    assert_eq!(
        value_preview(&chosen).as_ref(),
        format!("x{}…", "界".repeat(31))
    );
    let col = snapshot.dataset().column_infos()[0].clone();
    let facet = snapshot.analyses().filter_choices(col.id).unwrap();
    let choices = facet.values.as_ref().unwrap();
    let target = choices
        .iter()
        .position(|c| c.value.literal() == chosen)
        .unwrap();
    let (mut ui, submitted) = open_filter_editor(&app, snapshot.clone(), col, None);
    let search = ui.update(|w, cx| {
        for (index, choice) in choices.iter().enumerate() {
            let control = w.find(("facet", index));
            let label = control.label().unwrap();
            assert_eq!(label, format!("{}, 1 row", value_preview(&choice.label)));
            assert!(label.len() < 120 && !label.contains(['\r', '\n']));
            assert!(control.bounds().size.height < px(60.));
        }
        w.click("all-values", cx);
        w.find("Search values").bounds().center()
    });
    ui.simulate_click(search, Default::default());
    ui.simulate_input("bÉta[2]");
    settle(&mut ui);
    ui.update(|w, cx| {
        for index in 0..choices.len() {
            assert_eq!(w.try_find(("facet", index)).is_some(), index == target);
        }
        w.click(("facet", target), cx);
        w.click("apply-filter", cx);
    });
    settle(&mut ui);
    assert_eq!(
        submitted.take().1,
        Some(Filter::exact(vec![chosen.clone().into()], false, false))
    );
    for filter in [
        Filter::contains(chosen.clone(), true, false),
        Filter::range(
            Some(chosen.clone().into()),
            Some(chosen.clone().into()),
            false,
        ),
        Filter::exact(vec![chosen.into(), "early\nnewline".into()], true, true),
    ] {
        let description = filter_description(&snapshot.dataset().column_infos()[0], &filter);
        assert!(description.len() < 240 && !description.contains(['\r', '\n']));
        assert!(description.contains('…') && description.contains("missing"));
    }
    ui.update(|w, cx| w.click("reset-filter", cx));
    settle(&mut ui);
    ui.update(|w, _| {
        for i in 0..choices.len() {
            assert!(w.find(("facet", i)).checked().unwrap());
        }
    });
}

#[test]
fn a_search_narrows_select_all_to_the_matching_values() {
    let app = filter_app();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cities.csv");
    std::fs::write(&path, "city,n\nalpha,1\nalpine,2\nbeta,3\n,4\n").unwrap();
    let snapshot = AppliedView::new(Arc::new(Dataset::open(path).unwrap()));
    let col = snapshot.dataset().column_infos()[0].clone();
    let facet = snapshot.analyses().filter_choices(col.id).unwrap();
    let choices = facet.values.as_ref().unwrap();
    let index = |name: &str| {
        choices
            .iter()
            .position(|c| c.value.literal() == name)
            .unwrap()
    };
    let (alpha, alpine) = (index("alpha"), index("alpine"));
    let (mut ui, submitted) = open_filter_editor(&app, snapshot, col, None);
    let state = |w: &gpui_kit::Window| {
        let all = w.find("all-values");
        (
            all.label().unwrap().to_string(),
            all.checked(),
            all.indeterminate(),
        )
    };
    let search = ui.update(|w, _| {
        assert_eq!(state(w), ("Select All".into(), Some(true), Some(false)));
        w.find("Search values").bounds().center()
    });
    ui.simulate_click(search, Default::default());
    ui.simulate_input("ALP");
    settle(&mut ui);
    ui.update(|w, cx| {
        assert_eq!(state(w), ("All Matching".into(), Some(true), Some(false)));
        w.click(("facet", alpha), cx);
        assert_eq!(state(w), ("All Matching".into(), Some(false), Some(true)));
        w.click("all-values", cx);
        assert_eq!(state(w).1, Some(true));
        w.click("all-values", cx);
        assert_eq!(state(w), ("All Matching".into(), Some(false), Some(false)));
        assert_eq!(w.find(("facet", alpine)).checked(), Some(false));
        assert_eq!(w.find("include-missing").checked(), Some(true));
        w.click("apply-filter", cx);
    });
    settle(&mut ui);
    assert_eq!(
        submitted.take().1,
        Some(Filter::exact(
            vec!["alpha".into(), "alpine".into()],
            true,
            true
        ))
    );
    ui.simulate_click(search, Default::default());
    ui.simulate_input("zz");
    settle(&mut ui);
    ui.update(|w, _| assert_eq!(w.find("all-values").disabled(), Some(true)));
}
