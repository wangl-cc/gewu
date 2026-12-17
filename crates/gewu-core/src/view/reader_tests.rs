use std::sync::Arc;

use arrow::{
    array::{DictionaryArray, Int8Array, StringArray},
    datatypes::Int8Type,
};

use super::*;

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
