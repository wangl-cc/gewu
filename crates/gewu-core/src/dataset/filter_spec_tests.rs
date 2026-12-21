use std::sync::Arc;

use arrow::array::{
    Decimal128Array, Float64Array, Int32Array, StringArray, TimestampNanosecondArray, UInt64Array,
};

use crate::{AxisScale, ColumnFilter, ColumnId, Error, Filter, dataset::fixture::from_columns};

#[test]
fn capabilities_are_static_and_choices_follow_the_other_filters() {
    let doc = from_columns(vec![
        (
            "category",
            Arc::new(Int32Array::from_iter_values((0..600).map(|i| i % 3))),
        ),
        ("id", Arc::new(Int32Array::from_iter_values(0..600))),
        (
            "text",
            Arc::new(StringArray::from_iter_values(
                (0..600).map(|i| format!("value-{i}")),
            )),
        ),
    ]);
    let (c0, c1) = (ColumnId::from_raw(0), ColumnId::from_raw(1));
    let original = doc.unfiltered().filter_choices(c0).unwrap().values.unwrap();
    assert_eq!(original.iter().map(|v| v.count).collect::<Vec<_>>(), [
        200, 200, 200
    ]);
    assert!(
        doc.unfiltered()
            .filter_choices(c1)
            .unwrap()
            .values
            .is_none()
    );
    assert!(doc.column_infos()[1].capabilities.range);
    assert!(doc.column_infos()[1].capabilities.exact);
    assert!(doc.column_infos()[2].capabilities.text_match);
    assert!(doc.column_infos()[2].capabilities.exact);
    let values = doc
        .filter(&[ColumnFilter {
            column: c1,
            filter: Filter::range(None, Some("0".into()), false),
        }])
        .unwrap()
        .filter_choices(c0)
        .unwrap()
        .values
        .unwrap();
    assert_eq!(values.iter().map(|v| v.count).collect::<Vec<_>>(), [1]);
    assert_eq!(values.iter().map(|v| &v.value).collect::<Vec<_>>(), vec![
        &original[0].value
    ]);
    let chosen = doc
        .filter(&[ColumnFilter {
            column: c0,
            filter: Filter::exact(vec![values[0].value.clone()], false, false),
        }])
        .unwrap();
    assert_eq!(chosen.row_count(), 200);
    assert_eq!(
        chosen.filter_choices(c0).unwrap().values.unwrap(),
        original,
        "a column's own filter does not narrow its choices"
    );
}

#[test]
fn provided_bin_bounds_round_trip_above_double_integer_precision() {
    let base = u64::MAX - 599;
    let doc = from_columns(vec![(
        "id",
        Arc::new(UInt64Array::from_iter_values(base..=u64::MAX)),
    )]);
    let c0 = ColumnId::from_raw(0);
    let distribution = doc
        .unfiltered()
        .filter_distribution(c0, 60, AxisScale::Linear)
        .unwrap()
        .unwrap();
    for (bin, bounds) in distribution.ranges.iter().enumerate() {
        let view = doc
            .filter(&[ColumnFilter {
                column: c0,
                filter: Filter::range(
                    bounds.min.clone().map(Into::into),
                    bounds.max.clone().map(Into::into),
                    false,
                ),
            }])
            .unwrap();
        assert_eq!(view.row_count(), distribution.histogram.counts[bin]);
    }
}

#[test]
fn invalid_text_leaves_the_applied_view_intact() {
    let doc = from_columns(vec![("id", Arc::new(Int32Array::from(vec![1, 2, 3])))]);
    let c0 = ColumnId::from_raw(0);
    let before = doc.unfiltered().unsorted();
    assert!(matches!(
        doc.filter(&[ColumnFilter {
            column: c0,
            filter: Filter::range(Some("invalid".into()), None, false),
        }]),
        Err(Error::Filter(crate::FilterError::Bound(
            crate::BoundError::InvalidValue { .. }
        )))
    ));
    let mut reader = before.reader(c0).unwrap();
    assert_eq!(before.row_count(), 3);
    for (row, expected) in ["1", "2", "3"].into_iter().enumerate() {
        assert_eq!(
            reader.text(crate::ViewRow(row as u64)).unwrap(),
            Some(expected)
        );
    }
}

#[test]
fn float_choices_group_signed_zero_and_nan_payloads_with_nulls_separate() {
    let doc = from_columns(vec![(
        "score",
        Arc::new(Float64Array::from(vec![
            Some(-0.0),
            Some(0.0),
            Some(f64::NAN),
            Some(f64::from_bits(0x7ff8_1000_0000_0000)),
            Some(1.0),
            None,
        ])),
    )]);
    let c0 = ColumnId::from_raw(0);
    let choices = doc.unfiltered().filter_choices(c0).unwrap();
    assert_eq!(choices.null_count, 1);
    let values = choices.values.unwrap();
    assert_eq!(values.iter().map(|v| v.count).collect::<Vec<_>>(), [
        2, 1, 2
    ]);
    for value in values {
        assert_eq!(
            doc.filter(&[ColumnFilter {
                column: c0,
                filter: Filter::exact(vec![value.value], false, false),
            }])
            .unwrap()
            .row_count(),
            value.count
        );
    }
}

#[test]
fn bounded_choices_and_empty_columns_have_explicit_results() {
    let c0 = ColumnId::from_raw(0);
    for (count, bounded) in [(255, true), (256, false)] {
        let doc = from_columns(vec![(
            "value",
            Arc::new(Int32Array::from_iter((0..count).map(Some).chain([None]))),
        )]);
        let choices = doc.unfiltered().filter_choices(c0).unwrap();
        assert_eq!(choices.null_count, 1);
        assert_eq!(choices.values.is_some(), bounded);
    }
    let doc = from_columns(vec![(
        "value",
        Arc::new(Int32Array::from(Vec::<i32>::new())),
    )]);
    assert!(
        doc.unfiltered()
            .filter_choices(c0)
            .unwrap()
            .values
            .unwrap()
            .is_empty()
    );
}

#[test]
fn high_cardinality_exact_text_filters_do_not_require_a_value_index() {
    let doc = from_columns(vec![(
        "text",
        Arc::new(StringArray::from_iter_values(
            (0..100_001).map(|i| format!("value-{i:06}")),
        )),
    )]);
    let c0 = ColumnId::from_raw(0);
    assert!(
        doc.unfiltered()
            .filter_choices(c0)
            .unwrap()
            .values
            .is_none()
    );
    let view = doc
        .filter(&[ColumnFilter {
            column: c0,
            filter: Filter::exact(vec!["value-100000".into()], false, false),
        }])
        .unwrap()
        .unsorted();
    assert_eq!(
        view.source_rows(crate::ViewRow(0), 10)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [100_000]
    );
}

#[test]
fn exact_values_and_captured_facets_keep_byte_and_null_semantics() {
    let doc = from_columns(vec![
        (
            "text",
            Arc::new(StringArray::from(vec![
                None,
                Some(""),
                Some("cat"),
                Some("Cat"),
                Some("cat"),
            ])),
        ),
        ("group", Arc::new(Int32Array::from(vec![1, 1, 1, 1, 2]))),
    ]);
    let (c0, c1) = (ColumnId::from_raw(0), ColumnId::from_raw(1));
    let filtered = doc
        .filter(&[
            ColumnFilter {
                column: c0,
                filter: Filter::exact(vec!["Cat".into()], false, false),
            },
            doc.unfiltered()
                .unsorted()
                .exact_filter_for_cell(c1, crate::ViewRow(0))
                .unwrap()
                .unwrap(),
        ])
        .unwrap();
    let choices = filtered.filter_choices(c0).unwrap();
    assert_eq!(
        choices
            .values
            .unwrap()
            .iter()
            .map(|v| (v.label.as_ref(), v.count))
            .collect::<Vec<_>>(),
        [("", 1), ("Cat", 1), ("cat", 1)],
        "choices respect only the other columns' filters"
    );
    assert_eq!(filtered.filter_choices(c0).unwrap().null_count, 1);
    for (values, exclude, include_nulls, expected) in [
        (vec!["cat".into()], false, true, vec![0, 2, 4]),
        (vec!["cat".into()], true, false, vec![1, 3]),
        (vec![], false, false, vec![]),
        (vec![], false, true, vec![0]),
        (vec![], true, false, vec![1, 2, 3, 4]),
        (vec![], true, true, vec![0, 1, 2, 3, 4]),
    ] {
        let view = doc
            .filter(&[ColumnFilter {
                column: c0,
                filter: Filter::exact(values, exclude, include_nulls),
            }])
            .unwrap()
            .unsorted();
        assert_eq!(
            view.source_rows(crate::ViewRow(0), 10)
                .map(|r| r.0)
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn candidate_values_round_trip_large_integers_decimals_and_zoned_timestamps() {
    let doc = from_columns(vec![
        (
            "id",
            Arc::new(UInt64Array::from(vec![u64::MAX - 1, u64::MAX])),
        ),
        (
            "decimal",
            Arc::new(
                Decimal128Array::from(vec![123456789012345678901_i128, 123456789012345678902])
                    .with_precision_and_scale(30, 12)
                    .unwrap(),
            ),
        ),
        (
            "time",
            Arc::new(
                TimestampNanosecondArray::from(vec![1735689600000000001_i64, 1735689600000000002])
                    .with_timezone("Europe/London"),
            ),
        ),
    ]);
    for col_idx in 0..3 {
        let column = ColumnId::from_raw(col_idx);
        for (row, value) in doc
            .unfiltered()
            .filter_choices(column)
            .unwrap()
            .values
            .unwrap()
            .iter()
            .enumerate()
        {
            let view = doc
                .filter(&[ColumnFilter {
                    column,
                    filter: Filter::exact(vec![value.value.clone()], false, false),
                }])
                .unwrap()
                .unsorted();
            assert_eq!(
                view.source_rows(crate::ViewRow(0), 10)
                    .map(|r| r.0)
                    .collect::<Vec<_>>(),
                [row as u64]
            );
        }
    }
}

#[test]
fn exact_selection_keeps_null_policy_without_a_bounded_dictionary() {
    let array: arrow::array::ArrayRef =
        Arc::new(Int32Array::from_iter((0..300).map(Some).chain([None])));
    let selected = [1, 299].map(|row| crate::ExactValue::at(&array, row).unwrap());
    let doc = from_columns(vec![("value", array)]);
    let c0 = ColumnId::from_raw(0);
    assert!(
        doc.unfiltered()
            .filter_choices(c0)
            .unwrap()
            .values
            .is_none()
    );
    for (exclude, include_nulls, count) in [
        (false, false, 2),
        (false, true, 3),
        (true, false, 298),
        (true, true, 299),
    ] {
        let view = doc
            .filter(&[ColumnFilter {
                column: c0,
                filter: Filter::exact(selected.to_vec(), exclude, include_nulls),
            }])
            .unwrap();
        assert_eq!(view.row_count(), count);
    }
}
