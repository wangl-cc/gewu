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

use gpui_kit::{Action, Keystroke, OperatingSystem};
use serde::Deserialize;

use super::{DESKTOPS, Shortcut, default_for};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub(crate) struct CustomKeys(BTreeMap<String, Vec<String>>);

/// Why an entry, or the whole file, was not used. Gewu keeps the default keys in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Problem {
    /// The file exists but could not be read or is not a JSON object of key lists.
    Unreadable(String),
    UnknownCommand(String),
    /// The command needs arguments that a name alone cannot carry, such as grid navigation.
    NotCustomizable(String),
    InvalidKeys {
        command: String,
        keys: String,
    },
    /// Another entry already chose these keys in the same context; the earlier entry keeps them.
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
            Self::KeysTaken { command, keys, by } => {
                write!(f, "{command}: \"{keys}\" is already chosen for {by}")
            }
        }
    }
}

/// Where a binding applies and the keystrokes that trigger it.
type BindingKey = (Option<&'static str>, Vec<Keystroke>);

/// A command that a name can address: one action in one key context on every desktop.
struct Command {
    action: Box<dyn Action>,
    context: Option<&'static str>,
}

/// The commands of every desktop's default table, by name. `None` marks a name that stands for
/// several actions or contexts.
fn commands() -> BTreeMap<&'static str, Option<Command>> {
    let mut commands: BTreeMap<&'static str, Option<Command>> = BTreeMap::new();
    for shortcut in DESKTOPS.into_iter().flat_map(default_for) {
        let name = shortcut.action.name();
        match commands.get(name) {
            None => {
                commands.insert(
                    name,
                    Some(Command {
                        action: shortcut.action,
                        context: shortcut.context,
                    }),
                );
            }
            Some(Some(known))
                if known.context == shortcut.context
                    && known.action.partial_eq(&*shortcut.action) => {}
            Some(_) => {
                commands.insert(name, None);
            }
        }
    }
    commands
}

/// The names `keymap.json` accepts.
#[cfg(test)]
pub(crate) fn command_names() -> Vec<&'static str> {
    commands()
        .into_iter()
        .filter_map(|(name, command)| command.map(|_| name))
        .collect()
}

fn keystrokes(keys: &str, os: OperatingSystem) -> Option<Vec<Keystroke>> {
    let keystrokes: Option<Vec<_>> = keys
        .split_whitespace()
        .map(|keystroke| Keystroke::parse_with_os(keystroke, os).ok())
        .collect();
    keystrokes.filter(|keystrokes| !keystrokes.is_empty())
}

impl CustomKeys {
    /// The person's `keymap.json`. A missing file means no custom keys.
    pub fn load() -> (Self, Option<Problem>) {
        crate::platform::storage::keymap_path()
            .as_deref()
            .map_or_else(|| (Self::default(), None), Self::load_from)
    }

    pub fn load_from(path: &Path) -> (Self, Option<Problem>) {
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

    /// Replace the defaults of each valid entry with its keys, for `os`.
    pub fn apply(
        &self,
        os: OperatingSystem,
        defaults: Vec<Shortcut>,
    ) -> (Vec<Shortcut>, Vec<Problem>) {
        let commands = commands();
        let mut problems = Vec::new();
        let mut replaced = HashSet::new();
        let mut chosen: Vec<(BindingKey, Shortcut)> = Vec::new();
        for (name, keys) in &self.0 {
            let command = match commands.get(name.as_str()) {
                None => {
                    problems.push(Problem::UnknownCommand(name.clone()));
                    continue;
                }
                Some(None) => {
                    problems.push(Problem::NotCustomizable(name.clone()));
                    continue;
                }
                Some(Some(command)) => command,
            };
            let parsed: Result<Vec<_>, _> = keys
                .iter()
                .map(|keys| {
                    keystrokes(keys, os).ok_or_else(|| Problem::InvalidKeys {
                        command: name.clone(),
                        keys: keys.clone(),
                    })
                })
                .collect();
            match parsed {
                Ok(parsed) => {
                    replaced.insert(name.as_str());
                    for (keys, keystrokes) in keys.iter().zip(parsed) {
                        let key = (command.context, keystrokes);
                        if let Some((_, by)) = chosen.iter().find(|(taken, _)| *taken == key) {
                            problems.push(Problem::KeysTaken {
                                command: name.clone(),
                                keys: keys.clone(),
                                by: by.action.name().to_owned(),
                            });
                            continue;
                        }
                        chosen.push((key, Shortcut {
                            keys: Cow::Owned(keys.clone()),
                            action: command.action.boxed_clone(),
                            context: command.context,
                        }));
                    }
                }
                Err(problem) => problems.push(problem),
            }
        }
        let taken: HashSet<_> = chosen.iter().map(|(key, _)| key.clone()).collect();
        let mut shortcuts: Vec<_> = defaults
            .into_iter()
            .filter(|shortcut| {
                !replaced.contains(shortcut.action.name())
                    && keystrokes(&shortcut.keys, os)
                        .is_none_or(|keys| !taken.contains(&(shortcut.context, keys)))
            })
            .collect();
        shortcuts.extend(chosen.into_iter().map(|(_, shortcut)| shortcut));
        (shortcuts, problems)
    }
}

#[cfg(test)]
#[path = "custom_tests.rs"]
mod tests;
