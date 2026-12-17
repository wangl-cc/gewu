use std::sync::Arc;

use arrow::array::{ArrayRef, Int32Array, ListBuilder, StringArray, StringBuilder};

use super::*;
use crate::ColumnSort;

#[test]
fn dictionary_empty_text_and_logical_nulls_stay_distinct() {
    use arrow::{
        array::{DictionaryArray, Int8Array},
        datatypes::Int8Type,
    };

    use crate::Filter;

    let values = Arc::new(StringArray::from(vec![Some(""), None, Some("x")]));
    let keys = Int8Array::from(vec![Some(2), None, Some(0), Some(1)]);
    let dictionary = DictionaryArray::<Int8Type>::try_new(keys, values).unwrap();
    let dataset = crate::dataset::fixture::from_columns(vec![("value", Arc::new(dictionary))]);
    let view = dataset.unfiltered().unsorted();
    let id = ColumnId::from_raw(0);
    let segment = view.format_column(id, crate::ViewRow(0), 4).unwrap();
    for (row, expected) in [Some("x"), None, Some(""), None].into_iter().enumerate() {
        assert_eq!(segment.cell(row as u32), expected);
        let expected_filter = expected.map_or(Filter::OnlyNulls, |value| {
            Filter::exact(vec![value.to_owned()], false, false)
        });
        assert_eq!(
            view.exact_filter_for_cell(id, crate::ViewRow(row as u64))
                .unwrap()
                .unwrap()
                .filter,
            expected_filter
        );
    }
}

#[test]
fn segments_keep_byte_offsets_nulls_and_display_order() {
    let strings = StringArray::from(vec![
        Some("é"),
        None,
        Some(""),
        Some("界🦀"),
        None,
        Some("five"),
        None,
        Some(""),
        None,
        Some("nine"),
    ]);
    let numbers = Int32Array::from_iter_values(0..10);
    let dataset = crate::dataset::fixture::from_columns(vec![
        ("text", Arc::new(strings)),
        ("number", Arc::new(numbers)),
    ]);
    let text = ColumnId::from_raw(0);
    let number = ColumnId::from_raw(1);
    let in_file_order = dataset.unfiltered().unsorted();
    assert_eq!(
        in_file_order
            .source_rows(crate::ViewRow(1), 2)
            .collect::<Vec<_>>(),
        [SourceRow(1), SourceRow(2)]
    );
    assert_eq!(
        in_file_order.source_rows(crate::ViewRow(u64::MAX), 1).len(),
        0
    );
    let ordered = dataset
        .unfiltered()
        .sort(&[ColumnSort {
            column: number,
            descending: true,
        }])
        .unwrap();
    assert_eq!(
        ordered
            .source_rows(crate::ViewRow(1), 64)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [8, 7, 6, 5, 4, 3, 2, 1, 0]
    );
    assert_eq!(
        ordered
            .source_rows(crate::ViewRow(8), u32::MAX)
            .collect::<Vec<_>>(),
        [SourceRow(1), SourceRow(0)]
    );
    assert_eq!(
        ordered
            .format_column(number, crate::ViewRow(1), 1)
            .unwrap()
            .cell(0),
        Some("8")
    );
    let segment = ordered.format_column(text, crate::ViewRow(1), 64).unwrap();
    assert_eq!(segment.row_count(), 9, "clipped to the available rows");
    assert_eq!(segment.cell(9), None);
    let actual: Vec<_> = (0..segment.row_count())
        .map(|row| segment.cell(row))
        .collect();
    assert_eq!(actual, [
        None,
        Some(""),
        None,
        Some("five"),
        None,
        Some("界🦀"),
        Some(""),
        None,
        Some("é")
    ]);
}

#[test]
fn nested_values_format_as_their_display_text() {
    let mut tags = ListBuilder::new(StringBuilder::new());
    tags.values().append_value("雪");
    tags.values().append_null();
    tags.append(true);
    tags.append(false);
    tags.append(true);
    let tags: ArrayRef = Arc::new(tags.finish());
    let dataset = crate::dataset::fixture::from_columns(vec![("tags", tags)]);
    let segment = dataset
        .unfiltered()
        .unsorted()
        .format_column(ColumnId::from_raw(0), crate::ViewRow(0), 64)
        .unwrap();
    let actual: Vec<_> = (0..segment.row_count())
        .map(|row| segment.cell(row))
        .collect();
    assert_eq!(actual, [Some("[雪, ]"), None, Some("[]")]);
    let preview = dataset
        .unfiltered()
        .unsorted()
        .preview_column(ColumnId::from_raw(0), ViewRow(0), 3, 2)
        .unwrap();
    assert_eq!(preview.cell(0), Some("["));
    assert!(preview.is_truncated(0));
    assert_eq!(preview.cell(1), None);
    assert!(!preview.is_truncated(1));
    assert_eq!(preview.cell(2), Some("[]"));
    assert!(!preview.is_truncated(2));
}

#[test]
fn dictionary_previews_bound_each_value_without_losing_the_complete_source() {
    use arrow::{
        array::{DictionaryArray, Int8Array},
        datatypes::Int8Type,
    };
    let value = "🦀".repeat(256 * 1024);
    let values = Arc::new(StringArray::from(vec![value.as_str()]));
    let dictionary =
        DictionaryArray::<Int8Type>::try_new(Int8Array::from(vec![0; 64]), values).unwrap();
    let dataset = crate::dataset::fixture::from_columns(vec![("large", Arc::new(dictionary))]);
    let view = dataset.unfiltered().unsorted();
    let id = ColumnId::from_raw(0);
    for limit in [0, 3, 1024, 1025] {
        let segment = view.preview_column(id, ViewRow(0), 64, limit).unwrap();
        let prefix = &value[..value.floor_char_boundary(limit)];
        assert_eq!(segment.text_bytes(), prefix.len() * 64);
        for row in 0..64 {
            assert_eq!(segment.cell(row), Some(prefix));
            assert!(segment.is_truncated(row));
        }
    }
    let complete = view.format_column(id, ViewRow(63), 1).unwrap();
    assert!(!complete.is_truncated(0));
    assert_eq!(complete.cell(0), Some(value.as_str()));
}
