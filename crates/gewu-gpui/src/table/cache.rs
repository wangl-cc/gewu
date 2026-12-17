//! Text blocks for one immutable row order, indexed by stable column ID.
use std::{cell::OnceCell, collections::HashMap, ops::Range, sync::Arc};

use gewu_core::{ColumnId, FormattedColumnSegment, OrderedView, ViewRow};
use gpui_kit::SharedString;

const BLOCK_ROWS: u64 = 64;
pub(super) const GRID_PREVIEW_BYTES: usize = 1024;

/// The grid shapes a single line. Keep the complete engine text available for details and copy.
pub(super) fn preview(text: &str) -> SharedString {
    crate::ui::preview::preview_with_limit(text, GRID_PREVIEW_BYTES)
}

pub(super) fn grid_prefix(text: &str) -> &str {
    crate::ui::preview::single_line_prefix(text, GRID_PREVIEW_BYTES)
}

const CACHE_BYTES: usize = 64 * 1024 * 1024;

/// A cached cell can contain null or text (including an empty string).
/// The outer Option on cache lookups signals an unavailable block or position.
#[derive(Debug, PartialEq, Eq)]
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

enum BlockText {
    Ready {
        segment: FormattedColumnSegment,
        visible: Vec<OnceCell<SharedString>>,
    },
    Failed(gewu_core::Error),
}

struct Block {
    text: BlockText,
    tick: u64,
    budget: usize,
}

impl Block {
    fn new(text: gewu_core::Result<FormattedColumnSegment>, tick: u64) -> Self {
        match text {
            Ok(segment) => {
                let len = segment.row_count();
                let visible = (0..len).map(|_| OnceCell::new()).collect();
                // Reserve the native text and one owned copy, including a possible preview
                // ellipsis.
                let budget = 2 * segment.text_bytes()
                    + len as usize
                        * (size_of::<OnceCell<SharedString>>() + size_of::<u32>() + 1 + "…".len());
                Self {
                    text: BlockText::Ready { segment, visible },
                    tick,
                    budget,
                }
            }
            Err(error) => Self {
                budget: size_of::<gewu_core::Error>(),
                text: BlockText::Failed(error),
                tick,
            },
        }
    }

    fn preview(&self, row: u32) -> Option<CellValue> {
        match &self.text {
            BlockText::Ready {
                segment, visible, ..
            } => {
                let rendered = visible.get(row as usize)?;
                Some(match segment.cell(row) {
                    None => CellValue::Null,
                    Some(text) => CellValue::Text(
                        rendered
                            .get_or_init(|| {
                                if segment.is_truncated(row) {
                                    format!("{}…", grid_prefix(text)).into()
                                } else {
                                    preview(text)
                                }
                            })
                            .clone(),
                    ),
                })
            }
            BlockText::Failed(_) => None,
        }
    }
}

pub(super) struct DisplayCache {
    view: Arc<OrderedView>,
    blocks: HashMap<(ColumnId, u64), Block>,
    bytes: usize,
    tick: u64,
}

impl DisplayCache {
    pub(super) fn new(view: Arc<OrderedView>) -> Self {
        Self {
            view,
            blocks: HashMap::new(),
            bytes: 0,
            tick: 0,
        }
    }

    /// Format missing blocks and keep the visible working set resident. Returns the error of
    /// a visible block that could not be formatted.
    pub(super) fn prefetch(
        &mut self,
        columns: impl IntoIterator<Item = ColumnId>,
        rows: Range<u64>,
    ) -> Option<&gewu_core::Error> {
        self.tick += 1;
        if rows.is_empty() {
            return None;
        }
        let mut failed = None;
        let blocks = rows.start / BLOCK_ROWS..=(rows.end - 1) / BLOCK_ROWS;
        for column in columns {
            for block in blocks.clone() {
                let key = (column, block);
                let entry = self.blocks.entry(key).or_insert_with(|| {
                    let cells = Block::new(
                        self.view.preview_column(
                            key.0,
                            gewu_core::ViewRow(block * BLOCK_ROWS),
                            BLOCK_ROWS as u32,
                            GRID_PREVIEW_BYTES,
                        ),
                        self.tick,
                    );
                    self.bytes = self.bytes.saturating_add(cells.budget);
                    cells
                });
                entry.tick = self.tick;
                if failed.is_none() && matches!(entry.text, BlockText::Failed(_)) {
                    failed = Some(key);
                }
            }
        }
        if self.bytes > CACHE_BYTES {
            let mut old: Vec<_> = self
                .blocks
                .iter()
                .filter(|(_, v)| v.tick != self.tick)
                .map(|(&key, v)| (v.tick, key))
                .collect();
            old.sort_unstable();
            for (_, key) in old {
                if self.bytes <= CACHE_BYTES / 2 {
                    break;
                }
                if let Some(block) = self.blocks.remove(&key) {
                    self.bytes -= block.budget;
                }
            }
        }
        // Eviction only removes blocks outside this working set.
        match &self.blocks.get(&failed?)?.text {
            BlockText::Failed(error) => Some(error),
            BlockText::Ready { .. } => None,
        }
    }

    /// Only a detail, copy or accessibility request reads past the cached prefix. Avoid
    /// retaining a full value per row when a large dictionary entry occurs many times.
    pub(super) fn cell(&self, id: ColumnId, row: ViewRow) -> Option<CellValue> {
        let (key, offset) = block_of(id, row);
        let block = self.blocks.get(&key)?;
        let BlockText::Ready { segment, .. } = &block.text else {
            return None;
        };
        if segment.is_truncated(offset) {
            let full = self.view.format_column(id, row, 1).ok()?;
            return Some(CellValue::Text(SharedString::new(full.cell(0)?)));
        }
        if let Some(text) = segment.cell(offset)
            && grid_prefix(text).len() != text.len()
        {
            return Some(CellValue::Text(SharedString::new(text)));
        }
        block.preview(offset)
    }

    /// Text already available for Find. Null and unavailable cells have no literal hits.
    pub(super) fn cached_cell_text(&self, id: ColumnId, row: ViewRow) -> Option<(&str, bool)> {
        let (key, relative) = block_of(id, row);
        let block = self.blocks.get(&key)?;
        match &block.text {
            BlockText::Ready { segment, .. } => {
                Some((segment.cell(relative)?, segment.is_truncated(relative)))
            }
            BlockText::Failed(_) => None,
        }
    }

    pub(super) fn cell_preview(&self, id: ColumnId, row: ViewRow) -> Option<CellValue> {
        let (key, offset) = block_of(id, row);
        self.blocks.get(&key)?.preview(offset)
    }
}

fn block_of(id: ColumnId, ViewRow(row): ViewRow) -> ((ColumnId, u64), u32) {
    ((id, row / BLOCK_ROWS), (row % BLOCK_ROWS) as u32)
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
