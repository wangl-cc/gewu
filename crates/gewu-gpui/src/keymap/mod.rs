//! Application shortcuts and focus contexts. The command table owns the configuration
//! names, actions and defaults. Only the application loads overrides from disk.
use std::{borrow::Cow, rc::Rc};

use gpui_kit::{
    Action, App, KeyBinding, KeyBindingContextPredicate, OperatingSystem, SystemNotification,
};

mod commands;
mod custom;
mod keys;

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
#[cfg(test)]
const DESKTOPS: [OperatingSystem; 3] = [
    OperatingSystem::Mac,
    OperatingSystem::Linux,
    OperatingSystem::Windows,
];

/// One key binding. `context` limits it to focus inside that key context; `None` applies
/// everywhere in the app.
struct Shortcut {
    pub keys: Cow<'static, str>,
    pub action: Box<dyn Action>,
    pub context: Option<&'static str>,
}

impl Shortcut {
    fn new(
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

#[cfg(test)]
fn default_for(os: OperatingSystem) -> Vec<Shortcut> {
    custom::CustomKeys::default().apply(os).0
}

/// Bind the host platform's default shortcuts. Tools, examples and tests use this, so they never
/// read the person's `keymap.json`.
pub(crate) fn init(cx: &mut App) {
    install(&custom::CustomKeys::default(), cx);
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
    let (shortcuts, problems) = custom.apply(os);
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
