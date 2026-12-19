use std::sync::Arc;

use arrow::{
    array::{
        ArrayRef, DictionaryArray, Int8Array, Int32Array, LargeStringArray, ListBuilder,
        StringArray, StringBuilder, StringViewArray,
    },
    datatypes::Int8Type,
};

use super::*;
use crate::{ColumnSort, SourceRow};

#[test]
fn dictionary_reads_borrow_the_original_utf8_and_distinguish_missing_rows() {
    let values = Arc::new(StringArray::from(vec![Some("猫🦀"), None, Some("")]));
    let dict = DictionaryArray::<Int8Type>::try_new(
        Int8Array::from(vec![Some(0), Some(1), Some(2), None, Some(0)]),
        values.clone(),
    )
    .unwrap();
    let data = crate::dataset::fixture::from_columns(vec![("item", Arc::new(dict))]);
    let view = data.unfiltered().unsorted();
    let mut reader = view.reader(data.column_id("item").unwrap()).unwrap();
    for row in [0, 4] {
        let prefix = reader.preview(ViewRow(row), 4).unwrap();
        assert_eq!(prefix.text, Some("猫"));
        assert!(prefix.truncated);
        assert_eq!(prefix.text.unwrap().as_ptr(), values.value(0).as_ptr());
    }
    assert_eq!(reader.text(ViewRow(1)).unwrap(), None);
    assert_eq!(reader.text(ViewRow(2)).unwrap(), Some(""));
    assert_eq!(reader.text(ViewRow(3)).unwrap(), None);
    assert!(matches!(
        reader.text(ViewRow(u64::MAX)),
        Err(crate::Error::Column(ColumnError::RowOutOfBounds { .. }))
    ));
}

#[test]
fn dictionary_empty_text_and_logical_nulls_stay_distinct() {
    use crate::Filter;

    let values = Arc::new(StringViewArray::from(vec![Some(""), None, Some("x")]));
    let keys = Int8Array::from(vec![Some(2), None, Some(0), Some(1)]);
    let dictionary = DictionaryArray::<Int8Type>::try_new(keys, values).unwrap();
    let dataset = crate::dataset::fixture::from_columns(vec![("value", Arc::new(dictionary))]);
    let view = dataset.unfiltered().unsorted();
    let id = ColumnId::from_raw(0);
    let mut reader = view.reader(id).unwrap();
    for (row, expected) in [Some("x"), None, Some(""), None].into_iter().enumerate() {
        assert_eq!(reader.text(ViewRow(row as u64)).unwrap(), expected);
        let expected_filter = expected.map_or(Filter::OnlyNulls, |value| {
            Filter::exact(vec![value.into()], false, false)
        });
        assert_eq!(
            view.exact_filter_for_cell(id, ViewRow(row as u64))
                .unwrap()
                .unwrap()
                .filter,
            expected_filter
        );
    }
}

#[test]
fn reads_follow_display_order_and_source_ranges_clip_to_the_view() {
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
        in_file_order.source_rows(ViewRow(1), 2).collect::<Vec<_>>(),
        [SourceRow(1), SourceRow(2)]
    );
    assert_eq!(in_file_order.source_rows(ViewRow(u64::MAX), 1).len(), 0);
    let ordered = dataset
        .unfiltered()
        .sort(&[ColumnSort {
            column: number,
            descending: true,
        }])
        .unwrap();
    assert_eq!(
        ordered
            .source_rows(ViewRow(1), 64)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [8, 7, 6, 5, 4, 3, 2, 1, 0]
    );
    assert_eq!(
        ordered
            .source_rows(ViewRow(8), u32::MAX)
            .collect::<Vec<_>>(),
        [SourceRow(1), SourceRow(0)]
    );
    assert_eq!(
        ordered.reader(number).unwrap().text(ViewRow(1)).unwrap(),
        Some("8")
    );
    let mut reader = ordered.reader(text).unwrap();
    let expected = [
        None,
        Some(""),
        None,
        Some("five"),
        None,
        Some("界🦀"),
        Some(""),
        None,
        Some("é"),
    ];
    for (row, value) in (1..ordered.row_count()).zip(expected) {
        assert_eq!(reader.text(ViewRow(row)).unwrap(), value);
    }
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
    let view = dataset.unfiltered().unsorted();
    let mut reader = view.reader(ColumnId::from_raw(0)).unwrap();
    for (row, full, prefix, truncated) in [
        (0, Some("[雪, ]"), Some("["), true),
        (1, None, None, false),
        (2, Some("[]"), Some("[]"), false),
    ] {
        assert_eq!(reader.text(ViewRow(row)).unwrap(), full);
        assert_eq!(reader.preview(ViewRow(row), 2).unwrap(), Preview {
            text: prefix,
            truncated
        });
    }
}

#[test]
fn dictionary_previews_bound_each_value_without_losing_the_complete_source() {
    let value = "🦀".repeat(256 * 1024);
    let values = Arc::new(LargeStringArray::from(vec![value.as_str()]));
    let dictionary =
        DictionaryArray::<Int8Type>::try_new(Int8Array::from(vec![0; 64]), values).unwrap();
    let dataset = crate::dataset::fixture::from_columns(vec![("large", Arc::new(dictionary))]);
    let view = dataset.unfiltered().unsorted();
    let id = ColumnId::from_raw(0);
    let mut reader = view.reader(id).unwrap();
    for limit in [0, 3, 1024, 1025] {
        let prefix = &value[..value.floor_char_boundary(limit)];
        for row in 0..64 {
            let preview = reader.preview(ViewRow(row), limit).unwrap();
            assert_eq!(preview.text, Some(prefix));
            assert!(preview.truncated);
        }
    }
    assert_eq!(reader.text(ViewRow(63)).unwrap(), Some(value.as_str()));
}
