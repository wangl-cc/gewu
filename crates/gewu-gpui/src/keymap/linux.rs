//! Linux desktop conventions. The window manager minimizes and hides windows, and the desktop
//! claims Ctrl-Alt-L, so Clear All Filters keeps only Ctrl-Shift-L.
use super::Shortcut;
use crate::shell::ToggleFullScreen;

pub(super) fn shortcuts() -> Vec<Shortcut> {
    vec![Shortcut::new("f11", ToggleFullScreen, None)]
}
