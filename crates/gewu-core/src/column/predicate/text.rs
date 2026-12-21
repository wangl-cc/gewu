//! Text predicates compile their pattern once and scan only execution batches.

use std::sync::Arc;

use arrow::{
    array::{Array, ArrayAccessor, ArrayRef, AsArray},
    datatypes::DataType,
};
use rapidhash::RapidHashSet;

use crate::{
    FilterError, FilterKind, TextMatch, TextSearch,
    execution::predicate::{Predicate, collect_bits},
};

/// Non-null membership over plain strings. Dictionary columns are matched per
/// distinct value by the column compiler, which also owns exclusion and null policy.
pub(super) fn selected_values<'a>(
    array: &'a ArrayRef,
    values: &[crate::ExactValue],
) -> Result<Predicate<'a>, FilterError> {
    let selected: RapidHashSet<Arc<str>> = values
        .iter()
        .map(|value| match &value.0 {
            crate::column::exact::Value::Text(text) => Ok(text.clone()),
            _ => Err(value.type_mismatch(array.data_type())),
        })
        .collect::<Result<_, _>>()?;
    strings(array, FilterKind::Exact, move |value| {
        selected.contains(value)
    })
}

pub(super) fn text_match<'a>(
    array: &'a ArrayRef,
    text: &str,
    mode: TextMatch,
    case_sensitive: bool,
) -> Result<Predicate<'a>, FilterError> {
    if case_sensitive {
        let text = text.to_owned();
        return strings(array, FilterKind::Text, move |value| match mode {
            TextMatch::Contains => value.contains(&text),
            TextMatch::Equals => value == text,
        });
    }
    let search = TextSearch::compile(text, mode)
        .map_err(|source| FilterError::PatternCompilationFailed { source })?;
    folded(array, &search)
}

/// Choose the fast path once per column. Unicode folding can match an ASCII
/// letter with a non-ASCII scalar (K with k), so both inputs must be ASCII.
pub(super) fn folded<'a>(
    array: &'a ArrayRef,
    query: &TextSearch,
) -> Result<Predicate<'a>, FilterError> {
    let pattern = query.pattern.clone();
    if !query.literal.is_ascii() {
        return strings(array, FilterKind::Text, move |value| {
            pattern.is_match(value)
        });
    }
    let needle = query.literal.to_ascii_lowercase().into_bytes();
    match query.mode {
        TextMatch::Contains => strings(array, FilterKind::Text, move |value| {
            if value.len() < needle.len() {
                false
            } else if value.is_ascii() {
                ascii_contains(value.as_bytes(), &needle)
            } else {
                pattern.is_match(value)
            }
        }),
        TextMatch::Equals => strings(array, FilterKind::Text, move |value| {
            if value.is_ascii() {
                value.as_bytes().eq_ignore_ascii_case(&needle)
            } else {
                pattern.is_match(value)
            }
        }),
    }
}

fn ascii_contains(value: &[u8], needle: &[u8]) -> bool {
    let Some((&first, rest)) = needle.split_first() else {
        return true;
    };
    value.windows(needle.len()).any(|window| {
        window[0].to_ascii_lowercase() == first && window[1..].eq_ignore_ascii_case(rest)
    })
}

fn strings<'a>(
    array: &'a ArrayRef,
    condition: FilterKind,
    test: impl Fn(&str) -> bool + Send + Sync + 'a,
) -> Result<Predicate<'a>, FilterError> {
    Ok(match array.data_type() {
        DataType::Utf8 => bind(array.as_string::<i32>(), test),
        DataType::LargeUtf8 => bind(array.as_string::<i64>(), test),
        DataType::Utf8View => bind(array.as_string_view(), test),
        data_type => {
            return Err(FilterError::UnsupportedType {
                condition,
                data_type: data_type.clone(),
            });
        }
    })
}

fn bind<'a, A>(array: A, is_match: impl Fn(&str) -> bool + Send + Sync + 'a) -> Predicate<'a>
where
    A: ArrayAccessor<Item = &'a str> + Copy + Send + Sync + 'a,
{
    let is_match = Arc::new(is_match);
    let test = is_match.clone();
    Predicate::new(Box::new(move |rows, output| {
        for (i, row) in rows.iter().enumerate() {
            output[i] = array.is_valid(row) && is_match(array.value(row));
        }
    }))
    .with_bitmap(Box::new(move |rows| {
        if array.null_count() == 0 {
            return collect_bits(rows, |row| test(array.value(row)));
        }
        collect_bits(rows, |row| array.is_valid(row) && test(array.value(row)))
    }))
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
