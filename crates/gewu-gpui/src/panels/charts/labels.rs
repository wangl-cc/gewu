//! Short axis labels. Keep original strings for hover, copying and filter bounds.
use chrono::{DateTime, Utc};
use gewu_core::{NumericDomain, TimeUnit};

pub(super) struct Endpoints {
    pub lower: String,
    pub upper: String,
    pub context: Option<String>,
}

struct Timestamp<'a> {
    date: &'a str,
    time: &'a str,
    zone: &'a str,
}

// Shorten the original calendar text without rounding subseconds or changing zones.
fn timestamp(text: &str) -> Option<Timestamp<'_>> {
    let (date, clock) = text.split_once(['T', ' ']).unwrap_or((text, ""));
    if date.len() != 10 || !date.is_ascii() {
        return None;
    }
    let (time, zone) = clock.split_at(clock.find(['Z', '+', '-']).unwrap_or(clock.len()));
    Some(Timestamp { date, time, zone })
}

pub(super) fn compact(text: &str) -> String {
    if text.len() <= 12 {
        return text.to_owned();
    }
    scientific(text).unwrap_or_else(|| text.to_owned())
}

fn scientific(text: &str) -> Option<String> {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (mantissa, exp) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i64>().ok()?),
        None => (unsigned, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        return Some("0".into());
    }
    let offset = (whole.len() as i64) - (digits.len() - significant.len()) as i64 - 1;
    let exponent = exp.checked_add(offset)?;
    let head = &significant[..1];
    let tail = &significant[1..4.min(significant.len())];
    let sign = if text.starts_with('-') { "-" } else { "" };
    let dot = if tail.is_empty() { "" } else { "." };
    let more = if significant.len() > 4 { "…" } else { "" };
    Some(format!("{sign}{head}{dot}{tail}{more}e{exponent}"))
}

fn times<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    for n in [5, 8] {
        if let (Some(left), Some(right)) = (a.get(..n), b.get(..n))
            && left != right
        {
            return (left, right);
        }
    }
    (a, b)
}

pub(super) fn endpoints(axis: NumericDomain, lower: &str, upper: &str) -> Endpoints {
    let context = match axis {
        NumericDomain::Date { .. } | NumericDomain::DateTime { .. } => {
            if let (Some(a), Some(b)) = (timestamp(lower), timestamp(upper)) {
                return calendar(a, b);
            }
            return Endpoints {
                lower: lower.into(),
                upper: upper.into(),
                context: None,
            };
        }
        NumericDomain::Clock { .. } => {
            let (lower, upper) = times(lower, upper);
            return Endpoints {
                lower: lower.into(),
                upper: upper.into(),
                context: None,
            };
        }
        NumericDomain::Duration { unit } => Some(
            match unit {
                TimeUnit::Day => "days",
                TimeUnit::Second => "s",
                TimeUnit::Millisecond => "ms",
                TimeUnit::Microsecond => "µs",
                TimeUnit::Nanosecond => "ns",
            }
            .into(),
        ),
        NumericDomain::Number => None,
    };
    Endpoints {
        lower: super::histogram_label(lower),
        upper: super::histogram_label(upper),
        context,
    }
}

fn calendar(a: Timestamp<'_>, b: Timestamp<'_>) -> Endpoints {
    let (mut left, mut right) = if a.date != b.date {
        if a.date[..4] != b.date[..4] {
            (&a.date[..7], &b.date[..7])
        } else {
            (&a.date[5..], &b.date[5..])
        }
    } else if !a.time.is_empty() && !b.time.is_empty() {
        times(a.time, b.time)
    } else {
        (a.date, b.date)
    };
    let mut context = Vec::new();
    if a.date == b.date && !a.time.is_empty() {
        context.push(a.date)
    } else if a.date != b.date && a.date[..4] == b.date[..4] {
        context.push(&a.date[..4])
    }
    if a.zone == b.zone && !a.zone.is_empty() {
        context.push(if a.zone == "Z" { "UTC" } else { a.zone })
    }
    let zones = if a.zone != b.zone {
        Some((format!("{left} {}", a.zone), format!("{right} {}", b.zone)))
    } else {
        None
    };
    if let Some((x, y)) = &zones {
        left = x;
        right = y;
    }
    Endpoints {
        lower: left.into(),
        upper: right.into(),
        context: (!context.is_empty()).then(|| context.join(" · ")),
    }
}

pub(super) fn utc(seconds: f64) -> Option<DateTime<Utc>> {
    if !seconds.is_finite() {
        return None;
    }
    let secs = seconds.floor() as i64;
    let nanos = ((seconds - secs as f64) * 1e9)
        .round()
        .clamp(0., 999_999_999.) as u32;
    DateTime::from_timestamp(secs, nanos)
}

pub(crate) use crate::ui::messages::significant_digits;

#[cfg(test)]
#[path = "labels_tests.rs"]
mod tests;
