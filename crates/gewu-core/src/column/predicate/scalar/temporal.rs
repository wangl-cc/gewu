//! Temporal predicates use the column's unit and time zone, with search prefixes
//! interpreted as periods.

use std::ops::Range;

use arrow::{
    array::{Array, ArrayRef, AsArray, PrimitiveArray, downcast_temporal_array, timezone::Tz},
    datatypes::*,
    temporal_conversions::{
        MICROSECONDS, MILLISECONDS, NANOSECONDS, SECONDS_IN_DAY, as_datetime_with_timezone,
    },
};
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};

use super::decimal::{Endpoint, Literal, native_range};
use crate::execution::predicate::Predicate;

pub(super) fn search<'a>(array: &'a ArrayRef, text: &str) -> Option<Predicate<'a>> {
    let data_type = array.data_type();
    let (mut start, mut end) = match data_type {
        DataType::Date32 | DataType::Date64 => date_period(text, true),
        DataType::Timestamp(..) => date_period(text, false),
        DataType::Time32(_) | DataType::Time64(_) => time_period(text).map(|(start, step)| {
            let start = NaiveDate::default().and_time(start);
            (start, start + step)
        }),
        DataType::Duration(_) => {
            let value = Literal::parse_integer(text)?.coefficient(0, true);
            return Some(bind(array, value, value));
        }
        _ => unreachable!("temporal dispatch"),
    }?;
    if let DataType::Timestamp(_, Some(zone)) = data_type {
        let zone = zone.parse::<Tz>().ok()?;
        let instant = |local| {
            zone.from_local_datetime(&local)
                .single()
                .map(|dt| dt.naive_utc())
        };
        let (Some(lo), Some(hi)) = (instant(start), instant(end)) else {
            // A repeated or skipped boundary need not correspond to a single
            // UTC interval. The forward mapping is unambiguous for every row.
            return Some(
                downcast_temporal_array!(array => local_period(array, zone, start..end),
                _ => unreachable!("timestamp dispatch")),
            );
        };
        (start, end) = (lo, hi);
    }
    // Prefixes are second-aligned. Keep the exclusive end wide until
    // native_range intersects the period with the representable column values.
    let lo = ticks(data_type, start);
    let hi = ticks(data_type, end) - 1;
    Some(bind(
        array,
        Endpoint::Finite(i256::from_i128(lo)),
        Endpoint::Finite(i256::from_i128(hi)),
    ))
}

pub(in crate::column) fn bind(array: &ArrayRef, lo: Endpoint, hi: Endpoint) -> Predicate<'_> {
    downcast_temporal_array!(array => native_range(array, lo, hi),
        DataType::Duration(TimeUnit::Second) => native_range(array.as_primitive::<DurationSecondType>(), lo, hi),
        DataType::Duration(TimeUnit::Millisecond) => native_range(array.as_primitive::<DurationMillisecondType>(), lo, hi),
        DataType::Duration(TimeUnit::Microsecond) => native_range(array.as_primitive::<DurationMicrosecondType>(), lo, hi),
        DataType::Duration(TimeUnit::Nanosecond) => native_range(array.as_primitive::<DurationNanosecondType>(), lo, hi),
        _ => unreachable!("temporal dispatch"))
}

/// A run of exactly `len` ASCII digits.
fn digits(s: &str, len: usize) -> Option<u32> {
    (s.len() == len && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// The period a date/time prefix names, as `[start, end)` local times.
fn date_period(query: &str, date_only: bool) -> Option<(NaiveDateTime, NaiveDateTime)> {
    let (date, time) = match query.split_once(['T', 't', ' ']) {
        Some((d, t)) => (d, Some(t)),
        None => (query, None),
    };
    if date_only && time.is_some() {
        return None;
    }
    let parts: Vec<&str> = date.split('-').collect();
    let year = digits(parts.first()?, 4)? as i32;
    let midnight = |y: i32, m: u32, d: u32| NaiveDate::from_ymd_opt(y, m, d)?.and_hms_opt(0, 0, 0);

    match (parts.len(), time) {
        (1, None) => Some((midnight(year, 1, 1)?, midnight(year + 1, 1, 1)?)),
        (2, None) => {
            let month = digits(parts[1], 2)?;
            let (ny, nm) = if month == 12 {
                (year + 1, 1)
            } else {
                (year, month + 1)
            };
            Some((midnight(year, month, 1)?, midnight(ny, nm, 1)?))
        }
        (3, None) => {
            let start = midnight(year, digits(parts[1], 2)?, digits(parts[2], 2)?)?;
            Some((start, start + Duration::days(1)))
        }
        (3, Some(time)) => {
            let day = NaiveDate::from_ymd_opt(year, digits(parts[1], 2)?, digits(parts[2], 2)?)?;
            let (start, step) = time_period(time)?;
            let start = day.and_time(start);
            Some((start, start + step))
        }
        _ => None,
    }
}

/// `HH`, `HH:MM` or `HH:MM:SS`: when the period starts and how long it is.
fn time_period(query: &str) -> Option<(NaiveTime, Duration)> {
    let t: Vec<&str> = query.split(':').collect();
    let field = |i: usize| t.get(i).map_or(Some(0), |s| digits(s, 2));
    let start = NaiveTime::from_hms_opt(field(0)?, field(1)?, field(2)?)?;
    let step = match t.len() {
        1 => Duration::hours(1),
        2 => Duration::minutes(1),
        3 => Duration::seconds(1),
        _ => return None,
    };
    Some((start, step))
}

fn ticks(data_type: &DataType, at: NaiveDateTime) -> i128 {
    let seconds = at.and_utc().timestamp();
    let per_second = match data_type {
        DataType::Date32 => return (seconds / SECONDS_IN_DAY).into(),
        DataType::Date64 => MILLISECONDS,
        DataType::Time32(unit) | DataType::Time64(unit) | DataType::Timestamp(unit, _) => {
            match unit {
                TimeUnit::Second => 1,
                TimeUnit::Millisecond => MILLISECONDS,
                TimeUnit::Microsecond => MICROSECONDS,
                TimeUnit::Nanosecond => NANOSECONDS,
            }
        }
        _ => unreachable!("temporal period dispatch"),
    };
    i128::from(seconds) * i128::from(per_second)
}

fn local_period<T: ArrowPrimitiveType>(
    array: &PrimitiveArray<T>,
    zone: Tz,
    period: Range<NaiveDateTime>,
) -> Predicate<'_>
where
    T::Native: Into<i64>,
{
    // UTC offsets are strictly less than a day. Limit time zone conversions
    // to nearby values, also keeping local dates within chrono's range.
    let day = Duration::days(1);
    let candidates =
        ticks(array.data_type(), period.start - day)..ticks(array.data_type(), period.end + day);
    Predicate::new(Box::new(move |rows, output| {
        for (row, matched) in rows.iter().zip(output) {
            let value = array.value(row).into();
            *matched = array.is_valid(row)
                && candidates.contains(&i128::from(value))
                && as_datetime_with_timezone::<T>(value, zone)
                    .is_some_and(|dt| period.contains(&dt.naive_local()));
        }
    }))
}
