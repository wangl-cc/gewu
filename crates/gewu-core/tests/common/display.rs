use gewu_core::{ColumnId, OrderedView, ViewRow};

pub fn assert_same_column(left: &OrderedView, a: ColumnId, right: &OrderedView, b: ColumnId) {
    assert_eq!(left.row_count(), right.row_count());
    let mut a = left.reader(a).unwrap();
    let mut b = right.reader(b).unwrap();
    for row in 0..left.row_count() {
        assert_eq!(
            a.text(ViewRow(row)).unwrap(),
            b.text(ViewRow(row)).unwrap(),
            "row {row}"
        );
    }
}
