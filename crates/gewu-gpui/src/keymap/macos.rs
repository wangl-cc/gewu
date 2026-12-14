//! macOS application and window menu conventions.
use super::{Shortcut, context::*};
use crate::{actions::*, shell::*};

pub(super) fn shortcuts() -> Vec<Shortcut> {
    vec![
        Shortcut::new("cmd-alt-l", ClearFilters, DOCUMENT),
        Shortcut::new("cmd-m", MinimizeWindow, None),
        Shortcut::new("ctrl-cmd-f", ToggleFullScreen, None),
        Shortcut::new("cmd-h", HideGewu, None),
        Shortcut::new("cmd-alt-h", HideOthers, None),
    ]
}
