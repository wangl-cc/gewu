//! Shortcuts shared by every platform, written with `secondary-` for the primary modifier.
use gpui_kit::base::input;

use super::{Shortcut, context::*};
use crate::{actions::*, shell::*};

pub(super) fn shortcuts() -> Vec<Shortcut> {
    let mut shortcuts = vec![
        Shortcut::new("secondary-a", input::SelectAll, GRID),
        Shortcut::new("secondary-c", input::Copy, GRID),
        Shortcut::new("secondary-alt-shift-l", FilterSelection, GRID),
        Shortcut::new("secondary-shift-l", ClearFilters, DOCUMENT),
        Shortcut::new("secondary-alt-f", EditFilter, DOCUMENT),
        Shortcut::new("secondary-alt-i", AnalyzeSelectedColumn, DOCUMENT),
        Shortcut::new("secondary-alt-r", ToggleRowNumbers, DOCUMENT),
        Shortcut::new("secondary-f", input::Search, DOCUMENT),
        Shortcut::new("secondary-g", FindNext, DOCUMENT),
        Shortcut::new("secondary-shift-g", FindPrevious, DOCUMENT),
        Shortcut::new("escape", input::Escape, DOCUMENT),
        Shortcut::new("secondary-shift-e", ExportTable, DOCUMENT),
        Shortcut::new("left", PreviousPoint, SCATTER),
        Shortcut::new("right", NextPoint, SCATTER),
        Shortcut::new("enter", RevealPoint, SCATTER),
        Shortcut::new("space", RevealPoint, SCATTER),
        Shortcut::new("left", PreviousBin, HISTOGRAM),
        Shortcut::new("right", NextBin, HISTOGRAM),
        Shortcut::new("home", FirstBin, HISTOGRAM),
        Shortcut::new("end", LastBin, HISTOGRAM),
        Shortcut::new("space", ChooseBin, HISTOGRAM),
        Shortcut::new("enter", ChooseBin, HISTOGRAM),
        Shortcut::new("shift-space", ExtendToBin, HISTOGRAM),
        Shortcut::new("shift-enter", ExtendToBin, HISTOGRAM),
        Shortcut::new("alt-up", MoveRuleEarlier, RULE),
        Shortcut::new("alt-down", MoveRuleLater, RULE),
        Shortcut::new("secondary-o", OpenFiles, None),
        Shortcut::new("secondary-i", GetInfo, None),
        Shortcut::new("secondary-,", Preferences, None),
        Shortcut::new("secondary-w", CloseWindow, None),
        Shortcut::new("secondary-q", Quit, None),
    ];
    for (key, shifted, motion) in [
        ("up", "shift-up", Motion::Up),
        ("down", "shift-down", Motion::Down),
        ("left", "shift-left", Motion::Left),
        ("right", "shift-right", Motion::Right),
        ("home", "shift-home", Motion::FirstRow),
        ("secondary-up", "shift-secondary-up", Motion::FirstRow),
        ("end", "shift-end", Motion::LastRow),
        ("secondary-down", "shift-secondary-down", Motion::LastRow),
        (
            "secondary-left",
            "shift-secondary-left",
            Motion::FirstColumn,
        ),
        (
            "secondary-right",
            "shift-secondary-right",
            Motion::LastColumn,
        ),
        ("pageup", "shift-pageup", Motion::PageUp),
        ("pagedown", "shift-pagedown", Motion::PageDown),
    ] {
        for (keys, extend) in [(key, false), (shifted, true)] {
            shortcuts.push(Shortcut::new(keys, Navigate { motion, extend }, GRID));
        }
    }
    shortcuts
}
