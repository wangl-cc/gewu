//! Column metadata and display order shared by the table and Inspector.
//! Query changes share both. Column edits only copy a shared order.
use std::{collections::HashSet, rc::Rc};

use gewu_core::{ColumnId, ColumnInfo, Dataset};

/// The synthetic X axis shares the same namespace as real columns.
pub const SOURCE_ROW_LABEL: &str = "Source row";

/// An edit in the current visible order. Moves use zero-based display positions.
pub enum ColumnEdit {
    Move { from: usize, to: usize },
    RestoreOrder,
    Show(HashSet<ColumnId>),
    Hide(HashSet<ColumnId>),
}

/// A read-only projection. Clones share the schema and retain their own display order.
#[derive(Clone)]
pub struct VisibleColumns {
    schema: Rc<[ColumnInfo]>,
    order: Rc<Vec<ColumnId>>,
}

impl VisibleColumns {
    /// Assign labels once against the complete source schema. Put the source position
    /// first so a truncated label still distinguishes columns with the same name.
    pub fn new(dataset: &Dataset) -> Self {
        let mut names = HashSet::from([SOURCE_ROW_LABEL]);
        let mut duplicates = HashSet::new();
        for field in dataset.schema().fields() {
            let name = field.name().as_str();
            if !names.insert(name) {
                duplicates.insert(name);
            }
        }

        let mut columns = dataset.column_infos();
        for column in &mut columns {
            if duplicates.contains(column.name.as_str()) {
                let base = format!("Column {} · {}", column.id.index() + 1, column.name);
                column.name.clone_from(&base);
                let mut attempt = 2;
                while names.contains(column.name.as_str()) {
                    column.name = format!("{base} ({attempt})");
                    attempt += 1;
                }
            }
        }
        Self {
            order: Rc::new(columns.iter().map(|column| column.id).collect()),
            schema: columns.into(),
        }
    }

    /// Display metadata in source order. For original field names use [`Dataset::schema`].
    pub fn schema(&self) -> &[ColumnInfo] {
        &self.schema
    }

    /// Borrow the complete projection in display order.
    pub fn ids(&self) -> &[ColumnId] {
        &self.order
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &ColumnInfo> + Clone {
        self.order.iter().map(|id| &self.schema[id.index()])
    }

    pub(crate) fn contains(&self, id: ColumnId) -> bool {
        self.order.contains(&id)
    }

    pub(crate) fn hide(&mut self, ids: &HashSet<ColumnId>) -> bool {
        let previous = self.len();
        Rc::make_mut(&mut self.order).retain(|id| !ids.contains(id));
        self.len() != previous
    }

    pub(crate) fn show(&mut self, mut ids: HashSet<ColumnId>) -> bool {
        let previous = self.len();
        for id in self.ids() {
            ids.remove(id);
        }
        Rc::make_mut(&mut self.order).extend(
            self.schema
                .iter()
                .map(|column| column.id)
                .filter(|id| ids.contains(id)),
        );
        self.len() != previous
    }

    pub(crate) fn move_to(&mut self, from: usize, to: usize) -> bool {
        if from == to || from >= self.len() || to >= self.len() {
            return false;
        }
        let order = Rc::make_mut(&mut self.order);
        let id = order.remove(from);
        order.insert(to, id);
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
