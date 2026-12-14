//! Every key binding, collected in one place like the built-in palettes. A shortcut names its
//! keys with `secondary-` for the platform's primary modifier: Command on macOS, Control
//! elsewhere. [`common`] holds the shortcuts every platform shares, [`macos`] and [`linux`] add
//! the window and application conventions of their desktops, and [`custom`] applies the
//! shortcuts a person chose in `keymap.json`.
use std::{borrow::Cow, rc::Rc};

use gpui_kit::{
    Action, App, KeyBinding, KeyBindingContextPredicate, OperatingSystem, SystemNotification,
};

mod common;
pub(crate) mod custom;
mod keys;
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

/// The desktops Gewu has shortcut tables for.
pub(crate) const DESKTOPS: [OperatingSystem; 3] = [
    OperatingSystem::Mac,
    OperatingSystem::Linux,
    OperatingSystem::Windows,
];

/// One key binding. `context` limits it to focus inside that key context; `None` applies
/// everywhere in the app.
pub(crate) struct Shortcut {
    pub keys: Cow<'static, str>,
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
            keys: Cow::Borrowed(keys),
            action: Box::new(action),
            context: context.into(),
        }
    }
}

/// The default shortcuts of `os`. Windows and the BSDs share the Linux table: they use Control
/// as the primary modifier, F11 for full screen, and leave minimizing and hiding windows to the
/// desktop.
pub(crate) fn default_for(os: OperatingSystem) -> Vec<Shortcut> {
    let mut shortcuts = common::shortcuts();
    shortcuts.extend(match os {
        OperatingSystem::Mac => macos::shortcuts(),
        _ => linux::shortcuts(),
    });
    shortcuts
}

/// Bind the host platform's default shortcuts. Tools, examples and tests use this, so they never
/// read the person's `keymap.json`.
pub(crate) fn init(cx: &mut App) {
    let shortcuts = default_for(cx.platform_info().os);
    bind(shortcuts, cx);
}

/// Bind the host platform's shortcuts with the person's `keymap.json` applied, and report the
/// entries that could not be used.
pub(crate) fn init_with_custom_keys(cx: &mut App) {
    let (custom, unreadable) = custom::CustomKeys::load();
    let mut problems: Vec<_> = unreadable.into_iter().collect();
    problems.extend(install(&custom, cx));
    if !problems.is_empty() {
        let body = problems
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        cx.show_system_notification(SystemNotification {
            tag: "keymap".into(),
            title: "Some shortcuts in keymap.json were ignored".into(),
            body: body.into(),
            actions: Vec::new(),
        });
    }
}

/// Bind the host platform's shortcuts with `custom` applied, returning the entries it skipped.
fn install(custom: &custom::CustomKeys, cx: &mut App) -> Vec<custom::Problem> {
    let os = cx.platform_info().os;
    let (shortcuts, problems) = custom.apply(os, default_for(os));
    bind(shortcuts, cx);
    problems
}

/// # Panics
///
/// If a default table holds a keystroke or context that does not parse; `tests` parses every
/// table on every desktop, and custom keys are parsed before they reach here.
#[allow(
    clippy::expect_used,
    reason = "default tables are static and tested, and custom keys are validated first"
)]
fn bind(shortcuts: Vec<Shortcut>, cx: &mut App) {
    // The component library's debug inspector claims this chord globally, including inside a grid.
    #[cfg(all(debug_assertions, target_os = "macos"))]
    cx.bind_keys([KeyBinding::new(
        "cmd-alt-i",
        gpui_kit::Unbind(gpui_kit::component::ToggleInspector.name().into()),
        None,
    )]);
    let bindings: Vec<_> = shortcuts
        .into_iter()
        .map(|shortcut| {
            let context = shortcut.context.map(|context| {
                Rc::new(KeyBindingContextPredicate::parse(context).expect("key context parses"))
            });
            KeyBinding::load(&shortcut.keys, shortcut.action, context, false, None, cx)
                .expect("shortcut keys parse")
        })
        .collect();
    cx.bind_keys(bindings);
}

#[cfg(test)]
mod tests;
