//! Every key binding, collected in one place like the built-in palettes. A shortcut names its
//! keys with `secondary-` for the platform's primary modifier: Command on macOS, Control
//! elsewhere. [`common`] holds the shortcuts every platform shares, and [`macos`] and [`linux`]
//! add the window and application conventions of their desktops.
use std::rc::Rc;

use gpui_kit::{Action, App, KeyBinding, KeyBindingContextPredicate, OperatingSystem};

mod common;
mod linux;
mod macos;

/// The key contexts that scope shortcuts to the part of a window holding focus.
pub(crate) mod context {
    /// A document window.
    pub(crate) const DOCUMENT: &str = "GewuDocument";
    /// The focused table grid.
    pub(crate) const GRID: &str = "GewuGrid";
    /// The focused scatter plot.
    pub(crate) const SCATTER: &str = "GewuScatter";
    /// The focused range histogram in the filter editor.
    pub(crate) const HISTOGRAM: &str = "GewuHistogram";
    /// A row in a list that the keyboard reorders: a sort rule or a column.
    pub(crate) const RULE: &str = "GewuRule";
}

/// One key binding. `context` limits it to focus inside that key context; `None` applies
/// everywhere in the app.
pub(crate) struct Shortcut {
    pub keys: &'static str,
    pub action: Box<dyn Action>,
    pub context: Option<&'static str>,
}

impl Shortcut {
    pub(crate) fn new(
        keys: &'static str,
        action: impl Action,
        context: impl Into<Option<&'static str>>,
    ) -> Self {
        Self {
            keys,
            action: Box::new(action),
            context: context.into(),
        }
    }
}

/// The shortcuts of `os`. Windows and the BSDs follow the Linux conventions until they get
/// their own table.
pub(crate) fn default_for(os: OperatingSystem) -> Vec<Shortcut> {
    let mut shortcuts = common::shortcuts();
    shortcuts.extend(match os {
        OperatingSystem::Mac => macos::shortcuts(),
        _ => linux::shortcuts(),
    });
    shortcuts
}

/// Bind the host platform's shortcuts.
///
/// # Panics
///
/// If a table holds a keystroke or context that does not parse; `tests` parses every table on
/// every platform.
#[allow(
    clippy::expect_used,
    reason = "the tables are static, and the tests parse them for every desktop"
)]
pub(crate) fn init(cx: &mut App) {
    // The component library's debug inspector claims this chord globally, including inside a grid.
    #[cfg(all(debug_assertions, target_os = "macos"))]
    cx.bind_keys([KeyBinding::new(
        "cmd-alt-i",
        gpui_kit::Unbind(gpui_kit::component::ToggleInspector.name().into()),
        None,
    )]);
    let bindings: Vec<_> = default_for(cx.platform_info().os)
        .into_iter()
        .map(|shortcut| {
            let context = shortcut.context.map(|context| {
                Rc::new(KeyBindingContextPredicate::parse(context).expect("key context parses"))
            });
            KeyBinding::load(shortcut.keys, shortcut.action, context, false, None, cx)
                .expect("shortcut keys parse")
        })
        .collect();
    cx.bind_keys(bindings);
}

#[cfg(test)]
mod tests;
