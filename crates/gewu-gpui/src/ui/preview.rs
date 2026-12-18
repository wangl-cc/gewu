//! Single-line display text. Search, selection and copy keep the complete source value.
use gpui_kit::SharedString;

/// Bound labels in value lists and filter summaries even for very large literals.
const VALUE_BYTES: usize = 96;

pub(crate) fn preview_with_limit(text: &str, max_bytes: usize) -> SharedString {
    let prefix = single_line_prefix(text, max_bytes);
    if prefix.len() == text.len() {
        SharedString::new(text)
    } else {
        format!("{prefix}…").into()
    }
}

/// Characters that end a line of text.
const LINE_BREAKS: [char; 5] = ['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}'];

pub(crate) fn single_line_prefix(text: &str, max_bytes: usize) -> &str {
    let limit = text.floor_char_boundary(text.len().min(max_bytes));
    let end = text[..limit].find(LINE_BREAKS).unwrap_or(limit);
    &text[..end]
}

pub(crate) fn value_preview(value: &str) -> SharedString {
    if value.is_empty() {
        "(empty text)".into()
    } else {
        preview_with_limit(value, VALUE_BYTES)
    }
}

pub(crate) fn filter_description(
    column: &gewu_core::ColumnInfo,
    filter: &gewu_core::Filter,
) -> String {
    use gewu_core::{Filter, FilterCondition, TextMatch};
    let (condition, missing) = match filter {
        Filter::OnlyNulls => return "Only missing values".into(),
        Filter::NotNull => return "Exclude missing values".into(),
        Filter::Condition {
            condition,
            include_nulls,
        } => (condition, *include_nulls),
    };
    let summary = match condition {
        FilterCondition::Range { min, max } => match (min, max) {
            (Some(a), Some(b)) => format!(
                "{} to {} inclusive",
                value_preview(a.text()),
                value_preview(b.text())
            ),
            (Some(a), None) => format!("At least {}", value_preview(a.text())),
            (None, Some(b)) => format!("At most {}", value_preview(b.text())),
            (None, None) if column.floating_point => "Full range (excludes NaN)".into(),
            (None, None) => "Full range".into(),
        },
        FilterCondition::Text {
            text,
            mode,
            case_sensitive,
        } => format!(
            "{} {}{}",
            match mode {
                TextMatch::Contains => "Contains",
                TextMatch::Equals => "Equals",
            },
            value_preview(text),
            if *case_sensitive {
                " (case sensitive)"
            } else {
                ""
            }
        ),
        FilterCondition::Exact { values, exclude } => exact_description(values.iter(), *exclude),
    };
    format!(
        "{summary} · {} missing",
        if missing { "include" } else { "exclude" }
    )
}

pub(crate) fn exact_description<'a>(
    values: impl ExactSizeIterator<Item = &'a gewu_core::ExactValue>,
    exclude: bool,
) -> String {
    let count = values.len();
    if count == 0 {
        return (if exclude { "All values" } else { "No values" }).to_owned();
    }
    let preview = values
        .take(3)
        .map(|value| value_preview(&value.literal()).to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let action = if exclude { "Exclude" } else { "Include" };
    if count > 3 {
        format!("{action} {preview} and {} more", count - 3)
    } else {
        format!("{action} {preview}")
    }
}
