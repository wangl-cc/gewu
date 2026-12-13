use super::copy_tsv;
use crate::table::data::TableData;

#[test]
fn copy_uses_core_tsv_export() {
    let data = TableData::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/workflow.csv")).unwrap();
    let text = copy_tsv(
        &Default::default(),
        data.view(),
        std::slice::from_ref(&(1..3)),
        &data.columns.ids()[..2],
        true,
    )
    .unwrap();
    assert_eq!(text.lines().collect::<Vec<_>>(), [
        "group\tscore",
        "drop\t99",
        "keep\t5"
    ]);
}
