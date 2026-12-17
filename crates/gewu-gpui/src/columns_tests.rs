use std::path::Path;

use super::*;

#[test]
fn snapshots_share_metadata_and_keep_their_own_order_across_edits() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/workflow.csv");
    let table = gewu_core::Dataset::open(path).unwrap();
    let original = VisibleColumns::from(table.column_infos());
    let mut edited = original.clone();
    assert!(Rc::ptr_eq(&original.order, &edited.order));
    assert!(edited.move_to(2, 0));
    assert!(edited.hide(&[table.column_id("score").unwrap()].into()));
    assert!(Rc::ptr_eq(&original.schema, &edited.schema));
    assert_eq!(original.slots(), [0, 1, 2]);
    assert_eq!(edited.slots(), [2, 0]);
    assert!(std::ptr::eq(
        edited.iter().next().unwrap(),
        &original.schema()[2]
    ));
}
