//! The table's data: the query session over the displayed view, the visible columns and the
//! cache of display text.
//!
//! Display text is formatted by Core per (column, 64-row block) and cached as
//! a native column segment. Only visible cells acquire owned GPUI text; it is reused
//! on subsequent frames. Installing a new displayed view invalidates the blocks.

use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

pub use gewu_app::{AppliedView, TableQuery};
use gewu_app::{QueryCompletion, QueryJob, QueryResult, QuerySession};
use gewu_core::{ColumnId, Dataset, FormattedColumnSegment, OrderedView, ValueCategory};
use gpui_kit::SharedString;

use super::{
    columns::{ColumnEdit, ColumnUpdate, VisibleCol},
    selection::{Cell, Selection},
};

pub(super) const BLOCK_ROWS: u64 = 64;
pub(crate) const GRID_PREVIEW_BYTES: usize = 1024;

/// The grid shapes a single line. Keep the complete engine text available for details and copy.
pub(crate) fn preview(text: &str) -> SharedString {
    preview_with_limit(text, GRID_PREVIEW_BYTES)
}

pub(crate) fn preview_with_limit(text: &str, max_bytes: usize) -> SharedString {
    let prefix = single_line_prefix(text, max_bytes);
    if prefix.len() == text.len() {
        SharedString::new(text)
    } else {
        format!("{prefix}…").into()
    }
}

/// Characters that end a line of text.
const LINE_BREAKS: [char; 5] = ['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}'];

/// Whether the grid shows `text` in full on one line.
pub(crate) fn fits_one_line(text: &str) -> bool {
    text.len() <= GRID_PREVIEW_BYTES && !text.contains(LINE_BREAKS)
}

pub(crate) fn single_line_prefix(text: &str, max_bytes: usize) -> &str {
    let limit = text.floor_char_boundary(text.len().min(max_bytes));
    let end = text[..limit].find(LINE_BREAKS).unwrap_or(limit);
    &text[..end]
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
        originals: Vec<Option<SharedString>>,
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
                    text: BlockText::Ready {
                        segment,
                        visible,
                        originals: Vec::new(),
                    },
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
                    Some(text) => CellValue::Text(rendered.get_or_init(|| preview(text)).clone()),
                })
            }
            BlockText::Failed(_) => None,
        }
    }

    fn full_text(&mut self, row: u32) -> Option<CellValue> {
        let BlockText::Ready {
            segment,
            visible,
            originals,
        } = &mut self.text
        else {
            return None;
        };
        let index = row as usize;
        let rendered = visible.get(index)?;
        let Some(text) = segment.cell(row) else {
            return Some(CellValue::Null);
        };
        let shown = rendered.get_or_init(|| preview(text));
        if shown.as_ref() == text {
            return Some(CellValue::Text(shown.clone()));
        }
        if originals.is_empty() {
            originals.resize(visible.len(), None);
            self.budget += originals.capacity() * size_of::<Option<SharedString>>();
        }
        let original = originals[index]
            .get_or_insert_with(|| {
                // The full copy was reserved at block creation. Also retain the truncated
                // preview.
                self.budget += shown.len();
                SharedString::new(text)
            })
            .clone();
        Some(CellValue::Text(original))
    }
}

/// Conditions a hide would remove from either the displayed result or the latest request.
pub(super) struct Conditions {
    pub filtered: HashSet<ColumnId>,
    pub sorted: HashSet<ColumnId>,
}

impl Conditions {
    pub fn any(&self) -> bool {
        !self.filtered.is_empty() || !self.sorted.is_empty()
    }
}

/// A hide can require a query before the visible order may change.
pub(super) enum ColumnOutcome {
    Waiting(Option<QueryJob>),
    Changed(ColumnUpdate),
    Unchanged,
}

pub(crate) struct TableData {
    queries: QuerySession,
    pending_hides: HashSet<ColumnId>,
    pub(super) columns: crate::table::columns::TableColumns,
    cache: HashMap<(ColumnId, u64), Block>,
    cache_bytes: usize,
    tick: u64,
}

impl TableData {
    #[cfg(test)]
    pub(super) fn open(path: &str) -> gewu_core::Result<Self> {
        Ok(Self::from_dataset(Arc::new(Dataset::open(path)?)))
    }

    pub(crate) fn from_dataset(dataset: Arc<Dataset>) -> Self {
        let columns = crate::table::columns::TableColumns::new(dataset.column_infos());
        Self {
            queries: QuerySession::new(AppliedView::new(dataset)),
            pending_hides: HashSet::new(),
            columns,
            cache: HashMap::new(),
            cache_bytes: 0,
            tick: 0,
        }
    }

    pub(super) fn display_cell(&self, row: gewu_core::ViewRow, id: ColumnId) -> Option<Cell> {
        let column = self.columns.position(id)?;
        (row.0 < self.row_count()).then_some(Cell { row, column })
    }

    pub(super) fn source_row_count(&self) -> usize {
        self.queries.displayed().dataset().n_rows()
    }

    pub(super) fn row_count(&self) -> u64 {
        self.view().row_count()
    }

    pub(super) fn is_number(&self, column: VisibleCol) -> bool {
        self.columns[column].value_category == ValueCategory::Number
    }

    fn clear_cache(&mut self) {
        self.cache.clear();
        self.cache_bytes = 0;
    }

    pub(super) fn snapshot(&self) -> AppliedView {
        self.queries.displayed().clone()
    }

    /// Query that produced the currently displayed rows.
    pub(super) fn applied_query(&self) -> &TableQuery {
        self.queries.displayed().query()
    }

    /// Latest submitted filters and sorts, including edits still running or queued.
    pub(super) fn requested_query(&self) -> &TableQuery {
        self.queries.requested()
    }

    pub(super) fn view(&self) -> &Arc<OrderedView> {
        self.queries.displayed().view()
    }

    pub(super) fn queries(&self) -> &QuerySession {
        &self.queries
    }

    pub(super) fn edit_query(&mut self, edit: impl FnOnce(&mut TableQuery)) -> Option<QueryJob> {
        self.queries.edit(edit)
    }

    pub(super) fn conditions_on(&self, ids: &HashSet<ColumnId>) -> Conditions {
        let queries = [self.applied_query(), self.requested_query()];
        Conditions {
            filtered: queries
                .iter()
                .flat_map(|q| q.filters.iter().map(|f| f.column))
                .filter(|id| ids.contains(id))
                .collect(),
            sorted: queries
                .iter()
                .flat_map(|q| q.sorts.iter().map(|s| s.column))
                .filter(|id| ids.contains(id))
                .collect(),
        }
    }

    pub(super) fn edit_columns(
        &mut self,
        edit: ColumnEdit,
        selection: Option<&Selection>,
    ) -> ColumnOutcome {
        match &edit {
            ColumnEdit::Show(ids) => self.pending_hides.retain(|id| !ids.contains(id)),
            ColumnEdit::Hide(ids) if self.conditions_on(ids).any() => {
                self.pending_hides.extend(ids);
                let job = self.edit_query(|query| {
                    query.filters.retain(|f| !ids.contains(&f.column));
                    query.sorts.retain(|s| !ids.contains(&s.column));
                });
                return ColumnOutcome::Waiting(job);
            }
            _ => {}
        }
        self.columns
            .edit(edit, selection)
            .map_or(ColumnOutcome::Unchanged, ColumnOutcome::Changed)
    }

    /// Commit pending hides only when the latest query settles. Returning to the displayed
    /// query can still complete a hide. A restored condition keeps its column visible.
    pub(super) fn finish_query(
        &mut self,
        completed: QueryResult,
        selection: Option<&Selection>,
    ) -> (QueryCompletion, Option<ColumnUpdate>) {
        let completion = self.queries.finish(completed);
        let selection = match completion {
            QueryCompletion::Run(_) | QueryCompletion::Ignored => return (completion, None),
            QueryCompletion::Failed => {
                self.pending_hides.clear();
                return (completion, None);
            }
            QueryCompletion::Installed => {
                self.clear_cache();
                None // Selection coordinates belong to the old row order.
            }
            QueryCompletion::Reverted => selection,
        };
        let query = self.queries.displayed().query();
        let mut ids = std::mem::take(&mut self.pending_hides);
        if ids.is_empty() {
            return (completion, None);
        }
        for id in query
            .filters
            .iter()
            .map(|f| f.column)
            .chain(query.sorts.iter().map(|s| s.column))
        {
            ids.remove(&id);
        }
        let update = self.columns.edit(ColumnEdit::Hide(ids), selection);
        (completion, update)
    }

    /// Format missing blocks and keep the visible working set resident. Returns the error of
    /// a visible block that could not be formatted.
    pub(super) fn prefetch(
        &mut self,
        columns: impl IntoIterator<Item = VisibleCol>,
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
                let key = (self.columns[column].id, block);
                let entry = self.cache.entry(key).or_insert_with(|| {
                    let cells = Block::new(
                        self.queries.displayed().view().format_column(
                            key.0,
                            gewu_core::ViewRow(block * BLOCK_ROWS),
                            BLOCK_ROWS as u32,
                        ),
                        self.tick,
                    );
                    self.cache_bytes = self.cache_bytes.saturating_add(cells.budget);
                    cells
                });
                entry.tick = self.tick;
                if failed.is_none() && matches!(entry.text, BlockText::Failed(_)) {
                    failed = Some(key);
                }
            }
        }
        if self.cache_bytes > CACHE_BYTES {
            let mut old: Vec<_> = self
                .cache
                .iter()
                .filter(|(_, v)| v.tick != self.tick)
                .map(|(&key, v)| (v.tick, key))
                .collect();
            old.sort_unstable();
            for (_, key) in old {
                if self.cache_bytes <= CACHE_BYTES / 2 {
                    break;
                }
                if let Some(block) = self.cache.remove(&key) {
                    self.cache_bytes -= block.budget;
                }
            }
        }
        // Eviction only removes blocks outside this working set.
        match &self.cache.get(&failed?)?.text {
            BlockText::Failed(error) => Some(error),
            BlockText::Ready { .. } => None,
        }
    }

    /// Full cached value for details, copy and accessibility.
    pub(super) fn cell(&mut self, cell: Cell) -> Option<CellValue> {
        let (key, offset) = self.block_of(cell)?;
        let block = self.cache.get_mut(&key)?;
        let before = block.budget;
        let text = block.full_text(offset);
        self.cache_bytes += block.budget - before;
        text
    }

    /// Borrow the original for Find. Null and unavailable cells have no text to highlight.
    pub(super) fn cached_cell_text(&self, cell: Cell) -> Option<&str> {
        let (key, relative) = self.block_of(cell)?;
        let block = self.cache.get(&key)?;
        match &block.text {
            BlockText::Ready { segment, .. } => segment.cell(relative),
            BlockText::Failed(_) => None,
        }
    }

    pub(super) fn cell_preview(&self, cell: Cell) -> Option<CellValue> {
        let (key, offset) = self.block_of(cell)?;
        self.cache.get(&key)?.preview(offset)
    }

    /// The cache key of the block holding `cell`, and the cell's offset in it.
    fn block_of(&self, cell: Cell) -> Option<((ColumnId, u64), u32)> {
        let id = self.columns.get(cell.column)?.id;
        let row = cell.row.0;
        Some(((id, row / BLOCK_ROWS), (row % BLOCK_ROWS) as u32))
    }
}

#[cfg(test)]
#[path = "data_tests.rs"]
mod tests;
