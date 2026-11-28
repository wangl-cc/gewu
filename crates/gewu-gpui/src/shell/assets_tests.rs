use super::*;

#[test]
fn application_source_loads_its_own_and_the_component_library_icons() {
    for icon in [
        IconName::GripVertical,
        IconName::TriangleAlert,
        IconName::Search,
    ] {
        let bytes = AppAssets.load(&icon.path()).unwrap().unwrap();
        assert!(bytes.starts_with(b"<svg"));
    }
}

#[test]
fn the_filled_funnel_fills_the_library_outline() {
    let load = |path: &str| {
        let bytes = AppAssets.load(path).unwrap().unwrap();
        String::from_utf8(bytes.into_owned()).unwrap()
    };
    let outline = load(&IconName::Funnel.path());
    let filled = load(FILLED_FUNNEL);
    assert!(outline.contains("fill=\"none\"") && !filled.contains("fill=\"none\""));
    assert_eq!(
        filled.replace("fill=\"currentColor\"", "fill=\"none\""),
        outline
    );
}
