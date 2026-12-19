use super::*;

fn facet(values: &[&str]) -> Arc<FilterChoices> {
    Arc::new(FilterChoices {
        values: Some(
            values
                .iter()
                .map(|s| gewu_core::ValueChoice {
                    label: (*s).into(),
                    value: (*s).into(),
                    count: 1,
                })
                .collect(),
        ),
        null_count: 0,
    })
}

#[test]
fn deselect_all_includes_missing_and_retains_distinct_utf8_literals() {
    let mut draft = Draft {
        mode: Mode::Values,
        ..Default::default()
    };
    draft.select_all(false);
    let facet = facet(&["", "é", "e\u{301}"]);
    draft.set_facet(Some(facet.clone()));
    for index in 0..3 {
        draft.toggle(&facet, index);
    }
    let Some(Filter::Condition {
        condition: FilterCondition::Exact { values, exclude },
        include_nulls,
    }) = draft.filter(FilterFields::default(), false)
    else {
        panic!("expected exact condition")
    };
    assert_eq!(
        values.iter().map(ExactValue::literal).collect::<Vec<_>>(),
        ["", "e\u{301}", "é"]
    );
    assert!(!exclude && !include_nulls);
    draft.select_all(true);
    assert_eq!(draft.filter(FilterFields::default(), false), None);
}

#[test]
fn selecting_some_values_leaves_the_others_and_missing_values_as_they_were() {
    let mut draft = Draft::default();
    let facet = facet(&["alpha", "alpine", "beta"]);
    draft.set_facet(Some(facet.clone()));
    draft.select_values(&facet, &[0, 1], false);
    assert_eq!(
        draft.filter(FilterFields::default(), false),
        Some(Filter::exact(
            vec!["alpha".into(), "alpine".into()],
            true,
            true
        ))
    );
    draft.select_all(false);
    draft.select_values(&facet, &[1], true);
    assert_eq!(
        draft.filter(FilterFields::default(), false),
        Some(Filter::exact(vec!["alpine".into()], false, false))
    );
    draft.toggle(&facet, 2);
    draft.select_values(&facet, &[1, 2], false);
    assert_eq!(
        draft.filter(FilterFields::default(), false),
        Some(Filter::exact(Vec::new(), false, false))
    );
}

#[test]
fn editing_text_keeps_the_requested_comparison_and_significant_spaces() {
    let requested = Filter::text("old".into(), TextMatch::Equals, true, false);
    let (draft, mut fields) = Draft::from_filter(Some(&requested));
    assert_eq!(fields.text, "old");
    fields.text = " New ";
    assert_eq!(
        draft.filter(fields, false),
        Some(Filter::text(" New ".into(), TextMatch::Equals, true, false))
    );
}

#[test]
fn switching_modes_submits_only_the_active_fields_and_retains_exact_bounds() {
    let requested = Filter::range(Some("9007199254740993".into()), None, false);
    let (mut draft, mut fields) = Draft::from_filter(Some(&requested));
    draft.mode = Mode::Text;
    fields.text = "town";
    assert_eq!(
        draft.filter(fields, false),
        Some(Filter::contains("town".into(), false, false))
    );
    draft.mode = Mode::Range;
    assert_eq!(draft.filter(fields, false), Some(requested));
}

#[test]
fn missing_controls_on_a_complete_column_follow_the_draft_and_the_applied_filter() {
    use MissingControl::{Checkbox, Hidden, Policy};
    use MissingPolicy::{Exclude, Include, Only};
    use Mode::{Missing, Range, Text, Values};

    // No nulls in the facet. Applied exclusions remain editable even after a reset.
    for (mode, missing, applied, expected) in [
        (Values, Include, None, Hidden),
        (Values, Exclude, None, Hidden),
        (Values, Only, None, Checkbox),
        (Values, Include, Some(Filter::NotNull), Checkbox),
        (Range, Include, None, Hidden),
        (Range, Exclude, None, Policy),
        (Text, Include, Some(Filter::OnlyNulls), Policy),
        (Missing, Include, None, Policy),
    ] {
        let mut draft = Draft {
            mode,
            missing,
            ..Default::default()
        };
        draft.set_facet(Some(facet(&["v"])));
        assert_eq!(
            draft.missing_control(applied.as_ref()),
            expected,
            "{mode:?}, {missing:?}, {applied:?}"
        );
    }
}

#[test]
fn nullable_columns_offer_a_checkbox_in_the_list_and_policy_in_range_mode() {
    let mut draft = Draft::default();
    draft.set_facet(Some(Arc::new(FilterChoices {
        values: Some(vec![]),
        null_count: 1,
    })));
    draft.mode = Mode::Values;
    assert_eq!(draft.missing_control(None), MissingControl::Checkbox);
    draft.mode = Mode::Range;
    assert_eq!(draft.missing_control(None), MissingControl::Policy);
}

#[test]
fn an_exact_filter_without_a_value_list_keeps_the_applied_exclusion_editable() {
    let excluding = Filter::exact(vec!["v".into()], false, false);
    let (mut draft, _) = Draft::from_filter(Some(&excluding));
    draft.set_facet(Some(Arc::new(FilterChoices {
        values: None,
        null_count: 0,
    })));
    draft.missing = MissingPolicy::Include;
    assert_eq!(
        draft.missing_control(Some(&excluding)),
        MissingControl::Policy
    );
    assert_eq!(draft.missing_control(None), MissingControl::Hidden);
}

#[test]
fn choosing_a_value_after_only_missing_keeps_missing_and_the_chosen_value() {
    let (mut draft, fields) = Draft::from_filter(Some(&Filter::OnlyNulls));
    let facet = facet(&["v"]);
    draft.set_facet(Some(facet.clone()));
    draft.toggle(&facet, 0);
    assert_eq!(
        draft.filter(fields, false),
        Some(Filter::exact(vec!["v".into()], false, true))
    );
}

#[test]
fn replacing_the_facet_rebinds_checks_and_preserves_off_list_selections() {
    let applied = Filter::exact(vec!["a".into(), "hidden".into()], false, true);
    let (mut draft, fields) = Draft::from_filter(Some(&applied));
    let first = facet(&["a", "b"]);
    draft.set_facet(Some(first.clone()));
    assert!(draft.value_checked(0));
    assert!(!draft.value_checked(1));

    let reordered = facet(&["b", "a"]);
    draft.set_facet(Some(reordered.clone()));
    draft.toggle(&first, 0);
    draft.select_values(&first, &[0], true);
    assert!(!draft.value_checked(0));
    assert!(draft.value_checked(1));
    assert_eq!(draft.filter(fields, false).as_ref(), Some(&applied));

    draft.toggle(&reordered, 1);
    assert!(!draft.value_checked(1));
    assert_eq!(
        draft.filter(fields, false),
        Some(Filter::exact(vec!["hidden".into()], false, true))
    );
}
