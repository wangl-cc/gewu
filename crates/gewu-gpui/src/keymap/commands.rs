//! Public command identifiers are independent of GPUI's internal action names.
//! A command can have no default on a desktop and still be configurable there.
use gpui_kit::{
    Action, OperatingSystem,
    base::{actions::Cancel, input},
};

use super::{Shortcut, context::*};
use crate::{actions::*, shell::*};

pub(super) struct Command {
    pub name: &'static str,
    pub action: &'static dyn Action,
    pub context: Option<&'static str>,
    pub defaults: &'static [&'static str],
}

fn command(
    name: &'static str,
    action: &'static dyn Action,
    context: impl Into<Option<&'static str>>,
    defaults: &'static [&'static str],
) -> Command {
    Command {
        name,
        action,
        context: context.into(),
        defaults,
    }
}

pub(super) fn all(os: OperatingSystem) -> Vec<Command> {
    // Linux desktops reserve Ctrl-Alt-L for locking the screen.
    let mac = os == OperatingSystem::Mac;
    let clear: &[&str] = if mac {
        &["secondary-shift-l", "cmd-alt-l"]
    } else {
        &["secondary-shift-l"]
    };
    let fullscreen: &[&str] = if mac { &["ctrl-cmd-f"] } else { &["f11"] };
    let mut commands = vec![
        command("input::SelectAll", &input::SelectAll, GRID, &[
            "secondary-a",
        ]),
        command("input::Copy", &input::Copy, GRID, &["secondary-c"]),
        command("gewu::FilterSelection", &FilterSelection, GRID, &[
            "secondary-alt-shift-l",
        ]),
        command("gewu::ClearFilters", &ClearFilters, DOCUMENT, clear),
        command("gewu::EditFilter", &EditFilter, DOCUMENT, &[
            "secondary-alt-f",
        ]),
        command(
            "gewu::AnalyzeSelectedColumn",
            &AnalyzeSelectedColumn,
            DOCUMENT,
            &["secondary-alt-i"],
        ),
        command("gewu::ToggleRowNumbers", &ToggleRowNumbers, DOCUMENT, &[
            "secondary-alt-r",
        ]),
        command("input::Search", &Find, DOCUMENT, &["secondary-f"]),
        command("gewu::FindNext", &FindNext, DOCUMENT, &["secondary-g"]),
        command("gewu::FindPrevious", &FindPrevious, DOCUMENT, &[
            "secondary-shift-g",
        ]),
        // Route every binding through the focused component before the document fallback.
        command("input::Escape", &Cancel, DOCUMENT, &["escape"]),
        command("gewu::ExportTable", &ExportTable, DOCUMENT, &[
            "secondary-shift-e",
        ]),
        command("gewu::PreviousPoint", &PreviousPoint, SCATTER, &["left"]),
        command("gewu::NextPoint", &NextPoint, SCATTER, &["right"]),
        command("gewu::RevealPoint", &RevealPoint, SCATTER, &[
            "enter", "space",
        ]),
        command("gewu::PreviousBin", &PreviousBin, HISTOGRAM, &["left"]),
        command("gewu::NextBin", &NextBin, HISTOGRAM, &["right"]),
        command("gewu::FirstBin", &FirstBin, HISTOGRAM, &["home"]),
        command("gewu::LastBin", &LastBin, HISTOGRAM, &["end"]),
        command("gewu::ChooseBin", &ChooseBin, HISTOGRAM, &[
            "space", "enter",
        ]),
        command("gewu::ExtendToBin", &ExtendToBin, HISTOGRAM, &[
            "shift-space",
            "shift-enter",
        ]),
        command("gewu::MoveRuleEarlier", &MoveRuleEarlier, RULE, &["alt-up"]),
        command("gewu::MoveRuleLater", &MoveRuleLater, RULE, &["alt-down"]),
        command("gewu::OpenFiles", &OpenFiles, None, &["secondary-o"]),
        command("gewu::GetInfo", &GetInfo, None, &["secondary-i"]),
        command("gewu::Preferences", &Preferences, None, &["secondary-,"]),
        command("gewu::CloseWindow", &CloseWindow, None, &["secondary-w"]),
        command("gewu::Quit", &Quit, None, &["secondary-q"]),
        command(
            "gewu::ToggleFullScreen",
            &ToggleFullScreen,
            None,
            fullscreen,
        ),
        command(
            "gewu::MinimizeWindow",
            &MinimizeWindow,
            None,
            if mac { &["cmd-m"] } else { &[] },
        ),
    ];
    if mac {
        commands.extend([
            command("gewu::HideGewu", &HideGewu, None, &["cmd-h"]),
            command("gewu::HideOthers", &HideOthers, None, &["cmd-alt-h"]),
        ]);
    }
    commands
}

/// Grid motion carries a direction and selection mode. Its keys are fixed.
pub(super) fn navigation() -> Vec<Shortcut> {
    let mut shortcuts = Vec::new();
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
