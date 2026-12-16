//! Row-order-independent analyses, shared across windows and orderings of the same result.
use std::{
    collections::{HashMap, hash_map::Entry},
    hash::Hash,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
};

use gewu_core::{
    AxisScale, ColumnId, FilterChoices, FilteredView, Histogram, LengthSummary, NumericStatistics,
    RangeHistogram, Result, ScatterResult, ValueSummary,
};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Scan<P, V> {
    params: P,
    result: Mutex<Option<Arc<V>>>,
}

impl<P, V> Scan<P, V> {
    fn new(params: P) -> Arc<Self> {
        Arc::new(Self {
            params,
            result: Mutex::default(),
        })
    }
}

/// Keep one result per column. Displaced scans remain discoverable only as
/// long as a caller still holds them. Finishing a scan never changes this slot.
struct Slot<P, V> {
    current: Arc<Scan<P, V>>,
    displaced: Vec<Weak<Scan<P, V>>>,
}

struct Slots<K, P, V>(Mutex<HashMap<K, Slot<P, V>>>);
impl<K, P, V> Default for Slots<K, P, V> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}
impl<K: Eq + Hash, P: PartialEq, V> Slots<K, P, V> {
    fn entry(&self, key: K, params: P) -> Arc<Scan<P, V>> {
        let mut slots = lock(&self.0);
        let slot = match slots.entry(key) {
            Entry::Vacant(entry) => {
                let current = Scan::new(params);
                entry.insert(Slot {
                    current: current.clone(),
                    displaced: Vec::new(),
                });
                return current;
            }
            Entry::Occupied(entry) => entry.into_mut(),
        };
        if slot.current.params == params {
            return slot.current.clone();
        }

        let mut resuming = None;
        slot.displaced.retain(|weak| {
            let Some(scan) = weak.upgrade() else {
                return false;
            };
            if scan.params == params {
                resuming = Some(scan);
                return false;
            }
            true
        });
        if Arc::strong_count(&slot.current) > 1 {
            slot.displaced.push(Arc::downgrade(&slot.current));
        }
        slot.current = resuming.unwrap_or_else(|| Scan::new(params));
        slot.current.clone()
    }

    fn read<E>(
        &self,
        key: K,
        params: P,
        compute: impl FnOnce() -> std::result::Result<V, E>,
    ) -> std::result::Result<Arc<V>, E> {
        let entry = self.entry(key, params);
        let mut result = lock(&entry.result);
        if let Some(value) = &*result {
            return Ok(value.clone());
        }
        let value = Arc::new(compute()?);
        *result = Some(value.clone());
        Ok(value)
    }
}

type ScatterParams = (Option<ColumnId>, ColumnId, u32, AxisScale, AxisScale);

/// Cached analyses of a single filtered row set. Each method runs the Core scan on the
/// calling thread, so call it off the UI thread. A caller asking for the same column and
/// parameters as a running scan blocks until that scan finishes and shares its result;
/// a failed scan caches nothing, so the next request computes again.
pub struct Analyses {
    pub(super) rows: Arc<FilteredView>,
    count_nulls: Slots<ColumnId, (), u64>,
    statistics: Slots<ColumnId, (), NumericStatistics>,
    distribution: Slots<ColumnId, (u32, AxisScale), Histogram>,
    distribution_with_ranges: Slots<ColumnId, (u32, AxisScale), RangeHistogram>,
    values: Slots<ColumnId, (), ValueSummary>,
    lengths: Slots<ColumnId, u32, LengthSummary>,
    filter_choices: Slots<ColumnId, (), FilterChoices>,
    filter_distribution: Slots<ColumnId, (u32, AxisScale), Option<RangeHistogram>>,
    scatter: Slots<(), ScatterParams, ScatterResult>,
}
impl Analyses {
    pub(super) fn new(rows: Arc<FilteredView>) -> Self {
        Self {
            rows,
            count_nulls: Slots::default(),
            statistics: Slots::default(),
            distribution: Slots::default(),
            distribution_with_ranges: Slots::default(),
            values: Slots::default(),
            lengths: Slots::default(),
            filter_choices: Slots::default(),
            filter_distribution: Slots::default(),
            scatter: Slots::default(),
        }
    }

    pub fn count_nulls(&self, column: ColumnId) -> Result<u64> {
        self.count_nulls
            .read(column, (), || self.rows.count_nulls(column))
            .map(|n| *n)
    }

    pub fn statistics(&self, column: ColumnId) -> Result<Arc<NumericStatistics>> {
        self.statistics
            .read(column, (), || self.rows.statistics(column))
    }

    pub fn distribution(
        &self,
        column: ColumnId,
        bins: u32,
        scale: AxisScale,
    ) -> Result<Arc<Histogram>> {
        self.distribution.read(column, (bins, scale), || {
            self.rows.distribution(column, bins, scale)
        })
    }

    pub fn values(&self, column: ColumnId) -> Result<Arc<ValueSummary>> {
        self.values.read(column, (), || self.rows.values(column))
    }

    /// Cached inspector distribution for the applied filters, including this column's own.
    pub fn distribution_with_ranges(
        &self,
        column: ColumnId,
        bins: u32,
        scale: AxisScale,
    ) -> Result<Arc<RangeHistogram>> {
        self.distribution_with_ranges
            .read(column, (bins, scale), || {
                self.rows.distribution_with_ranges(column, bins, scale)
            })
    }

    pub fn lengths(&self, column: ColumnId, bins: u32) -> Result<Arc<LengthSummary>> {
        self.lengths
            .read(column, bins, || self.rows.lengths(column, bins))
    }

    pub fn filter_choices(&self, column: ColumnId) -> Result<Arc<FilterChoices>> {
        self.filter_choices
            .read(column, (), || self.rows.filter_choices(column))
    }

    pub fn filter_distribution(
        &self,
        column: ColumnId,
        bins: u32,
        scale: AxisScale,
    ) -> Result<Arc<Option<RangeHistogram>>> {
        self.filter_distribution.read(column, (bins, scale), || {
            self.rows.filter_distribution(column, bins, scale)
        })
    }

    pub fn scatter(
        &self,
        x: Option<ColumnId>,
        y: ColumnId,
        limit: u32,
        x_scale: AxisScale,
        y_scale: AxisScale,
    ) -> Result<Arc<ScatterResult>> {
        self.scatter.read((), (x, y, limit, x_scale, y_scale), || {
            self.rows.scatter(x, y, limit, x_scale, y_scale)
        })
    }
}

#[cfg(test)]
#[path = "analysis_tests.rs"]
mod tests;
