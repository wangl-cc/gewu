//! Column metadata and display order shared by the table and Inspector.
//! Query changes share both. Column edits only copy a shared order.
use std::{collections::HashSet, rc::Rc};

use gewu_core::{ColumnId, ColumnInfo};

#[derive(Clone)]
pub(crate) struct VisibleColumns {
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
    pub(crate) fn schema(&self) -> &[ColumnInfo] {
        &self.schema
    }

    pub(crate) fn slots(&self) -> &[usize] {
        &self.order
    }

    pub(crate) fn len(&self) -> usize {
        self.order.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = &ColumnInfo> + Clone {
        self.order.iter().map(|&slot| &self.schema[slot])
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
