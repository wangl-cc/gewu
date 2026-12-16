use arrow::array::Float64Array;

use super::*;

fn summary(values: &[f64]) -> NumericSummary {
    let array = Float64Array::from(values.to_vec());
    RealColumn::new(&array).summarize(&Selection::Range(0..values.len()))
}

#[test]
fn moments_preserve_representable_results_across_float_scales() {
    let large = 2.0f64.powi(1000);
    let ulp = 2.0f64.powi(948);
    let tiny = f64::from_bits(1);
    for (values, mean, deviation) in [
        (vec![1e308, -1e308], 0.0, 1e308 * 2.0f64.sqrt()),
        (vec![1e200, -1e200], 0.0, 1e200 * 2.0f64.sqrt()),
        (vec![0.0, 1e200, -1e200], 0.0, 1e200),
        (
            vec![large, large + 4.0 * ulp],
            large + 2.0 * ulp,
            2.0f64.sqrt() * 2.0 * ulp,
        ),
        (vec![f64::MAX, f64::MAX], f64::MAX, 0.0),
        (vec![tiny, 3.0 * tiny], 2.0 * tiny, tiny),
    ] {
        let result = summary(&values);
        assert_eq!(result.mean, Some(mean), "{values:?}");
        let actual = result.std_dev.unwrap();
        assert!(actual.is_finite(), "{values:?}: {actual}");
        assert!(
            (actual - deviation).abs() <= deviation * 1e-14,
            "{values:?}: {actual} != {deviation}"
        );
    }
}

#[test]
fn integer_moments_preserve_native_differences_and_cancellation() {
    use arrow::array::{Int64Array, UInt64Array};

    for base in [1i64 << 52, i64::MAX - 1, i64::MIN] {
        for values in [[base + 1, base], [base, base + 1]] {
            let array = Int64Array::from(values.to_vec());
            let result = IntegerColumn(&array).summarize(&Selection::Range(0..2));
            assert_eq!(result.std_dev, Some(0.5_f64.sqrt()), "{values:?}");
        }
    }
    let array = UInt64Array::from(vec![u64::MAX - 1, u64::MAX]);
    let result = IntegerColumn(&array).summarize(&Selection::Range(0..2));
    assert_eq!(result.std_dev, Some(0.5_f64.sqrt()));

    let array = Int64Array::from(vec![Some(i64::MAX), None, Some(i64::MIN)]);
    let result = IntegerColumn(&array).summarize(&Selection::Range(0..3));
    assert_eq!(result.mean, Some(-0.5));
}

#[test]
fn moments_preserve_dispersion_between_adjacent_floats() {
    for base in [
        -2.0f64.powi(1000),
        2.0f64.powi(-950),
        1.0,
        2.0f64.powi(1000),
        f64::MAX.next_down(),
    ] {
        let next = base.next_up();
        let gap = next - base;
        for values in [[base, next, next], [next, base, next], [next, next, base]] {
            let result = summary(&values);
            assert_eq!(result.mean, Some(next), "{values:?}");
            let actual = result.std_dev.unwrap();
            let expected = gap / 3.0f64.sqrt();
            assert!(
                (actual - expected).abs() <= expected * 1e-14,
                "{values:?}: {actual:e} != {expected:e}"
            );
        }
    }
    // The last sample changes the power-of-two scale while the mean still
    // lies halfway between the first two representable values.
    let middle = 1.0f64.next_down();
    let result = summary(&[middle.next_down(), middle, 1.0]);
    assert_eq!(result.mean, Some(middle));
    assert_eq!(result.std_dev, Some(1.0 - middle));
}

#[test]
fn moments_keep_nan_exclusion_and_infinity_propagation() {
    let result = summary(&[1.0, f64::NAN, 3.0]);
    assert_eq!((result.nan_count, result.mean), (1, Some(2.0)));
    assert_eq!(result.std_dev, Some(2.0f64.sqrt()));
    let result = summary(&[f64::INFINITY]);
    assert_eq!(
        (result.mean, result.std_dev),
        (Some(f64::INFINITY), Some(0.0))
    );
    let result = summary(&[1.0, f64::INFINITY]);
    assert_eq!(result.mean, Some(f64::INFINITY));
    assert!(result.std_dev.unwrap().is_nan());
    let result = summary(&[f64::INFINITY, 1.0]);
    assert!(result.mean.unwrap().is_nan());
    assert!(result.std_dev.unwrap().is_nan());
}
