//! The key names accepted in keymap.json. GPUI also parses arbitrary strings
//! and simulated text input, which can silently replace a working shortcut.
use gpui_kit::{Keystroke, OperatingSystem};

pub(super) fn parse(keys: &str, os: OperatingSystem) -> Option<Vec<Keystroke>> {
    let strokes = keys
        .split_whitespace()
        .map(|source| parse_stroke(source, os))
        .collect::<Option<Vec<_>>>()?;
    (!strokes.is_empty()).then_some(strokes)
}

fn parse_stroke(source: &str, os: OperatingSystem) -> Option<Keystroke> {
    let stroke = Keystroke::parse_with_os(source, os).ok()?;
    if stroke.key_char.is_some() || !supported_key(&stroke.key) {
        return None;
    }

    // GPUI accepts even "typo-" as a minus key. A literal minus must be
    // either "-" or the final key after a modifier separator, as in "ctrl--".
    if stroke.key == "-" && source != "-" {
        let prefix = source.strip_suffix("--")?;
        if prefix.split('-').count() != usize::from(stroke.modifiers.number_of_modifiers()) {
            return None;
        }
    }
    Some(stroke)
}

fn supported_key(key: &str) -> bool {
    let mut chars = key.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return !c.is_control();
    }
    if let Some(number) = key.strip_prefix('f')
        && !number.starts_with(['0', '+'])
        && matches!(number.parse::<u8>(), Ok(1..=35))
    {
        return true;
    }
    matches!(
        key,
        "space"
            | "tab"
            | "enter"
            | "escape"
            | "backspace"
            | "delete"
            | "insert"
            | "home"
            | "end"
            | "pageup"
            | "pagedown"
            | "left"
            | "right"
            | "up"
            | "down"
            | "back"
            | "forward"
            | "menu"
            | "cut"
            | "copy"
            | "paste"
            | "new"
            | "open"
            | "save"
    )
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
