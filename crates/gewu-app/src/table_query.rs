//! A query is independent of the order in which its filters were edited.
use std::collections::HashSet;

use gewu_core::{ColumnFilter, ColumnId, ColumnSort, Filter};

use crate::SortEdit;

/// At most one filter and one sort key per column. The same column may have both.
/// Dataset-specific validation runs when the query is applied.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableQuery {
    filters: Vec<ColumnFilter>,
    sorts: Vec<ColumnSort>,
}

impl TableQuery {
    /// Conditions in column order. All conditions must match.
    pub fn filters(&self) -> &[ColumnFilter] {
        &self.filters
    }

    fn filter_index(&self, column: ColumnId) -> Result<usize, usize> {
        self.filters.binary_search_by_key(&column, |f| f.column)
    }

    pub fn filter(&self, column: ColumnId) -> Option<&Filter> {
        self.filter_index(column)
            .ok()
            .map(|i| &self.filters[i].filter)
    }

    /// Install or replace the condition on this column.
    pub fn set_filter(&mut self, column: ColumnId, filter: Filter) {
        match self.filter_index(column) {
            Ok(index) => self.filters[index].filter = filter,
            Err(index) => self.filters.insert(index, ColumnFilter { column, filter }),
        }
    }

    pub fn remove_filter(&mut self, column: ColumnId) {
        if let Ok(index) = self.filter_index(column) {
            self.filters.remove(index);
        }
    }

    pub fn clear_filters(&mut self) {
        self.filters.clear();
    }

    /// Sort keys in priority order, most significant first.
    pub fn sorts(&self) -> &[ColumnSort] {
        &self.sorts
    }

    pub fn edit_sort(&mut self, edit: SortEdit) {
        edit.apply(&mut self.sorts);
    }

    pub(super) fn remove_conditions(&mut self, ids: &HashSet<ColumnId>) {
        self.filters.retain(|f| !ids.contains(&f.column));
        self.sorts.retain(|s| !ids.contains(&s.column));
    }
}

#[cfg(test)]
#[path = "table_query_tests.rs"]
mod tests;
