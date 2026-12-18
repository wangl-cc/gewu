//! Integer queries and prepared endpoints over native integer arrays.

use arrow::array::{ArrayRef, downcast_integer_array};

use super::decimal::{Endpoint, Literal, native_range};
use crate::execution::predicate::Predicate;

pub(super) fn search<'a>(array: &'a ArrayRef, text: &str) -> Option<Predicate<'a>> {
    let value = Literal::parse_integer(text)?.coefficient(0, true);
    Some(bind(array, value, value))
}

pub(in crate::column) fn bind(array: &ArrayRef, lo: Endpoint, hi: Endpoint) -> Predicate<'_> {
    downcast_integer_array!(array => native_range(array, lo, hi), _ => unreachable!("integer dispatch"))
}
