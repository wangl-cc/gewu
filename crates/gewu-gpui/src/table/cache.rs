//! One frame of single-line previews. Source identities survive reordering
//! within the same dataset. Full reads never depend on having painted a row.
use std::collections::{HashMap, hash_map::Entry};

use gewu_core::{ColumnId, ColumnReader, OrderedView, Preview, SourceRow, ViewRow};
use gpui_kit::SharedString;

pub(super) const GRID_PREVIEW_BYTES: usize = 1024;

pub(super) fn preview(text: &str) -> SharedString {
    crate::ui::preview::preview_with_limit(text, GRID_PREVIEW_BYTES)
}

pub(super) fn grid_prefix(text: &str) -> &str {
    crate::ui::preview::single_line_prefix(text, GRID_PREVIEW_BYTES)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CellValue {
    Null,
    Text(SharedString),
}

impl CellValue {
    pub(super) fn into_text(self) -> Option<SharedString> {
        match self {
            Self::Null => None,
            Self::Text(text) => Some(text),
        }
    }
}

pub(super) struct CachedCell {
    pub value: CellValue,
    truncated: bool,
    visible: bool,
}

impl CachedCell {
    fn new(preview: Preview<'_>) -> Self {
        let mut truncated = preview.truncated;
        let value = match preview.text {
            None => CellValue::Null,
            Some(text) => {
                let prefix = grid_prefix(text);
                truncated |= prefix.len() < text.len();
                CellValue::Text(if truncated {
                    format!("{prefix}…").into()
                } else {
                    SharedString::new(prefix)
                })
            }
        };
        Self {
            value,
            truncated,
            visible: true,
        }
    }

    /// The ellipsis belongs to the grid, never to a literal Find match.
    pub fn prefix(&self) -> Option<(&str, bool)> {
        let CellValue::Text(text) = &self.value else {
            return None;
        };
        let len = if self.truncated {
            text.len() - "…".len()
        } else {
            text.len()
        };
        Some((&text[..len], self.truncated))
    }
}

#[derive(Default)]
pub(super) struct DisplayCache {
    cells: HashMap<(ColumnId, SourceRow), CachedCell>,
}

impl DisplayCache {
    pub(super) fn preview(
        &mut self,
        id: ColumnId,
        row: &super::FrameRow,
        reader: &mut ColumnReader<'_>,
    ) -> gewu_core::Result<&CachedCell> {
        let cell = match self.cells.entry((id, row.source)) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(CachedCell::new(
                reader.preview(row.display, GRID_PREVIEW_BYTES)?,
            )),
        };
        cell.visible = true;
        Ok(cell)
    }

    pub(super) fn finish_frame(&mut self) {
        self.cells
            .retain(|_, cell| std::mem::take(&mut cell.visible));
    }

    pub(super) fn complete(
        &self,
        view: &OrderedView,
        id: ColumnId,
        row: ViewRow,
    ) -> gewu_core::Result<CellValue> {
        if let Some(source) = view.source_row_at(row)
            && let Some(cell) = self.cells.get(&(id, source))
            && !cell.truncated
        {
            return Ok(cell.value.clone());
        }
        Ok(match view.reader(id)?.text(row)? {
            None => CellValue::Null,
            Some(text) => CellValue::Text(SharedString::new(text)),
        })
    }
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
