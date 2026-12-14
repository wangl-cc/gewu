//! Commands of documents, tables and panels. [`crate::keymap`] binds their keys.
use gewu_core::{ColumnId, ViewRow};
use gpui_kit::Action;

gpui_kit::actions!(gewu, [
    FilterSelection,
    ClearFilters,
    Find,
    DismissPanelOrFind,
    FindNext,
    FindPrevious,
    AnalyzeSelectedColumn,
    ShowChartInspector,
    ToggleRowNumbers,
    ShowInspector,
    EditFilter,
    ManageColumns,
    EditSort,
    ExportTable,
    PreviousPoint,
    NextPoint,
    RevealPoint,
    ClearSorting,
    MoveRuleEarlier,
    MoveRuleLater,
    PreviousBin,
    NextBin,
    FirstBin,
    LastBin,
    ChooseBin,
    ExtendToBin
]);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Motion {
    #[default]
    Up,
    Down,
    Left,
    Right,
    FirstRow,
    LastRow,
    FirstColumn,
    LastColumn,
    PageUp,
    PageDown,
}

#[derive(Action, Clone, Debug, Default, PartialEq, Eq)]
#[action(namespace = gewu, no_json)]
pub(crate) struct Navigate {
    pub motion: Motion,
    pub extend: bool,
}

/// Context-menu commands on the column or cell the menu was opened on.
#[derive(Action, Clone, Debug, PartialEq, Eq)]
#[action(namespace = gewu, no_json)]
pub(crate) struct SortColumn {
    pub column: ColumnId,
    pub descending: bool,
}

#[derive(Action, Clone, Debug, PartialEq, Eq)]
#[action(namespace = gewu, no_json)]
pub(crate) struct ClearColumnSort {
    pub column: ColumnId,
}

#[derive(Action, Clone, Debug, PartialEq, Eq)]
#[action(namespace = gewu, no_json)]
pub(crate) struct FilterColumn {
    pub column: ColumnId,
}

#[derive(Action, Clone, Debug, PartialEq, Eq)]
#[action(namespace = gewu, no_json)]
pub(crate) struct ClearColumnFilter {
    pub column: ColumnId,
}

#[derive(Action, Clone, Debug, PartialEq, Eq)]
#[action(namespace = gewu, no_json)]
pub(crate) struct AnalyzeColumn {
    pub column: ColumnId,
}

#[derive(Action, Clone, Debug, PartialEq, Eq)]
#[action(namespace = gewu, no_json)]
pub(crate) struct HideColumn {
    pub column: ColumnId,
}

#[derive(Action, Clone, Debug, PartialEq, Eq)]
#[action(namespace = gewu, no_json)]
pub(crate) struct CopyCell {
    pub row: ViewRow,
    pub column: ColumnId,
}

#[derive(Action, Clone, Debug, PartialEq, Eq)]
#[action(namespace = gewu, no_json)]
pub(crate) struct ViewCell {
    pub row: ViewRow,
    pub column: ColumnId,
}

#[derive(Action, Clone, Debug, Default, PartialEq, Eq)]
#[action(namespace = gewu, no_json)]
pub(crate) struct RevealScatterPoint {
    pub chart: gpui_kit::EntityId,
    pub source_row: gewu_core::SourceRow,
}
