use std::sync::Arc;

use arrow::{
    array::{Int32Array, StringArray, StructArray, new_null_array},
    datatypes::{Field, Fields},
};

use super::*;

#[test]
fn unsearchable_children_produce_no_predicate() {
    let field = Arc::new(Field::new("item", DataType::Binary, true));
    for data_type in [
        DataType::List(field.clone()),
        DataType::Struct(Fields::from(vec![field])),
        DataType::Dictionary(Box::new(DataType::Int8), Box::new(DataType::Binary)),
    ] {
        let array = new_null_array(&data_type, 2);
        assert!(
            compile(&array, &TextSearch::new("needle").unwrap())
                .unwrap()
                .is_none(),
            "{data_type}"
        );
    }
}

#[test]
fn nested_find_parses_each_child_and_skips_inapplicable_text() {
    let array: ArrayRef = Arc::new(StructArray::from(vec![
        (
            Arc::new(Field::new("number", DataType::Int32, false)),
            Arc::new(Int32Array::from(vec![42, 7, 8])) as ArrayRef,
        ),
        (
            Arc::new(Field::new("text", DataType::Utf8, false)),
            Arc::new(StringArray::from(vec!["other", "42", "needle"])) as ArrayRef,
        ),
        (
            Arc::new(Field::new("binary", DataType::Binary, true)),
            new_null_array(&DataType::Binary, 3),
        ),
    ]));
    for (query, expected) in [
        ("42", [true, true, false]),
        ("needle", [false, false, true]),
    ] {
        let search = TextSearch::new(query).unwrap();
        let predicate = compile(&array, &search).unwrap().unwrap();
        let mut matches = [false; 3];
        predicate.evaluate(0..3, &mut matches);
        assert_eq!(matches, expected);
    }
}
