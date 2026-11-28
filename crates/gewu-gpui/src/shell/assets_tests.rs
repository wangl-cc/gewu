use gpui_kit::assets::IconName;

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
