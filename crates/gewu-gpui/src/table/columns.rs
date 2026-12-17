//! A column keeps its presentation when it moves or leaves the visible order. Visible
//! positions are [`VisibleCol`]s; this module is the one place that turns them into indices.
use std::{collections::HashSet, ops::Index};

use gewu_core::{ColumnId, ColumnInfo};
use gpui_kit::SharedString;

use super::selection::Selection;
use crate::columns::VisibleColumns;

/// A change to the visible order. Widths stay with their schema entries.
pub(super) enum ColumnEdit {
    Move { from: VisibleCol, to: VisibleCol },
    RestoreOrder,
    Show(HashSet<ColumnId>),
    Hide(HashSet<ColumnId>),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ColumnChange {
    Reordered,
    Visibility,
}

pub(super) struct ColumnUpdate {
    pub change: ColumnChange,
    pub selection: Option<Selection>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum ColumnWidth {
    Unmeasured,
    Measured(f32),
    Manual(f32),
}

/// The width assumed for a column until a drawn frame measures it.
const UNMEASURED_WIDTH: f32 = 110.;

impl ColumnWidth {
    fn points(self) -> f32 {
        match self {
            Self::Unmeasured => UNMEASURED_WIDTH,
            Self::Measured(points) | Self::Manual(points) => points,
        }
    }
}

pub(crate) struct GridColumn {
    /// The column's name as shared text, cloned into every drawn header without copying.
    pub(super) label: SharedString,
    pub(super) width: ColumnWidth,
}

/// Position in the visible order, valid until columns are hidden or reordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct VisibleCol(usize);

impl VisibleCol {
    pub(super) const FIRST: Self = Self(0);

    /// The zero-based position, for accessibility indices and displayed ordinals.
    pub(super) fn index(self) -> usize {
        self.0
    }

    /// The position `by` columns away, clamped to the `count` visible columns.
    pub(super) fn moved(self, by: i64, count: usize) -> Self {
        let index = (self.0 as i128 + i128::from(by)).clamp(0, count.saturating_sub(1) as i128);
        Self(index as usize)
    }

    /// The position `by` columns away, if one of the `count` visible columns is there.
    pub(super) fn step(self, by: isize, count: usize) -> Option<Self> {
        self.0
            .checked_add_signed(by)
            .filter(|&index| index < count)
            .map(Self)
    }

    /// The column after this one, for ranges of columns.
    pub(super) fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

pub(crate) struct TableColumns {
    visible: VisibleColumns,
    // Widths and shared GPUI labels stay with their schema slots.
    presentation: Vec<GridColumn>,
}

impl TableColumns {
    pub(super) fn new(columns: Vec<ColumnInfo>) -> Self {
        Self {
            presentation: columns
                .iter()
                .map(|info| GridColumn {
                    label: info.name.clone().into(),
                    width: ColumnWidth::Unmeasured,
                })
                .collect(),
            visible: columns.into(),
        }
    }

    pub(super) fn snapshot(&self) -> VisibleColumns {
        self.visible.clone()
    }

    pub(super) fn len(&self) -> usize {
        self.visible.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.visible.is_empty()
    }

    /// Visible positions in display order.
    pub(super) fn positions(&self) -> impl ExactSizeIterator<Item = VisibleCol> + use<> {
        (0..self.len()).map(VisibleCol)
    }

    pub(super) fn last(&self) -> Option<VisibleCol> {
        self.len().checked_sub(1).map(VisibleCol)
    }

    pub(super) fn entry(&self, column: VisibleCol) -> &GridColumn {
        &self.presentation[self.visible.slots()[column.0]]
    }

    pub(super) fn set_width(&mut self, column: VisibleCol, width: ColumnWidth) {
        self.presentation[self.visible.slots()[column.0]].width = width;
    }

    pub(super) fn get(&self, column: VisibleCol) -> Option<&ColumnInfo> {
        self.visible
            .slots()
            .get(column.0)
            .map(|&slot| &self.visible.schema()[slot])
    }

    /// The stable identities of the visible columns, in display order.
    pub(super) fn ids(&self) -> Vec<ColumnId> {
        self.iter().map(|column| column.id).collect()
    }

    pub(super) fn iter(&self) -> impl ExactSizeIterator<Item = &ColumnInfo> + Clone {
        self.visible.iter()
    }

    /// Visible columns in display order, then hidden columns in source order.
    pub(super) fn visible_then_hidden(
        &self,
    ) -> impl Iterator<Item = (Option<VisibleCol>, &ColumnInfo)> {
        let mut visible = vec![false; self.visible.schema().len()];
        for &slot in self.visible.slots() {
            visible[slot] = true;
        }
        self.iter()
            .enumerate()
            .map(|(index, column)| (Some(VisibleCol(index)), column))
            .chain(
                self.visible
                    .schema()
                    .iter()
                    .enumerate()
                    .filter_map(move |(slot, column)| (!visible[slot]).then_some((None, column))),
            )
    }

    pub(super) fn position(&self, id: ColumnId) -> Option<VisibleCol> {
        self.iter()
            .position(|column| column.id == id)
            .map(VisibleCol)
    }

    pub(super) fn width(&self, column: VisibleCol) -> f32 {
        self.entry(column).width.points()
    }

    pub(super) fn invalidate_measurements(&mut self) {
        for column in &mut self.presentation {
            if matches!(column.width, ColumnWidth::Measured(_)) {
                column.width = ColumnWidth::Unmeasured;
            }
        }
    }

    /// Resolve both endpoints by stable ID across a change in visible coordinates.
    /// A hidden endpoint falls back to the first column; an empty grid loses selection.
    pub(super) fn edit(
        &mut self,
        edit: ColumnEdit,
        selection: Option<&Selection>,
    ) -> Option<ColumnUpdate> {
        let endpoints = selection.map(|s| (s, self[s.anchor.column].id, self[s.head.column].id));
        let change = match edit {
            ColumnEdit::Move { from, to } => self
                .visible
                .move_to(from.0, to.0)
                .then_some(ColumnChange::Reordered)?,
            ColumnEdit::RestoreOrder => self
                .visible
                .restore_source_order()
                .then_some(ColumnChange::Reordered)?,
            ColumnEdit::Show(ids) => self.visible.show(ids).then_some(ColumnChange::Visibility)?,
            ColumnEdit::Hide(ids) => self
                .visible
                .hide(&ids)
                .then_some(ColumnChange::Visibility)?,
        };
        let selection = endpoints
            .filter(|_| !self.is_empty())
            .map(|(original, anchor, head)| {
                let mut selection = original.clone();
                selection.anchor.column = self.position(anchor).unwrap_or(VisibleCol::FIRST);
                selection.head.column = self.position(head).unwrap_or(VisibleCol::FIRST);
                selection
            });
        Some(ColumnUpdate { change, selection })
    }

    pub(super) fn is_in_source_order(&self) -> bool {
        self.visible.slots().is_sorted()
    }
}

impl Index<VisibleCol> for TableColumns {
    type Output = ColumnInfo;

    fn index(&self, column: VisibleCol) -> &Self::Output {
        &self.visible.schema()[self.visible.slots()[column.0]]
    }
}

#[cfg(test)]
#[path = "columns_fixture.rs"]
pub(super) mod fixture;
