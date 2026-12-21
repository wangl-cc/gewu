use std::sync::Arc;

use arrow::array::{ArrayRef, BooleanArray, Date32Array, Int32Array, StringArray};

use crate::{
    CellMatch, ColumnHighlight, ColumnId, ColumnSort, Error, FindCounts, FindError, FindStep,
    MAX_FIND_HIGHLIGHT_ROWS, OrderedView, ViewRow, dataset::fixture::from_columns,
};

fn document(columns: Vec<(&str, ArrayRef)>) -> Arc<OrderedView> {
    from_columns(columns).unfiltered().unsorted()
}

#[test]
fn text_match_ranges_use_the_sessions_literal_unicode_matching() {
    let text = "K.πk.kX K.";
    let doc = document(vec![("text", Arc::new(StringArray::from(vec![text])))]);
    let col = ColumnId::from_raw(0);
    let find = doc.find(" k. ", &[col]).unwrap();
    assert!(
        find.highlight(&[col], crate::ViewRow(0), 1)
            .unwrap()
            .columns[0]
            .matches(0)
    );
    let ranges = find.text_match_ranges(text, text.len()).collect::<Vec<_>>();
    assert_eq!(ranges, [0..4, 6..8, 11..13]);
    assert_eq!(find.text_match_ranges(text, 3).next(), Some(0..3));
    assert_eq!(find.text_match_ranges(text, 2).next(), None);
}

#[test]
fn arbitrary_find_text_is_not_a_typed_input_error() {
    let doc = document(vec![
        ("number", Arc::new(Int32Array::from(vec![1, 2]))),
        ("flag", Arc::new(BooleanArray::from(vec![true, false]))),
        ("date", Arc::new(Date32Array::from(vec![0, 1]))),
    ]);
    let find = doc
        .find("not a typed value", &[
            ColumnId::from_raw(0),
            ColumnId::from_raw(1),
            ColumnId::from_raw(2),
        ])
        .unwrap();
    assert_eq!(find.step(None, 1).unwrap(), None);
}

#[test]
fn navigation_and_counts_span_more_than_one_hundred_thousand_matches() {
    let len = 100_020;
    let values: ArrayRef = Arc::new(StringArray::from_iter_values((0..len).map(|_| "hit")));
    let doc = document(vec![("value", values)]);
    let c0 = ColumnId::from_raw(0);
    let find = doc.find("hit", &[c0]).unwrap();

    let cell = CellMatch {
        display_row: ViewRow(98_300),
        column: c0,
    };
    assert_eq!(
        find.counts_at(cell, || false).unwrap(),
        Some(FindCounts {
            through: 98_301,
            total: len,
        })
    );
    let mut batches = 0;
    assert_eq!(
        find.counts_at(cell, || {
            batches += 1;
            batches == 2
        })
        .unwrap(),
        None
    );

    let at = |row| CellMatch {
        display_row: ViewRow(row),
        column: c0,
    };
    for by in [
        1,
        1024,
        1025,
        len as i64,
        len as i64 + 1,
        i64::MAX,
        i64::MIN,
    ] {
        for step in [by, by.saturating_neg()] {
            let offset = step.unsigned_abs() - 1;
            let row = if step > 0 {
                offset % len
            } else {
                len - 1 - offset % len
            };
            assert_eq!(
                find.step(None, step).unwrap(),
                Some(FindStep {
                    hit: at(row),
                    wrapped: offset >= len
                })
            );
        }
    }
    assert_eq!(
        find.step(Some(cell), 0).unwrap(),
        Some(FindStep {
            hit: cell,
            wrapped: false
        })
    );
    assert_eq!(find.step(None, 0).unwrap(), None);
    assert_eq!(
        doc.find("absent", &[c0])
            .unwrap()
            .step(None, i64::MIN)
            .unwrap(),
        None
    );
}

#[test]
fn find_uses_view_order_scope_and_typed_predicates_without_mutating_the_view() {
    let numbers: ArrayRef = Arc::new(Int32Array::from(vec![120, 12, 12, 12]));
    let labels: ArrayRef = Arc::new(StringArray::from(vec!["12", "other", "needle", "needle"]));
    let keep: ArrayRef = Arc::new(BooleanArray::from(vec![true, true, false, true]));
    let doc = from_columns(vec![("number", numbers), ("label", labels), ("keep", keep)]);
    let (c0, c1, c2) = (
        ColumnId::from_raw(0),
        ColumnId::from_raw(1),
        ColumnId::from_raw(2),
    );
    let view = doc
        .filter(&[doc
            .unfiltered()
            .unsorted()
            .exact_filter_for_cell(c2, ViewRow(0))
            .unwrap()
            .unwrap()])
        .unwrap()
        .sort(&[ColumnSort {
            column: c0,
            descending: true,
        }])
        .unwrap();
    let find = view.find("12", &[c0, c1]).unwrap();
    let expected = [
        CellMatch {
            display_row: ViewRow(0),
            column: c1,
        },
        CellMatch {
            display_row: ViewRow(1),
            column: c0,
        },
        CellMatch {
            display_row: ViewRow(2),
            column: c0,
        },
    ];
    let mut from = None;
    for hit in expected {
        assert_eq!(
            find.step(from, 1).unwrap(),
            Some(FindStep {
                hit,
                wrapped: false
            })
        );
        from = Some(hit);
    }
    assert_eq!(
        find.step(from, 1).unwrap(),
        Some(FindStep {
            hit: expected[0],
            wrapped: true
        })
    );
    // One bitmap per requested column, in request order, low bit first.
    let highlight = find.highlight(&[c0, c1], crate::ViewRow(0), 3).unwrap();
    assert_eq!(highlight.n_rows, 3);
    assert_eq!(highlight.columns, [
        ColumnHighlight {
            column: c0,
            matched: vec![0b110],
        },
        ColumnHighlight {
            column: c1,
            matched: vec![0b001],
        },
    ]);
    // Only the requested (for example on-screen) columns are evaluated.
    assert_eq!(
        find.highlight(&[c1], crate::ViewRow(0), 3).unwrap().columns,
        [highlight.columns[1].clone()]
    );
    assert_eq!(doc.n_rows(), 4);
    assert_eq!(
        view.source_rows(crate::ViewRow(0), 3)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [0, 1, 3]
    );

    // Captured Find work remains tied to its own version after a newer view.
    let _other = doc.unfiltered();
    assert_eq!(
        find.highlight(&[c0, c1], crate::ViewRow(0), 3).unwrap(),
        highlight
    );
}

#[test]
fn find_rejects_invalid_scopes_queries_and_highlight_sizes() {
    let values: ArrayRef = Arc::new(StringArray::from_iter_values(["a", "b"]));
    let doc = document(vec![("value", values)]);
    let c0 = ColumnId::from_raw(0);
    let c1 = ColumnId::from_raw(1);
    for columns in [vec![c0, c0], vec![c0, c1]] {
        assert!(matches!(
            doc.find("a", &columns),
            Err(Error::Column(_) | Error::Find(_))
        ));
    }
    assert!(matches!(
        doc.find("   ", &[c0]),
        Err(Error::Column(_) | Error::Find(_))
    ));
    let find = doc.find("a", &[c0]).unwrap();
    assert_eq!(doc.find("a", &[]).unwrap().step(None, -1).unwrap(), None);
    let invalid = CellMatch {
        display_row: ViewRow(2),
        column: c0,
    };
    assert!(matches!(
        find.step(Some(invalid), -1),
        Err(Error::Find(FindError::InvalidCursorRow { .. }))
    ));
    let invalid = CellMatch {
        display_row: ViewRow(0),
        column: c1,
    };
    assert!(matches!(
        find.step(Some(invalid), 1),
        Err(Error::Find(FindError::InvalidCursorColumn { .. }))
    ));
    for count in [0, MAX_FIND_HIGHLIGHT_ROWS + 1] {
        assert!(matches!(
            find.highlight(&[c0], crate::ViewRow(0), count),
            Err(Error::Find(FindError::InvalidHighlightRows { .. }))
        ));
    }
    assert_eq!(
        find.highlight(&[c0], crate::ViewRow(0), MAX_FIND_HIGHLIGHT_ROWS)
            .unwrap()
            .n_rows,
        2
    );
    assert!(matches!(
        find.highlight(&[c1], crate::ViewRow(0), 1),
        Err(Error::Find(FindError::InvalidHighlightColumn { column })) if column == c1
    ));
}

#[test]
fn a_sparse_search_splits_the_cursor_row_and_crosses_batch_boundaries() {
    let left = StringArray::from_iter_values(
        (0..2100).map(|i| if i == 0 || i == 1024 { "hit" } else { "" }),
    );
    let right = StringArray::from_iter_values(
        (0..2100).map(|i| if i == 1024 || i == 2099 { "hit" } else { "" }),
    );
    let view = document(vec![("left", Arc::new(left)), ("right", Arc::new(right))]);
    let (left, right) = (ColumnId::from_raw(0), ColumnId::from_raw(1));
    let find = view.find("hit", &[left, right]).unwrap();
    let at = |row, column| CellMatch {
        display_row: ViewRow(row),
        column,
    };
    let cursor = Some(at(1024, left));
    for (by, hit, wrapped) in [
        (1, at(1024, right), false),
        (2, at(2099, right), false),
        (3, at(0, left), true),
        (-1, at(0, left), false),
        (-2, at(2099, right), true),
        (-3, at(1024, right), true),
        (-4, at(1024, left), true),
    ] {
        assert_eq!(
            find.step(cursor, by).unwrap(),
            Some(FindStep { hit, wrapped })
        );
    }
}

#[test]
fn steps_and_cursors_follow_the_captured_column_order() {
    let first: ArrayRef = Arc::new(StringArray::from(vec!["hit", "hit"]));
    let second: ArrayRef = Arc::new(StringArray::from(vec!["hit", "hit"]));
    let doc = document(vec![("first", first), ("second", second)]);
    let c0 = ColumnId::from_raw(0);
    let c1 = ColumnId::from_raw(1);
    let find = doc.find("hit", &[c1, c0]).unwrap();
    assert_eq!(
        find.counts_at(
            CellMatch {
                display_row: ViewRow(1),
                column: c1
            },
            || false
        )
        .unwrap(),
        Some(FindCounts {
            through: 3,
            total: 4
        })
    );
    let cells = [
        CellMatch {
            display_row: ViewRow(0),
            column: c1,
        },
        CellMatch {
            display_row: ViewRow(0),
            column: c0,
        },
        CellMatch {
            display_row: ViewRow(1),
            column: c1,
        },
        CellMatch {
            display_row: ViewRow(1),
            column: c0,
        },
    ];
    for (index, &from) in cells.iter().enumerate() {
        for by in [i64::MIN, -9, -4, -1, 0, 1, 4, 9, i64::MAX] {
            let dest = index as i128 + i128::from(by);
            let n = cells.len() as i128;
            assert_eq!(
                find.step(Some(from), by).unwrap(),
                Some(FindStep {
                    hit: cells[dest.rem_euclid(n) as usize],
                    wrapped: !(0..n).contains(&dest),
                })
            );
        }
    }
    let highlight = find.highlight(&[c0, c1], crate::ViewRow(0), 1).unwrap();
    assert!(highlight.columns.iter().all(|column| column.matched == [1]));
}
