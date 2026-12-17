use gewu_core::Dataset;

use super::*;
use crate::table::{columns::fixture::col, ui_fixture::workflow_data as sample};

#[test]
fn a_failed_visible_block_reports_the_error_without_yielding_cell_text() {
    let data = sample();
    let mut cache = DisplayCache::new(data.view().clone());
    let id = data.columns[col(0)].id;
    cache.blocks.insert(
        (id, 0),
        Block::new(
            Err(gewu_core::Error::from(gewu_core::InternalError::Invariant(
                "fixture".into(),
            ))),
            0,
        ),
    );
    let error = cache.prefetch([id], 0..1).unwrap();
    assert!(matches!(
        error,
        gewu_core::Error::Internal(gewu_core::InternalError::Invariant(text)) if text == "fixture"
    ));
    assert!(cache.cell_preview(id, ViewRow(0)).is_none());
    assert!(cache.cell(id, ViewRow(0)).is_none());
    assert!(cache.prefetch([data.columns[col(1)].id], 0..1).is_none());
}

#[test]
fn grid_preview_preserves_utf8_boundaries_and_single_line_while_details_keep_the_original() {
    let long = "猫".repeat(500);
    let short = "short enough for the grid and long enough to own its bytes";
    let input = format!("label\n\"{long}\nsecond line\"\n{short}\n");
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("long.csv");
    std::fs::write(&file, input).unwrap();
    let dataset = Arc::new(Dataset::open(file).unwrap());
    let id = dataset.column_id("label").unwrap();
    let mut cache = DisplayCache::new(dataset.unfiltered().unsorted());
    cache.prefetch([id], 0..2);
    let initial_budget = cache.bytes;
    let clipped = cache
        .cell_preview(id, ViewRow(0))
        .unwrap()
        .into_text()
        .unwrap();
    assert!(clipped.ends_with('…') && clipped.len() <= 1027);
    let single_line = cache
        .cell_preview(id, ViewRow(1))
        .unwrap()
        .into_text()
        .unwrap();
    assert_eq!(
        cache
            .cell(id, ViewRow(1))
            .unwrap()
            .into_text()
            .unwrap()
            .as_ptr(),
        single_line.as_ptr()
    );
    assert_eq!(cache.bytes, initial_budget);
    let original = cache.cell(id, ViewRow(0)).unwrap().into_text().unwrap();
    assert_eq!(original.as_ref(), format!("{long}\nsecond line"));
    assert_eq!(cache.bytes, initial_budget);
    assert!(cache.cached_cell_text(id, ViewRow(0)).unwrap().0.len() <= GRID_PREVIEW_BYTES);
    assert_eq!(preview("first\r\nsecond").as_ref(), "first…");
}

#[test]
fn reading_a_large_cell_does_not_expand_the_resident_preview_block() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("long.csv");
    let value = "x".repeat(1024 * 1024);
    std::fs::write(&path, format!("label\n{value}\n")).unwrap();
    let dataset = Arc::new(Dataset::open(path).unwrap());
    let id = dataset.column_id("label").unwrap();
    let mut cache = DisplayCache::new(dataset.unfiltered().unsorted());
    cache.prefetch([id], 0..1);
    assert!(cache.bytes < 3 * GRID_PREVIEW_BYTES);
    assert_eq!(
        cache
            .cell(id, ViewRow(0))
            .unwrap()
            .into_text()
            .unwrap()
            .as_ref(),
        value
    );
    assert!(cache.bytes < 3 * GRID_PREVIEW_BYTES);
}
