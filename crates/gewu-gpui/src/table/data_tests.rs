use super::*;
use crate::table::columns::fixture::{cell, col};

fn sample() -> TableData {
    TableData::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/workflow.csv")).unwrap()
}

#[test]
fn cached_blocks_are_replaced_with_the_sorted_view() {
    let mut data = sample();
    data.prefetch([col(0)], 0..3);
    assert_eq!(data.cell(cell(1, 0)), Some(CellValue::Text("drop".into())));
    assert!(data.cell(cell(200, 0)).is_none());
    assert_eq!(
        data.cell_preview(cell(1, 0)),
        Some(CellValue::Text("drop".into()))
    );
    data.prefetch([col(0)], 1..2);
    let block = &data.cache[&(data.columns[col(0)].id, 0)];
    assert!(matches!(&block.text, BlockText::Ready { visible, .. }
        if visible[1].get().is_some()));
    let sort = gewu_core::ColumnSort {
        column: data.columns[col(1)].id,
        descending: true,
    };
    let job = data.edit_query(|q| q.sorts = vec![sort]).unwrap();

    assert!(matches!(
        data.finish_query(job.run(), None).0,
        QueryCompletion::Installed
    ));
    assert_eq!(data.applied_query().sorts, [sort]);
    assert!(data.cell(cell(1, 0)).is_none());
    data.prefetch([col(0)], 1..2);
    assert_eq!(data.cell(cell(0, 0)), Some(CellValue::Text("drop".into())));
}

#[test]
fn a_failed_visible_block_reports_the_error_without_yielding_cell_text() {
    let mut data = sample();
    let id = data.columns[col(0)].id;
    data.cache.insert(
        (id, 0),
        Block::new(
            Err(gewu_core::Error::from(gewu_core::InternalError::Invariant(
                "fixture".into(),
            ))),
            0,
        ),
    );
    let error = data.prefetch([col(0)], 0..1).unwrap();
    assert!(matches!(
        error,
        gewu_core::Error::Internal(gewu_core::InternalError::Invariant(text)) if text == "fixture"
    ));
    assert!(data.cell_preview(cell(0, 0)).is_none());
    assert!(data.cell(cell(0, 0)).is_none());
    assert!(data.prefetch([col(1)], 0..1).is_none());
}

#[test]
fn hidden_and_reordered_columns_keep_their_identity_and_manual_width() {
    use crate::table::columns::{ColumnEdit, ColumnWidth};

    let mut table = sample();
    let first = table.columns[col(0)].id;
    let second = table.columns[col(1)].id;
    table.columns.set_width(col(0), ColumnWidth::Manual(179.));
    table.columns.set_width(col(1), ColumnWidth::Measured(84.));
    assert!(
        table
            .columns
            .edit(
                ColumnEdit::Move {
                    from: col(0),
                    to: col(1)
                },
                None
            )
            .is_some()
    );
    let row = gewu_core::ViewRow(0);
    assert_eq!(table.display_cell(row, first).unwrap().column, col(1));
    assert!(
        table
            .display_cell(gewu_core::ViewRow(u64::MAX), first)
            .is_none()
    );
    assert!(
        table
            .columns
            .edit(ColumnEdit::Hide([first, second].into()), None)
            .is_some()
    );
    assert!(table.display_cell(row, first).is_none());
    table.columns.invalidate_measurements();
    assert!(
        table
            .columns
            .edit(ColumnEdit::Show([first, second].into()), None)
            .is_some()
    );
    let manual = table.columns.position(first).unwrap();
    let automatic = table.columns.position(second).unwrap();
    assert_eq!(table.columns.width(manual), 179.);
    assert!(matches!(
        table.columns.entry(automatic).width,
        ColumnWidth::Unmeasured
    ));
}

#[test]
fn grid_preview_preserves_utf8_boundaries_and_single_line_while_details_keep_the_original() {
    let long = "猫".repeat(500);
    let short = "short enough for the grid and long enough to own its bytes";
    let input = format!("label\n\"{long}\nsecond line\"\n{short}\n");
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("long.csv");
    std::fs::write(&file, input).unwrap();
    let mut data = TableData::from_dataset(Arc::new(Dataset::open(file).unwrap()));
    data.prefetch([col(0)], 0..2);
    let initial_budget = data.cache_bytes;
    let clipped = data.cell_preview(cell(0, 0)).unwrap().into_text().unwrap();
    assert!(clipped.ends_with('…') && clipped.len() <= 1027);
    let single_line = data.cell_preview(cell(1, 0)).unwrap().into_text().unwrap();
    assert_eq!(
        data.cell(cell(1, 0)).unwrap().into_text().unwrap().as_ptr(),
        single_line.as_ptr()
    );
    assert_eq!(data.cache_bytes, initial_budget);
    let original = data.cell(cell(0, 0)).unwrap().into_text().unwrap();
    assert_eq!(original.as_ref(), format!("{long}\nsecond line"));
    let full_budget = data.cache_bytes;
    assert!(full_budget >= initial_budget + clipped.len());
    assert_eq!(
        data.cell(cell(0, 0)).unwrap().into_text().unwrap().as_ptr(),
        original.as_ptr()
    );
    assert_eq!(data.cache_bytes, full_budget);
    assert_eq!(preview("first\r\nsecond").as_ref(), "first…");
}

#[test]
fn a_reverted_query_still_hides_the_column_and_remaps_both_selection_endpoints() {
    let mut data = sample();
    let first = data.columns[col(0)].id;
    let sort = gewu_core::ColumnSort {
        column: first,
        descending: false,
    };
    let job = data.edit_query(|q| q.sorts.push(sort)).unwrap();
    let selection = Selection::single(cell(0, 1)).extended(cell(2, 2));
    assert!(matches!(
        data.edit_columns(ColumnEdit::Hide([first].into()), Some(&selection)),
        ColumnOutcome::Waiting(None)
    ));
    assert!(data.columns.position(first).is_some());
    let (completion, update) = data.finish_query(job.run(), Some(&selection));
    assert!(matches!(completion, QueryCompletion::Reverted));
    assert_eq!(data.columns.position(first), None);
    assert_eq!(
        update.unwrap().selection,
        Some(Selection::single(cell(0, 0)).extended(cell(2, 1)))
    );
}

#[test]
fn a_superseded_query_leaves_the_hide_for_the_next_result() {
    let mut data = sample();
    let ids = data.columns.ids();
    let sort = |column| gewu_core::ColumnSort {
        column,
        descending: false,
    };
    let job = data
        .edit_query(|q| q.sorts = vec![sort(ids[0]), sort(ids[1])])
        .unwrap();
    assert!(matches!(
        data.edit_columns(ColumnEdit::Hide([ids[0]].into()), None),
        ColumnOutcome::Waiting(None)
    ));

    let (QueryCompletion::Run(next), None) = data.finish_query(job.run(), None) else {
        panic!("the remaining sort should run before any column disappears");
    };
    assert_eq!(data.columns.ids(), ids);
    assert!(data.applied_query().sorts.is_empty());
    assert_eq!(data.requested_query().sorts, [sort(ids[1])]);

    let (completion, update) = data.finish_query(next.run(), None);
    assert!(matches!(completion, QueryCompletion::Installed));
    assert!(update.is_some());
    assert_eq!(data.columns.ids(), ids[1..]);
    assert_eq!(data.applied_query().sorts, [sort(ids[1])]);
}

#[test]
fn a_later_show_or_restored_sort_withdraws_only_its_own_pending_hide() {
    let mut data = sample();
    let ids = data.columns.ids();
    let sort = gewu_core::ColumnSort {
        column: ids[0],
        descending: false,
    };
    let job = data.edit_query(|q| q.sorts.push(sort)).unwrap();
    assert!(matches!(
        data.edit_columns(ColumnEdit::Hide(ids.iter().copied().collect()), None),
        ColumnOutcome::Waiting(None)
    ));
    // Explicitly showing an already visible column cancels its pending hide.
    assert!(matches!(
        data.edit_columns(ColumnEdit::Show([ids[1]].into()), None),
        ColumnOutcome::Unchanged
    ));
    assert!(data.edit_query(|q| q.sorts.push(sort)).is_none());
    let (completion, update) = data.finish_query(job.run(), Some(&Selection::single(cell(0, 2))));
    assert!(matches!(completion, QueryCompletion::Installed));
    assert_eq!(update.unwrap().selection, None);
    assert_eq!(data.columns.ids(), ids[..2]);
}

#[test]
fn cached_null_is_distinct_from_unavailable_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing.csv");
    std::fs::write(&path, "name,score\nfirst,\nsecond,5\n").unwrap();
    let mut data = TableData::from_dataset(Arc::new(Dataset::open(path).unwrap()));
    let missing = cell(0, 1);
    assert_eq!(data.cell_preview(missing), None);
    data.prefetch([col(1)], 0..2);
    assert_eq!(data.cell_preview(missing), Some(CellValue::Null));
    assert_eq!(data.cell(missing), Some(CellValue::Null));
    assert_eq!(data.cached_cell_text(missing), None);
    assert_eq!(data.cell(cell(2, 1)), None);
}
