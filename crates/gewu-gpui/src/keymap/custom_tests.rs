use std::collections::BTreeMap;

use gpui_kit::{Action, Keystroke, OperatingSystem, TestAppContext, base::input};

use super::{CustomKeys, Problem, command_names};
use crate::{
    actions::{EditFilter, FindNext, ToggleRowNumbers},
    keymap::{Shortcut, context::DOCUMENT, default_for},
};

const LINUX: OperatingSystem = OperatingSystem::Linux;

fn custom(entries: &[(&str, &[&str])]) -> CustomKeys {
    CustomKeys(
        entries
            .iter()
            .map(|(name, keys)| {
                (
                    (*name).to_owned(),
                    keys.iter().map(|keys| (*keys).to_owned()).collect(),
                )
            })
            .collect::<BTreeMap<_, _>>(),
    )
}

fn apply(custom: &CustomKeys, os: OperatingSystem) -> (Vec<Shortcut>, Vec<Problem>) {
    custom.apply(os, default_for(os))
}

/// The keys bound to `action` in `os`, parsed so that `secondary-` and spelling do not matter.
fn keys_of(shortcuts: &[Shortcut], action: &dyn Action, os: OperatingSystem) -> Vec<Keystroke> {
    shortcuts
        .iter()
        .filter(|shortcut| shortcut.action.partial_eq(action))
        .map(|shortcut| Keystroke::parse_with_os(&shortcut.keys, os).unwrap())
        .collect()
}

fn key(keys: &str, os: OperatingSystem) -> Keystroke {
    Keystroke::parse_with_os(keys, os).unwrap()
}

#[test]
fn an_entry_replaces_the_default_keys_with_the_platform_primary_modifier() {
    let keys = custom(&[("gewu::EditFilter", &["secondary-e"])]);
    for (os, expected) in [(OperatingSystem::Mac, "cmd-e"), (LINUX, "ctrl-e")] {
        let (shortcuts, problems) = apply(&keys, os);
        assert_eq!(problems, []);
        assert_eq!(keys_of(&shortcuts, &EditFilter, os), [key(expected, os)]);
        let edit = shortcuts
            .iter()
            .find(|shortcut| shortcut.action.partial_eq(&EditFilter))
            .unwrap();
        assert_eq!(edit.context, Some(DOCUMENT));
    }
}

#[test]
fn an_empty_list_leaves_the_command_without_a_shortcut() {
    let (shortcuts, problems) = apply(&custom(&[("gewu::ToggleRowNumbers", &[])]), LINUX);
    assert_eq!(problems, []);
    assert!(keys_of(&shortcuts, &ToggleRowNumbers, LINUX).is_empty());
}

#[test]
fn a_chosen_key_takes_over_from_the_command_that_had_it() {
    let (shortcuts, problems) = apply(&custom(&[("gewu::FindNext", &["secondary-f"])]), LINUX);
    assert_eq!(problems, []);
    assert_eq!(keys_of(&shortcuts, &FindNext, LINUX), [key(
        "ctrl-f", LINUX
    )]);
    assert!(keys_of(&shortcuts, &input::Search, LINUX).is_empty());
}

#[test]
fn unusable_entries_are_reported_and_keep_their_defaults() {
    let keys = custom(&[
        ("gewu::EditFilter", &["ctrl-bogus-x"]),
        ("gewu::Navigate", &["ctrl-j"]),
        ("gewu::NoSuchCommand", &["ctrl-j"]),
        ("gewu::ToggleRowNumbers", &["ctrl-j", ""]),
    ]);
    let (shortcuts, problems) = apply(&keys, LINUX);
    assert_eq!(problems, [
        Problem::InvalidKeys {
            command: "gewu::EditFilter".into(),
            keys: "ctrl-bogus-x".into(),
        },
        Problem::NotCustomizable("gewu::Navigate".into()),
        Problem::UnknownCommand("gewu::NoSuchCommand".into()),
        Problem::InvalidKeys {
            command: "gewu::ToggleRowNumbers".into(),
            keys: String::new(),
        },
    ]);
    assert_eq!(keys_of(&shortcuts, &EditFilter, LINUX), [key(
        "ctrl-alt-f",
        LINUX
    )]);
    assert_eq!(keys_of(&shortcuts, &ToggleRowNumbers, LINUX), [key(
        "ctrl-alt-r",
        LINUX
    )]);
}

#[test]
fn keys_chosen_twice_in_one_context_stay_with_the_first_command() {
    let keys = custom(&[
        ("gewu::EditFilter", &["ctrl-j"]),
        ("gewu::FindNext", &["ctrl-j", "ctrl-k"]),
    ]);
    let (shortcuts, problems) = apply(&keys, LINUX);
    assert_eq!(problems, [Problem::KeysTaken {
        command: "gewu::FindNext".into(),
        keys: "ctrl-j".into(),
        by: "gewu::EditFilter".into(),
    }]);
    assert_eq!(keys_of(&shortcuts, &EditFilter, LINUX), [key(
        "ctrl-j", LINUX
    )]);
    assert_eq!(keys_of(&shortcuts, &FindNext, LINUX), [key(
        "ctrl-k", LINUX
    )]);
}

#[test]
fn the_keymap_file_is_optional_but_must_be_a_map_of_key_lists() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("keymap.json");
    assert_eq!(CustomKeys::load_from(&path), (CustomKeys::default(), None));
    std::fs::write(&path, r#"{"gewu::EditFilter": "secondary-e"}"#).unwrap();
    let (keys, problem) = CustomKeys::load_from(&path);
    assert_eq!(keys, CustomKeys::default());
    assert!(matches!(problem, Some(Problem::Unreadable(_))));
    std::fs::write(&path, r#"{"gewu::EditFilter": ["secondary-e"]}"#).unwrap();
    assert_eq!(
        CustomKeys::load_from(&path),
        (custom(&[("gewu::EditFilter", &["secondary-e"])]), None)
    );
}

#[test]
fn every_named_command_is_listed_in_the_shortcut_reference() {
    let reference = include_str!("../../../../docs/spec/shortcuts.md");
    for name in command_names() {
        assert!(
            reference.contains(&format!("`{name}`")),
            "docs/spec/shortcuts.md does not list {name}"
        );
    }
}

#[test]
fn custom_keys_reach_the_app_keymap() {
    TestAppContext::single().update(|cx| {
        let problems =
            super::super::install(&custom(&[("gewu::EditFilter", &["secondary-e"])]), cx);
        assert_eq!(problems, []);
        let os = cx.platform_info().os;
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        let bound: Vec<_> = keymap
            .bindings_for_action(&EditFilter)
            .map(|binding| binding.keystrokes().to_vec())
            .collect();
        assert_eq!(bound.len(), 1);
        assert_eq!(bound[0].len(), 1);
        assert_eq!(bound[0][0].inner(), &key("secondary-e", os));
    });
}
