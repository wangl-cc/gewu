use gpui_kit::component::{IconName, IconNamed};

use super::*;

#[test]
fn selectors_and_menus_can_load_their_component_icons() {
    use IconName::*;
    for icon in [
        Check,
        ChevronDown,
        ChevronLeft,
        ChevronRight,
        Close,
        Inbox,
        Search,
    ] {
        let path = icon.path();
        assert!(AppAssets.load(&path).unwrap().is_some(), "{path}");
    }
}

#[test]
fn the_active_filter_uses_the_same_funnel_with_a_solid_fill() {
    let load = |path| {
        let bytes = AppAssets.load(path).unwrap().unwrap();
        String::from_utf8(bytes.into_owned()).unwrap()
    };
    let outline = load(FUNNEL);
    let filled = load(FUNNEL_FILLED);
    assert_ne!(outline, filled);
    assert_eq!(
        outline.replace("fill=\"none\"", "fill=\"currentColor\""),
        filled
    );
}
