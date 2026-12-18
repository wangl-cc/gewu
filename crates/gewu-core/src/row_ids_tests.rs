use super::*;

#[test]
fn row_ids_and_windows_behave_consistently() {
    let all = RowIds::All(5);
    assert_eq!(all.len(), 5);
    assert!(!all.is_empty());
    assert!(all.ptr_eq(&RowIds::All(5)));
    assert!(!all.ptr_eq(&RowIds::All(4)));

    let slice = all.as_slice();
    assert_eq!(slice.len(), 5);
    assert_eq!(RowSlice::all(0).len(), 0);
    assert_eq!(slice.iter_u32().collect::<Vec<_>>(), [0, 1, 2, 3, 4]);

    let win = slice.window(1, 4);
    assert_eq!(win.len(), 3);
    assert_eq!(win.window(1, 9).contiguous_range(), Some(2..4));
    assert_eq!(win.contiguous_range(), Some(1..4));
    assert_eq!(win.iter().collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(win.iter_u32().collect::<Vec<_>>(), [1, 2, 3]);

    let selected = RowIds::Selected(vec![10_u32, 11, 12, 20].into());
    let cloned = selected.clone();
    assert!(selected.ptr_eq(&cloned));
    assert!(!selected.ptr_eq(&all));
    assert!(!selected.ptr_eq(&RowIds::Selected(vec![10_u32, 11, 12, 20].into())));

    let sel_slice = selected.as_slice();
    assert_eq!(sel_slice.window(0, 3).contiguous_range(), Some(10..13));
    assert_eq!(sel_slice.window(0, 4).contiguous_range(), None);
    assert_eq!(sel_slice.window(4, 4).contiguous_range(), Some(0..0));
    assert_eq!(sel_slice.window(4, 4).len(), 0);
}

#[test]
fn freezing_an_order_reuses_the_completed_index_buffer() {
    let ids = vec![5, 3, 0];
    let original = ids.as_ptr();
    let order = RowIds::Selected(ids.into());
    let RowSlice::Selected(rows) = order.as_slice() else {
        panic!("explicit order was discarded");
    };
    assert_eq!(rows.as_ptr(), original);
}
