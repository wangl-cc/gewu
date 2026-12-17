use std::sync::Arc;

use gewu_core::{ColumnSort, Dataset};

use super::*;
use crate::table::FrameRow;

fn row(view: &OrderedView, index: u64) -> FrameRow {
    let display = ViewRow(index);
    FrameRow {
        display,
        source: view.source_row_at(display).unwrap(),
        y: 0.,
        label: SharedString::default(),
        selected: false,
    }
}

#[test]
fn previews_follow_source_rows_across_sorts_and_expire_offscreen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.csv");
    let long = "猫".repeat(350_000);
    let short = "a single line that is long enough to own its bytes";
    std::fs::write(
        &path,
        format!("label,sort\n\"{long}\nsecond line\",2\n{short},1\n"),
    )
    .unwrap();
    let data = Arc::new(Dataset::open(path).unwrap());
    let id = data.column_id("label").unwrap();
    let filtered = data.unfiltered();
    let original = filtered.unsorted();
    let mut cache = DisplayCache::default();
    let mut reader = original.reader(id).unwrap();
    let first = cache.preview(id, &row(&original, 0), &mut reader).unwrap();
    let (prefix, clipped) = first.prefix().unwrap();
    assert!(clipped);
    assert_eq!(
        prefix,
        &long[..long.floor_char_boundary(GRID_PREVIEW_BYTES)]
    );
    let second = cache
        .preview(id, &row(&original, 1), &mut reader)
        .unwrap()
        .value
        .clone()
        .into_text()
        .unwrap();
    cache.finish_frame();
    assert_eq!(cache.cells.len(), 2);
    let sorted = filtered
        .sort(&[ColumnSort {
            column: data.column_id("sort").unwrap(),
            descending: false,
        }])
        .unwrap();
    let mut reader = sorted.reader(id).unwrap();
    let visible = cache.preview(id, &row(&sorted, 0), &mut reader).unwrap();
    assert_eq!(visible.prefix().unwrap().0.as_ptr(), second.as_ptr());
    assert_eq!(visible.prefix(), Some((short, false)));
    let complete = || {
        cache
            .complete(&sorted, id, ViewRow(1))
            .unwrap()
            .into_text()
            .unwrap()
    };
    assert_eq!(complete().as_ref(), format!("{long}\nsecond line"));
    assert_eq!(
        cache.cells[&(id, SourceRow(0))].prefix().unwrap().0.len(),
        1023
    );
    cache.finish_frame();
    assert_eq!(cache.cells.len(), 1);
    assert_eq!(
        cache
            .complete(&sorted, id, ViewRow(1))
            .unwrap()
            .into_text()
            .unwrap()
            .as_ref(),
        format!("{long}\nsecond line")
    );
    assert_eq!(cache.cells.len(), 1);
}

#[test]
fn a_real_ellipsis_is_distinct_from_a_clipped_line() {
    for (text, prefix, clipped) in [
        ("first…", "first…", false),
        ("first…\r\nsecond", "first…", true),
        ("", "", false),
    ] {
        let cell = CachedCell::new(Preview {
            text: Some(text),
            truncated: false,
        });
        assert_eq!(cell.prefix(), Some((prefix, clipped)));
    }
}
