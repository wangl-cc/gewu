use std::sync::Arc;

use arrow::{
    array::{ArrayRef, DictionaryArray, Int8Array, Int64Array, NullArray, StringArray},
    datatypes::Int8Type,
};

use super::*;

#[test]
fn cell_filter_and_checklist_share_one_literal_for_both_signs_of_zero() {
    use arrow::array::{Float16Array, Float32Array, Float64Array};
    use half::f16;

    let arrays: [ArrayRef; 3] = [
        Arc::new(Float16Array::from(vec![f16::NEG_ZERO, f16::ZERO])),
        Arc::new(Float32Array::from(vec![-0.0, 0.0])),
        Arc::new(Float64Array::from(vec![-0.0, 0.0])),
    ];
    for values in arrays {
        let dataset = crate::dataset::fixture::from_columns(vec![("x", values)]);
        let id = dataset.column_id("x").unwrap();
        let view = dataset.unfiltered();
        let choices = view.filter_choices(id).unwrap().values.unwrap();
        assert_eq!(choices.len(), 1);
        let expected = Filter::exact(vec![choices[0].value.clone()], false, false);
        let ordered = view.unsorted();
        for row in 0..2 {
            let selected = ordered
                .exact_filter_for_cell(id, crate::ViewRow(row))
                .unwrap()
                .unwrap();
            assert_eq!(selected.filter, expected);
        }
    }
}

#[test]
fn cell_filter_uses_display_order_and_lossless_temporal_values() {
    use arrow::array::TimestampNanosecondArray;

    use crate::ColumnSort;

    let times: ArrayRef = Arc::new(TimestampNanosecondArray::from(vec![
        Some(123_456_789),
        None,
        Some(123_456_788),
    ]));
    let order: ArrayRef = Arc::new(Int64Array::from(vec![2, 1, 3]));
    let dataset = crate::dataset::fixture::from_columns(vec![("time", times), ("order", order)]);
    let time = dataset.column_id("time").unwrap();
    let sorted = dataset
        .unfiltered()
        .sort(&[ColumnSort {
            column: dataset.column_id("order").unwrap(),
            descending: true,
        }])
        .unwrap();
    for (display_row, source_row) in [(0, 2), (1, 0), (2, 1)] {
        let filter = sorted
            .exact_filter_for_cell(time, crate::ViewRow(display_row))
            .unwrap()
            .unwrap();
        let selected = dataset.filter(&[filter]).unwrap().unsorted();
        assert_eq!(
            selected
                .source_rows(crate::ViewRow(0), 10)
                .map(|r| r.0)
                .collect::<Vec<_>>(),
            [source_row]
        );
    }
    assert!(
        sorted
            .exact_filter_for_cell(time, crate::ViewRow(3))
            .unwrap()
            .is_none()
    );
}

#[test]
fn tally_uses_selected_rows_and_cached_full_counts() {
    let array: ArrayRef = Arc::new(StringArray::from(vec![
        Some("b"),
        Some("a"),
        None,
        Some("b"),
    ]));
    let dictionary = Dictionary::build(&array).unwrap().unwrap();
    let code_b = dictionary.code_at(0);
    let code_a = dictionary.code_at(1);
    let mask = BooleanBuffer::from(vec![true, false, false, true]);
    let tally = tally_candidates(&dictionary, Some(&mask));
    assert_eq!(tally.null_count, 0);
    assert_eq!(tally.counts[code_a as usize], 0);
    assert_eq!(tally.counts[code_b as usize], 2);

    let all = tally_candidates(&dictionary, None);
    assert_eq!(all.null_count, 1);
    assert_eq!(all.counts[code_a as usize], 1);
    assert_eq!(all.counts[code_b as usize], 2);
}

#[test]
fn tally_handles_empty_and_all_null_columns() {
    let empty: ArrayRef = Arc::new(Int64Array::from(Vec::<i64>::new()));
    let dictionary = Dictionary::build(&empty).unwrap().unwrap();
    let tally = tally_candidates(&dictionary, None);
    assert_eq!(tally.null_count, 0);
    assert!(tally.counts.is_empty());

    let nulls: ArrayRef = Arc::new(Int64Array::from(vec![None, None]));
    let dictionary = Dictionary::build(&nulls).unwrap().unwrap();
    let tally = tally_candidates(&dictionary, None);
    assert_eq!(tally.null_count, 2);
    assert!(tally.counts.is_empty());

    let nulls: ArrayRef = Arc::new(NullArray::new(3));
    let dictionary = Dictionary::build(&nulls).unwrap().unwrap();
    let tally = tally_candidates(&dictionary, None);
    assert_eq!(tally.null_count, 3);
    assert!(tally.counts.is_empty());
}

#[test]
fn native_and_plain_dictionary_tallies_match() {
    let plain_array: ArrayRef = Arc::new(StringArray::from(vec![
        Some("b"),
        None,
        Some("a"),
        Some("b"),
        Some("a"),
    ]));
    let keys = Int8Array::from(vec![Some(0), None, Some(1), Some(0), Some(1)]);
    let values = StringArray::from(vec![Some("b"), Some("a")]);
    let native_array: ArrayRef =
        Arc::new(DictionaryArray::<Int8Type>::try_new(keys, Arc::new(values)).unwrap());
    let plain = Dictionary::build(&plain_array).unwrap().unwrap();
    let native = Dictionary::build(&native_array).unwrap().unwrap();
    let plain_tally = tally_candidates(&plain, None);
    let native_tally = tally_candidates(&native, None);
    assert_eq!(plain_tally, native_tally);
}

#[test]
fn native_cell_choice_and_brushed_edge_cannot_be_reinterpreted_at_another_scale() {
    use arrow::array::Decimal128Array;

    use crate::{AxisScale, Error, RangeInput, ViewRow};

    let decimal = |scale| -> ArrayRef {
        Arc::new(
            Decimal128Array::from(vec![10, 20, 30])
                .with_precision_and_scale(8, scale)
                .unwrap(),
        )
    };
    let dataset =
        crate::dataset::fixture::from_columns(vec![("first", decimal(1)), ("other", decimal(2))]);
    let first = dataset.column_id("first").unwrap();
    let other = dataset.column_id("other").unwrap();
    let rows = dataset.unfiltered();
    let cell = rows
        .unsorted()
        .exact_filter_for_cell(first, ViewRow(1))
        .unwrap()
        .unwrap();
    let choices = rows.filter_choices(first).unwrap().values.unwrap();
    let exact = Filter::exact(vec![choices[1].value.clone()], false, false);
    assert_eq!(cell.filter, exact);
    let bins = rows
        .filter_distribution(first, 3, AxisScale::Linear)
        .unwrap()
        .unwrap();
    let min: RangeInput = bins.ranges[1].min.clone().unwrap().into();
    // Copying the editor text intentionally submits a literal in the destination type.
    let manual = Filter::range(Some(min.text().into()), None, false);
    let brushed = Filter::range(Some(min), None, false);
    assert_ne!(manual, brushed);
    assert_eq!(
        dataset
            .filter(&[ColumnFilter {
                column: other,
                filter: manual
            }])
            .unwrap()
            .row_count(),
        0
    );
    for filter in [exact, brushed] {
        assert!(matches!(
            dataset.filter(&[ColumnFilter {
                column: other,
                filter
            }]),
            Err(Error::Filter(FilterError::ValueTypeMismatch { .. }))
        ));
    }
}

#[test]
fn exact_nan_selection_uses_dictionary_identity_and_matches_all_payloads() {
    use arrow::array::Float64Array;

    use crate::ViewRow;

    let values = Float64Array::from(vec![
        f64::NAN,
        f64::from_bits(0x7ff8_0000_0000_0001),
        f64::INFINITY,
    ]);
    let dataset = crate::dataset::fixture::from_columns(vec![("x", Arc::new(values))]);
    let id = dataset.column_id("x").unwrap();
    let rows = dataset.unfiltered();
    let choices = rows.filter_choices(id).unwrap().values.unwrap();
    let nan = choices.iter().find(|choice| choice.count == 2).unwrap();
    let expected = Filter::exact(vec![nan.value.clone()], false, false);
    for row in [0, 1] {
        let cell = rows
            .unsorted()
            .exact_filter_for_cell(id, ViewRow(row))
            .unwrap()
            .unwrap();
        assert_eq!(cell.filter, expected);
        assert_eq!(dataset.filter(&[cell]).unwrap().row_count(), 2);
    }
}
