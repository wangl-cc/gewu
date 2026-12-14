use std::collections::HashMap;

use gpui_kit::{Action, KeyBindingContextPredicate, Keystroke, OperatingSystem};

use super::{Shortcut, default_for};
use crate::shell::{HideGewu, HideOthers, MinimizeWindow};

const DESKTOPS: [OperatingSystem; 3] = [
    OperatingSystem::Mac,
    OperatingSystem::Linux,
    OperatingSystem::Windows,
];

/// Desktops whose primary modifier is Control. Their desktops reserve Super for themselves.
const CONTROL_DESKTOPS: [OperatingSystem; 2] = [OperatingSystem::Linux, OperatingSystem::Windows];

fn keystrokes(shortcut: &Shortcut, os: OperatingSystem) -> Vec<Keystroke> {
    shortcut
        .keys
        .split_whitespace()
        .map(|keystroke| {
            Keystroke::parse_with_os(keystroke, os)
                .unwrap_or_else(|_| panic!("{:?}: {} parses", os, shortcut.keys))
        })
        .collect()
}

fn uses_super(shortcut: &Shortcut, os: OperatingSystem) -> bool {
    keystrokes(shortcut, os)
        .iter()
        .any(|keystroke| keystroke.modifiers.platform)
}

/// macOS application and window menu commands that other desktops leave to the window manager.
fn mac_only(action: &dyn Action) -> bool {
    [&HideGewu as &dyn Action, &HideOthers, &MinimizeWindow]
        .iter()
        .any(|command| command.partial_eq(action))
}

#[test]
fn every_shortcut_parses_on_every_desktop() {
    for os in DESKTOPS {
        for shortcut in default_for(os) {
            keystrokes(&shortcut, os);
            if let Some(context) = shortcut.context {
                KeyBindingContextPredicate::parse(context).unwrap();
            }
        }
    }
}

#[test]
fn a_key_runs_at_most_one_command_in_each_context() {
    for os in DESKTOPS {
        let mut bound = HashMap::new();
        for shortcut in default_for(os) {
            let previous = bound.insert(
                (shortcut.context, keystrokes(&shortcut, os)),
                shortcut.action.name(),
            );
            assert_eq!(
                previous,
                None,
                "{os:?}: {} in {:?} also runs {}",
                shortcut.keys,
                shortcut.context,
                shortcut.action.name()
            );
        }
    }
}

#[test]
fn control_desktops_reach_every_command_without_super() {
    let mac = default_for(OperatingSystem::Mac);
    for os in CONTROL_DESKTOPS {
        let shortcuts = default_for(os);
        for shortcut in &shortcuts {
            assert!(
                !uses_super(shortcut, os),
                "{os:?}: {} uses Super",
                shortcut.keys
            );
        }
        for command in mac.iter().filter(|command| !mac_only(&*command.action)) {
            assert!(
                shortcuts.iter().any(|shortcut| {
                    shortcut.context == command.context
                        && shortcut.action.partial_eq(&*command.action)
                }),
                "{os:?} has no shortcut for {:?} in {:?}",
                command.action,
                command.context
            );
        }
    }
}

#[test]
fn linux_leaves_chords_the_desktop_reserves() {
    // GNOME and KDE lock the screen with Ctrl-Alt-L and open a terminal with Ctrl-Alt-T.
    let reserved: Vec<_> = ["ctrl-alt-l", "ctrl-alt-t", "ctrl-alt-delete"]
        .into_iter()
        .map(|keys| Keystroke::parse(keys).unwrap())
        .collect();
    for shortcut in default_for(OperatingSystem::Linux) {
        let keys = keystrokes(&shortcut, OperatingSystem::Linux);
        assert!(
            !keys.iter().any(|keystroke| reserved.contains(keystroke)),
            "{} is reserved by the desktop",
            shortcut.keys
        );
    }
}
