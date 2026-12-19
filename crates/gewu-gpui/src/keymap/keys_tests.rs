use gpui_kit::{Keystroke, OperatingSystem};

use super::parse;

#[test]
fn sequences_use_the_hosts_modifier_and_preserve_literal_keys() {
    for (os, primary) in [
        (OperatingSystem::Mac, "cmd-k"),
        (OperatingSystem::Linux, "ctrl-k"),
        (OperatingSystem::Windows, "ctrl-k"),
    ] {
        let strokes = parse(" secondary-k   ctrl-- ", os).unwrap();
        assert_eq!(strokes, [
            Keystroke::parse(primary).unwrap(),
            Keystroke::parse("ctrl--").unwrap()
        ]);
        assert_eq!(strokes[1].key, "-");
    }
    for source in [
        "-",
        "ctrl-alt--",
        "secondary-,",
        "ctrl-+",
        "ctrl->",
        "ö",
        "界",
        "shift-Tab",
        "PageDown",
        "F1",
        "f35",
        "forward",
    ] {
        assert!(parse(source, OperatingSystem::Linux).is_some(), "{source}");
    }
}

#[test]
fn malformed_strokes_invalidate_the_whole_sequence() {
    for source in [
        "",
        "   ",
        "ctrl",
        "ctrl-shift",
        "ctrl-",
        "ctrl+e",
        "ctrl-notakey",
        "ctrl-bogus-x",
        "ctrl--e",
        "ctrl---",
        "unknown--",
        "x-",
        "--",
        "ctrl-x-",
        "ctrl-e->a",
        "f0",
        "f36",
        "f01",
        "f+1",
        "ctrl-\u{7}",
        "ctrl-k ctrl-",
    ] {
        assert!(
            parse(source, OperatingSystem::Linux).is_none(),
            "{source:?}"
        );
    }
}
