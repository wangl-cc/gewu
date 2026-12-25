//! Axis ticks and their labels for linear and logarithmic scales.
use std::borrow::Cow;

use chrono::Datelike;
use gewu_core::{AxisScale, NumericDomain};

use super::labels;

#[derive(Clone)]
pub(super) struct Tick {
    pub fraction: f32,
    pub label: String,
}

enum Ticks {
    Values(Vec<Tick>),
    /// How many to aim for. Their positions depend on the number shown for the first row.
    Rows(usize),
}

pub(super) struct Axis {
    lo: f64,
    hi: f64,
    scale: AxisScale,
    ticks: Ticks,
    pub context: Option<String>,
}

pub(super) fn logarithmic_ticks(lo: f64, hi: f64, count: usize) -> Vec<f64> {
    if count == 0 || !lo.is_finite() || !hi.is_finite() || lo <= 0. || lo > hi {
        return Vec::new();
    }
    if lo == hi || count < 2 {
        return vec![lo];
    }
    let first = lo.log10().ceil();
    let last = hi.log10().floor();
    if first >= last {
        return ticks_within_two_decades(lo, hi, count);
    }
    let n = count.min((last - first) as usize + 1);
    let ticks = (0..n)
        .map(|i| 10f64.powf((first + (last - first) * i as f64 / (n - 1) as f64).round()))
        .filter(|v| v.is_finite() && *v >= lo && *v <= hi)
        .collect::<Vec<_>>();
    if ticks.is_empty() {
        vec![lo, hi]
    } else {
        ticks
    }
}

/// At most one power of ten falls in the domain, too few to read a scale from. Use the
/// multiples 1, 2 and 5 of each power, or even decimal steps when those are also too few.
fn ticks_within_two_decades(lo: f64, hi: f64, count: usize) -> Vec<f64> {
    let multiples: Vec<_> = (lo.log10().floor() as i32..=hi.log10().floor() as i32)
        .flat_map(|power| [1., 2., 5.].map(|multiple| multiple * 10f64.powi(power)))
        .filter(|v| (lo..=hi).contains(v))
        .collect();
    if multiples.len() > 2 {
        let every = multiples.len().div_ceil(count);
        return multiples.into_iter().step_by(every).collect();
    }
    (2..=count)
        .rev()
        .map(|count| numeric_ticks(lo, hi, count, false))
        .find(|ticks| ticks.len() <= count)
        .unwrap_or_else(|| vec![lo, hi])
}

fn log_tick_label(v: f64) -> String {
    if !v.is_finite() || v <= 0. {
        return v.to_string();
    }
    let exp = v.log10().floor() as i32;
    if (-3..=3).contains(&exp) {
        return labels::significant_digits(v, if exp == 3 { 4 } else { 3 });
    }
    let text = format!("{v:.2e}");
    if let Some((coefficient, power)) = text.split_once('e') {
        let short = if coefficient.contains('.') {
            coefficient.trim_end_matches('0').trim_end_matches('.')
        } else {
            coefficient
        };
        return format!("{short}e{power}");
    }
    text
}

/// Choose readable decimal intervals within the data domain. Use exact endpoints when
/// the interval cannot be represented, for example across both extremes of f64.
pub(super) fn numeric_ticks(lo: f64, hi: f64, count: usize, rows: bool) -> Vec<f64> {
    if lo == hi || count < 2 {
        return vec![lo];
    }
    let spacing = (hi - lo) / (count - 1) as f64;
    let power = 10f64.powf(spacing.log10().floor());
    let multiple = match spacing / power {
        m if m < 1.5 => 1.,
        m if m < 3.5 => 2.,
        m if m < 7.5 => 5.,
        _ => 10.,
    };
    let mut step = power * multiple;
    if !step.is_finite() || step <= 0. {
        return vec![lo, hi];
    }
    if rows {
        step = step.max(1.);
    }
    let first = (lo / step).ceil();
    let mut ticks: Vec<_> = (0..count * 2)
        .map(|i| (first + i as f64) * step)
        .filter(|v| v.is_finite() && (lo..=hi).contains(v))
        .collect();
    ticks.dedup();
    if ticks.len() < 2 { vec![lo, hi] } else { ticks }
}

/// Keep the least significant place that separates neighbouring ticks. At large
/// offsets even unit-spaced ticks may need many more than three significant digits.
fn tick_digits(value: f64, spacing: f64) -> usize {
    (1. + value.abs().log10().floor() - spacing.log10().floor()).clamp(3., 17.) as usize
}

const DAY: f64 = 86_400.;

fn temporal_ticks(lo: f64, hi: f64, count: usize, kind: NumericDomain) -> Vec<f64> {
    if hi == lo || count < 2 {
        return vec![lo];
    }
    // Date columns have whole days. Timestamp labels resolve at most nanoseconds.
    let dates = matches!(kind, NumericDomain::Date { .. });
    let step = (hi - lo) / (count - 1) as f64;
    if step < 1e-9 {
        return vec![lo, hi];
    }
    let mut ticks = vec![lo];
    for i in 1..count - 1 {
        let value = lo + step * i as f64;
        let tick = if dates {
            (value / DAY).round() * DAY
        } else {
            value
        };
        if lo < tick && tick < hi {
            ticks.push(tick);
        }
    }
    ticks.push(hi);
    ticks
}

fn utc_pattern(same_day: bool, same_year: bool, spacing: f64) -> String {
    let date = if same_day {
        ""
    } else if same_year {
        "%m-%d"
    } else if spacing >= 31. * DAY {
        "%Y-%m"
    } else {
        "%Y-%m-%d"
    };
    let time = if !same_day && spacing >= DAY {
        ""
    } else if spacing >= 60. && spacing.is_finite() {
        "%H:%M"
    } else if spacing >= 1. && spacing.is_finite() {
        "%H:%M:%S"
    } else {
        "%H:%M:%S%.f"
    };
    format!("{date} {time}").trim().to_owned()
}

impl Axis {
    pub fn for_points(
        values: &[f64],
        labels: impl Fn(usize) -> String,
        kind: NumericDomain,
        scale: AxisScale,
        rows: bool,
        count: usize,
    ) -> Option<Self> {
        let lower = (0..values.len()).min_by(|a, b| values[*a].total_cmp(&values[*b]))?;
        let upper = (0..values.len()).max_by(|a, b| values[*a].total_cmp(&values[*b]))?;
        let (lo, hi) = (values[lower], values[upper]);
        let mut axis = Self {
            lo,
            hi,
            scale,
            ticks: Ticks::Rows(count),
            context: None,
        };
        if rows {
            return Some(axis);
        }
        let duration = matches!(kind, NumericDomain::Duration { .. });
        if duration {
            axis.context = Some("s".into());
        }
        let calendar_axis = !matches!(kind, NumericDomain::Number | NumericDomain::Duration { .. });
        let mut ticks = if scale == AxisScale::Log10 {
            logarithmic_ticks(lo, hi, count)
        } else if !calendar_axis {
            numeric_ticks(lo, hi, count, false)
        } else {
            temporal_ticks(lo, hi, count, kind)
        };
        ticks.dedup();
        let spacing = ticks
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .fold(f64::INFINITY, f64::min);
        let calendar = if calendar_axis {
            labels::utc(lo).zip(labels::utc(hi))
        } else {
            None
        };
        let pattern = calendar.map(|(a, b)| {
            if matches!(kind, NumericDomain::Clock { .. }) {
                return utc_pattern(true, true, spacing);
            }
            let same_day = a.date_naive() == b.date_naive();
            let same_year = a.year() == b.year();
            if matches!(kind, NumericDomain::Date { .. }) {
                if !same_day && same_year {
                    axis.context = Some(a.year().to_string());
                    return "%m-%d".to_owned();
                }
                return "%Y-%m-%d".to_owned();
            }
            // Timestamp ticks use UTC. Hover retains the original zone and precision.
            axis.context = Some(if same_day {
                format!("{} · UTC", a.date_naive())
            } else if same_year {
                format!("{} · UTC", a.year())
            } else {
                format!("{}–{} · UTC", a.year(), b.year())
            });
            utc_pattern(same_day, same_year, spacing)
        });
        // Powers of ten need no more digits however far apart they are. The ticks of a
        // narrow log range may require the same precision as linear ticks.
        let decades = scale == AxisScale::Log10 && hi / lo >= 100.;
        let mut values = Vec::with_capacity(ticks.len());
        for v in ticks {
            let digits = tick_digits(v, spacing);
            let label = if decades || (scale == AxisScale::Log10 && digits <= 3) {
                log_tick_label(v)
            } else if let Some(pattern) = &pattern
                && let Some(t) = labels::utc(v)
            {
                t.format(pattern).to_string()
            } else if duration || digits > 3 {
                labels::significant_digits(v, digits)
            } else if v == lo {
                labels::compact(&labels(lower))
            } else if v == hi {
                labels::compact(&labels(upper))
            } else {
                labels::significant_digits(v, 3)
            };
            values.push(Tick {
                fraction: axis.fraction(v),
                label,
            });
        }
        axis.ticks = Ticks::Values(values);
        Some(axis)
    }

    /// The ticks when the first row of the file is shown as `row_base`.
    pub fn ticks(&self, row_base: u64) -> Cow<'_, [Tick]> {
        match self.ticks {
            Ticks::Values(ref ticks) => ticks.into(),
            Ticks::Rows(count) => {
                let base = row_base as f64;
                numeric_ticks(self.lo + base, self.hi + base, count, true)
                    .into_iter()
                    .map(|row| Tick {
                        fraction: self.fraction(row - base),
                        label: row.to_string(),
                    })
                    .collect()
            }
        }
    }

    pub fn fraction(&self, v: f64) -> f32 {
        let transform = |n: f64| {
            if self.scale == AxisScale::Log10 {
                n.log10()
            } else {
                n
            }
        };
        let (lo, hi, v) = (transform(self.lo), transform(self.hi), transform(v));
        if lo == hi {
            0.5
        } else if (hi - lo).is_finite() {
            ((v - lo) / (hi - lo)) as f32
        } else {
            ((v * 0.5 - lo * 0.5) / (hi * 0.5 - lo * 0.5)) as f32
        }
    }
}

#[cfg(test)]
#[path = "axis_tests.rs"]
mod tests;
