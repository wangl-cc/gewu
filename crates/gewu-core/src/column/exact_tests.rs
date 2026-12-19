use std::sync::Arc;

use arrow::array::*;

use super::*;
use crate::{Filter, column::Column};

#[test]
fn native_selections_and_their_literals_distinguish_adjacent_values() {
    let arrays: Vec<ArrayRef> = vec![
        Arc::new(Float16Array::from(vec![
            half::f16::ONE,
            half::f16::ONE + half::f16::EPSILON,
        ])),
        Arc::new(Float32Array::from(vec![0.1_f32, 0.1_f32.next_up()])),
        Arc::new(Float64Array::from(vec![
            f64::MIN_POSITIVE,
            f64::MIN_POSITIVE.next_up(),
        ])),
        Arc::new(
            Decimal32Array::from(vec![-101, -100])
                .with_precision_and_scale(9, 2)
                .unwrap(),
        ),
        Arc::new(
            Decimal64Array::from(vec![9_007_199_254_740_992, 9_007_199_254_740_993])
                .with_precision_and_scale(18, 4)
                .unwrap(),
        ),
        Arc::new(
            Decimal256Array::from(vec![
                i256::MAX / i256::from(100),
                i256::MAX / i256::from(100) - i256::ONE,
            ])
            .with_precision_and_scale(76, 28)
            .unwrap(),
        ),
        Arc::new(Date64Array::from(vec![1_i64, 2])),
        Arc::new(Time64NanosecondArray::from(vec![1_i64, 2])),
        Arc::new(DurationSecondArray::from(vec![-1, 0])),
        Arc::new(DurationMillisecondArray::from(vec![999, 1000])),
        Arc::new(DurationMicrosecondArray::from(vec![1000, 1001])),
        Arc::new(DurationNanosecondArray::from(vec![
            9_007_199_254_740_992_i64,
            9_007_199_254_740_993,
        ])),
        Arc::new(BooleanArray::from(vec![false, true])),
        Arc::new(StringArray::from(vec!["é", "e\u{301}"])),
        Arc::new(LargeStringArray::from(vec!["text", "text "])),
    ];
    for array in arrays {
        let column = Column::new("value", array.clone()).unwrap();
        for row in 0..2 {
            let selected = ExactValue::at(&array, row).unwrap();
            let literal = ExactValue::from(selected.literal().into_owned());
            for value in [selected, literal] {
                let filter = Filter::exact(vec![value], false, false);
                let mut matched = [false; 2];
                column
                    .compile_filter(&filter)
                    .unwrap()
                    .evaluate(0..2, &mut matched);
                assert_eq!(matched, [row == 0, row == 1], "{:?}", array.data_type());
            }
        }
    }
}
