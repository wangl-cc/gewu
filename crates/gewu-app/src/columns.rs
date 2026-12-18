//! Column metadata and display order shared by the table and Inspector.
//! Query changes share both. Column edits only copy a shared order.
use std::{collections::HashSet, rc::Rc};

use gewu_core::{ColumnId, ColumnInfo};

/// An edit in the current visible order. Moves use zero-based display positions.
pub enum ColumnEdit {
    Move { from: usize, to: usize },
    RestoreOrder,
    Show(HashSet<ColumnId>),
    Hide(HashSet<ColumnId>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnChange {
    Reordered,
    Visibility,
}

/// A read-only projection. Clones share the schema and retain their own display order.
#[derive(Clone)]
pub struct VisibleColumns {
    schema: Rc<[ColumnInfo]>,
    order: Rc<Vec<usize>>,
}

impl From<Vec<ColumnInfo>> for VisibleColumns {
    fn from(columns: Vec<ColumnInfo>) -> Self {
        Self {
            order: Rc::new((0..columns.len()).collect()),
            schema: columns.into(),
        }
    }
}

impl VisibleColumns {
    pub fn schema(&self) -> &[ColumnInfo] {
        &self.schema
    }

    /// Indices into the source schema in display order.
    pub fn slots(&self) -> &[usize] {
        &self.order
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &ColumnInfo> + Clone {
        self.order.iter().map(|&slot| &self.schema[slot])
    }

    pub fn ids(&self) -> Vec<ColumnId> {
        self.iter().map(|column| column.id).collect()
    }

    pub(crate) fn contains(&self, id: ColumnId) -> bool {
        self.iter().any(|column| column.id == id)
    }

    pub(crate) fn hide(&mut self, ids: &HashSet<ColumnId>) -> bool {
        let previous = self.len();
        Rc::make_mut(&mut self.order).retain(|&slot| !ids.contains(&self.schema[slot].id));
        self.len() != previous
    }

    pub(crate) fn show(&mut self, mut ids: HashSet<ColumnId>) -> bool {
        let previous = self.len();
        for column in self.iter() {
            ids.remove(&column.id);
        }
        Rc::make_mut(&mut self.order).extend(
            self.schema
                .iter()
                .enumerate()
                .filter_map(|(slot, column)| ids.contains(&column.id).then_some(slot)),
        );
        self.len() != previous
    }

    pub(crate) fn move_to(&mut self, from: usize, to: usize) -> bool {
        if from == to || from >= self.len() || to >= self.len() {
            return false;
        }
        let order = Rc::make_mut(&mut self.order);
        let slot = order.remove(from);
        order.insert(to, slot);
        true
    }

    pub(crate) fn restore_source_order(&mut self) -> bool {
        if self.order.is_sorted() {
            return false;
        }
        Rc::make_mut(&mut self.order).sort_unstable();
        true
    }
}

#[cfg(test)]
#[path = "columns_tests.rs"]
mod tests;
