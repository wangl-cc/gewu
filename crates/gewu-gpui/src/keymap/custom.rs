//! Shortcuts a person chose in `keymap.json`, beside `settings.json`. The file maps a command
//! name, such as `gewu::EditFilter`, to the keys that run it:
//!
//! ```json
//! { "gewu::EditFilter": ["secondary-e"], "gewu::ToggleRowNumbers": [] }
//! ```
//!
//! An entry replaces every default key of that command on this platform, in the same key
//! context. An empty list leaves the command without a shortcut. A chosen key takes over from any
//! other command that used it in the same context. Gewu only reads the file, at launch.
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashSet},
    fmt,
    path::Path,
};

use gpui_kit::{Keystroke, OperatingSystem};
use serde::Deserialize;

use super::{
    Shortcut,
    commands::{self, Command},
    context, keys,
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub(super) struct CustomKeys(BTreeMap<String, Vec<String>>);

/// Why a shortcut, a command entry or the whole file was skipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    /// The file exists but could not be read or is not a JSON object of key lists.
    Unreadable(String),
    UnknownCommand(String),
    /// The command needs arguments that a name alone cannot carry, such as grid navigation.
    NotCustomizable(String),
    InvalidKeys {
        command: String,
        keys: String,
    },
    Reserved(String, String),
    /// The other binding wins an exact or prefix conflict.
    KeysTaken {
        command: String,
        keys: String,
        by: String,
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(reason) => write!(f, "keymap.json could not be read: {reason}"),
            Self::UnknownCommand(command) => write!(f, "{command} is not a command"),
            Self::NotCustomizable(command) => {
                write!(f, "{command} cannot be changed in keymap.json")
            }
            Self::InvalidKeys { command, keys } => {
                write!(f, "{command}: \"{keys}\" is not a valid key sequence")
            }
            Self::Reserved(command, keys) => {
                write!(f, "{command}: {keys} would override grid navigation")
            }
            Self::KeysTaken { command, keys, by } => {
                write!(f, "{command}: \"{keys}\" conflicts with {by}")
            }
        }
    }
}

impl CustomKeys {
    /// The person's `keymap.json`. A missing file means no custom keys.
    pub(super) fn load() -> (Self, Option<Problem>) {
        crate::platform::storage::keymap_path()
            .as_deref()
            .map_or_else(|| (Self::default(), None), Self::load_from)
    }

    fn load_from(path: &Path) -> (Self, Option<Problem>) {
        match std::fs::read(path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(keys) => (keys, None),
                Err(error) => (
                    Self::default(),
                    Some(Problem::Unreadable(error.to_string())),
                ),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (Self::default(), None),
            Err(error) => (
                Self::default(),
                Some(Problem::Unreadable(error.to_string())),
            ),
        }
    }

    /// Resolve explicit choices before filling in defaults. An empty list opts out,
    /// while a nonempty list whose keys were all rejected leaves the defaults intact.
    pub(super) fn apply(&self, os: OperatingSystem) -> (Vec<Shortcut>, Vec<Problem>) {
        let commands = commands::all(os);
        let mut shortcuts = commands::navigation();
        let mut problems = Vec::new();
        let mut chosen = self.choices(&commands, &shortcuts, os, &mut problems);
        let defaults = commands
            .iter()
            .filter(|c| !self.0.get(c.name).is_some_and(Vec::is_empty))
            .flat_map(|command| {
                command
                    .defaults
                    .iter()
                    .map(move |keys| Choice::default_key(command, keys, os))
            })
            .collect::<Vec<_>>();

        // A rejected sequence can restore a default that is itself a prefix of
        // another sequence. Each pass either finishes or removes a choice.
        let replaced = loop {
            let replaced: HashSet<_> = chosen.iter().map(|c| c.command.name).collect();
            let previous = chosen.len();
            chosen.retain(|choice| {
                if let Some(other) = defaults
                    .iter()
                    .find(|d| !replaced.contains(d.command.name) && choice.prefix_conflict(d))
                {
                    problems.push(choice.conflict_with(other));
                    return false;
                }
                true
            });
            if chosen.len() == previous {
                break replaced;
            }
        };

        let remaining = defaults.into_iter().filter(|d| {
            !replaced.contains(d.command.name) && !chosen.iter().any(|c| c.same_binding(d))
        });
        shortcuts.extend(remaining.map(Choice::into_shortcut));
        shortcuts.extend(chosen.into_iter().map(Choice::into_shortcut));
        (shortcuts, problems)
    }

    /// The map's name order and each list's order decide between custom shortcuts.
    fn choices<'a>(
        &self,
        commands: &'a [Command],
        navigation: &[Shortcut],
        os: OperatingSystem,
        problems: &mut Vec<Problem>,
    ) -> Vec<Choice<'a>> {
        let mut chosen: Vec<Choice> = Vec::new();
        for (name, sequences) in &self.0 {
            let Some(command) = commands.iter().find(|c| c.name == name) else {
                problems.push(if name == "gewu::Navigate" {
                    Problem::NotCustomizable(name.clone())
                } else {
                    Problem::UnknownCommand(name.clone())
                });
                continue;
            };
            // A syntax error invalidates the entry as a whole.
            let parsed = sequences
                .iter()
                .map(|s| Choice::parse(command, s, os))
                .collect::<Result<Vec<_>, _>>();
            let candidates = match parsed {
                Ok(parsed) => parsed,
                Err(problem) => {
                    problems.push(problem);
                    continue;
                }
            };
            for candidate in candidates {
                if candidate.shadows_navigation(navigation, os) {
                    problems.push(Problem::Reserved(name.clone(), candidate.keys.into_owned()));
                } else if let Some(winner) = chosen.iter().find(|other| candidate.conflicts(other))
                {
                    problems.push(candidate.conflict_with(winner));
                } else {
                    chosen.push(candidate);
                }
            }
        }

        chosen
    }
}

struct Choice<'a> {
    command: &'a Command,
    keys: Cow<'static, str>,
    strokes: Vec<Keystroke>,
}

impl<'a> Choice<'a> {
    fn parse(command: &'a Command, text: &str, os: OperatingSystem) -> Result<Self, Problem> {
        let strokes = keys::parse(text, os).ok_or_else(|| Problem::InvalidKeys {
            command: command.name.into(),
            keys: text.into(),
        })?;
        Ok(Self {
            command,
            keys: Cow::Owned(text.into()),
            strokes,
        })
    }

    #[allow(
        clippy::expect_used,
        reason = "static default sequences are tested on every desktop"
    )]
    fn default_key(command: &'a Command, text: &'static str, os: OperatingSystem) -> Self {
        Self {
            command,
            keys: Cow::Borrowed(text),
            strokes: keys::parse(text, os).expect("valid default shortcut"),
        }
    }

    fn shadows_navigation(&self, fixed: &[Shortcut], os: OperatingSystem) -> bool {
        matches!(
            self.command.context,
            None | Some(context::DOCUMENT | context::GRID)
        ) && fixed
            .iter()
            .any(|f| Keystroke::parse_with_os(&f.keys, os).as_ref().ok() == self.strokes.first())
    }

    fn same_binding(&self, other: &Self) -> bool {
        self.command.context == other.command.context && self.strokes == other.strokes
    }

    fn prefix_conflict(&self, other: &Self) -> bool {
        let (a, b) = (self.command.context, other.command.context);
        let overlap = a == b
            || [a, b]
                .iter()
                .any(|c| matches!(c, None | Some(context::DOCUMENT)));
        overlap
            && self.strokes.len() != other.strokes.len()
            && (self.strokes.starts_with(&other.strokes)
                || other.strokes.starts_with(&self.strokes))
    }

    fn conflicts(&self, other: &Self) -> bool {
        self.same_binding(other) || self.prefix_conflict(other)
    }

    fn conflict_with(&self, winner: &Self) -> Problem {
        Problem::KeysTaken {
            command: self.command.name.into(),
            keys: self.keys.to_string(),
            by: winner.command.name.into(),
        }
    }

    fn into_shortcut(self) -> Shortcut {
        Shortcut {
            keys: self.keys,
            action: self.command.action.boxed_clone(),
            context: self.command.context,
        }
    }
}

#[cfg(test)]
#[path = "custom_tests.rs"]
mod tests;
