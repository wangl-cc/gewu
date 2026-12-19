use super::*;

#[test]
fn snapshots_share_metadata_and_keep_their_own_order_across_edits() {
    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), "group,score,note\na,1,x\n").unwrap();
    let table = gewu_core::Dataset::open(file.path()).unwrap();
    let original = VisibleColumns::new(&table);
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

#[test]
fn labels_survive_hiding_a_duplicate_and_avoid_real_source_names() {
    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), "v,v,Column 1 · v,Source row\n").unwrap();
    let table = Dataset::open(file.path()).unwrap();
    let mut columns = VisibleColumns::new(&table);
    columns.hide(&[columns.schema()[1].id].into());
    columns.move_to(2, 0);
    assert_eq!(
        columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        ["Column 4 · Source row", "Column 1 · v (2)", "Column 1 · v"]
    );
}
