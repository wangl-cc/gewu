use std::{io::Write, sync::Arc};

use gewu_core::{CellMatch, ColumnHighlight, ColumnId, Dataset, FindHighlight, ViewRow};

use super::{CellHighlight, FindSession, FindStatus, Highlights, MatchCount};
use crate::{AppliedView, ColumnChange, ColumnEdit, DisplayChange, TableSession, TableTransition};

fn table(values: &[&str]) -> TableSession {
    let mut file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    writeln!(file, "name").unwrap();
    for value in values {
        writeln!(file, "{value}").unwrap();
    }
    let source = Arc::new(Dataset::open(file.path()).unwrap());
    TableSession::new(AppliedView::new(source))
}

fn session(values: &[&str]) -> (FindSession, ColumnId) {
    let table = table(values);
    let column = table.snapshot().columns().schema()[0].id;
    let mut session = FindSession::new(table.snapshot());
    session.open();
    (session, column)
}

/// Type `text` and run the step it starts.
fn type_text(find: &mut FindSession, text: &str) -> super::StepResult {
    find.set_text(text).step.unwrap().run()
}

fn at(row: u64, column: ColumnId) -> CellMatch {
    CellMatch {
        display_row: ViewRow(row),
        column,
    }
}

#[test]
fn queued_steps_cancel_or_wrap_with_their_net_direction() {
    let (mut find, column) = session(&["hit"; 300]);
    let first = type_text(&mut find, "hit");
    assert!(find.step(1).step.is_none());
    assert!(find.step(-1).step.is_none());
    let work = find.step_finished(first);
    assert!(work.step.is_none());
    assert_eq!(work.reveal, Some(at(0, column)));

    let next = find.step(1).step.unwrap();
    assert!(find.step(-300).step.is_none());
    assert!(find.step(-2).step.is_none());
    let queued = find.step_finished(next.run()).step.unwrap();
    let result = find.step_finished(queued.run());
    assert_eq!(result.reveal, Some(at(299, column)));
    assert!(matches!(find.status(), FindStatus::At {
        wrapped: true,
        ..
    }));
}

#[test]
fn steps_requested_while_one_runs_add_up_and_run_next() {
    let (mut find, column) = session(&["hit", "miss", "hit", "hit"]);
    let typed = find.set_text("hit").step.unwrap();
    assert!(typed.debounce);
    assert!(find.step(1).step.is_none());
    assert!(find.step(1).step.is_none());
    assert!(matches!(find.status(), FindStatus::Searching {
        from: None
    }));
    let work = find.step_finished(typed.run());
    assert_eq!(work.reveal, Some(at(0, column)));
    assert!(work.count.is_some());
    let queued = work.step.unwrap();
    assert!(!queued.debounce);
    let work = find.step_finished(queued.run());
    assert_eq!(work.reveal, Some(at(3, column)));
    assert!(work.step.is_none());
    assert_eq!(find.current(), Some(at(3, column)));
}

#[test]
fn results_of_a_replaced_search_are_ignored() {
    let (mut find, column) = session(&["alpha", "beta"]);
    let stale = find.set_text("alpha").step.unwrap();
    let current = find.set_text("beta").step.unwrap();
    let work = find.step_finished(stale.run());
    assert!(work.reveal.is_none() && work.step.is_none());
    assert!(matches!(find.status(), FindStatus::Searching { .. }));
    assert_eq!(
        find.step_finished(current.run()).reveal,
        Some(at(1, column))
    );
}

#[test]
fn the_count_follows_navigation_from_its_starting_match_and_wraps() {
    let (mut find, column) = session(&["hit", "hit", "hit"]);
    let typed = type_text(&mut find, "hit");
    let work = find.step_finished(typed);
    let count = work.count.unwrap();
    assert_eq!(find.count(), Some(MatchCount::Counting));
    let work = find.step(1);
    find.step_finished(work.step.unwrap().run());
    let work = find.step(1);
    assert_eq!(
        find.step_finished(work.step.unwrap().run()).reveal,
        Some(at(2, column))
    );
    find.count_finished(count.run());
    assert_eq!(
        find.count(),
        Some(MatchCount::At {
            position: 3,
            total: 3
        })
    );
    let work = find.step(1);
    find.step_finished(work.step.unwrap().run());
    assert!(matches!(find.status(), FindStatus::At {
        wrapped: true,
        ..
    }));
    assert_eq!(
        find.count(),
        Some(MatchCount::At {
            position: 1,
            total: 3
        })
    );
}

#[test]
fn closing_or_an_empty_scope_starts_no_work() {
    let (mut find, _) = session(&["hit"]);
    find.close();
    let work = find.set_text("hit");
    assert!(work.step.is_none() && work.highlight.is_none());
    find.open();
    let mut table = table(&["hit"]);
    let column = table.snapshot().columns().schema()[0].id;
    let TableTransition::Columns(change) = table.edit_columns(ColumnEdit::Hide([column].into()))
    else {
        panic!()
    };
    assert!(
        find.set_scope(&table, DisplayChange::Columns(change))
            .step
            .is_none()
    );
    assert!(!find.can_navigate());
}

#[test]
fn reordering_keeps_the_current_match_and_recounts_it() {
    let (mut find, column) = session(&["hit", "hit"]);
    let typed = type_text(&mut find, "hit");
    let work = find.step_finished(typed);
    assert_eq!(work.reveal, Some(at(0, column)));
    let table = table(&["hit", "hit"]);
    let work = find.set_scope(&table, DisplayChange::Columns(ColumnChange::Reordered));
    assert!(work.step.is_none() && work.count.is_some());
    assert_eq!(find.current(), Some(at(0, column)));
    let work = find.set_scope(&table, DisplayChange::Columns(ColumnChange::Visibility));
    assert!(work.step.is_some());
    assert_eq!(find.current(), None);
}

#[test]
fn only_navigation_and_classified_hits_confirm_a_highlight() {
    let (mut find, column) = session(&["a needle", "prefix", "plain"]);
    assert!(find.cell_highlight(column, ViewRow(0)).is_none());
    let work = find.set_text("needle");
    assert!(matches!(
        find.cell_highlight(column, ViewRow(0)),
        Some(CellHighlight::Candidate(_))
    ));
    find.step_finished(work.step.unwrap().run());
    assert!(matches!(
        find.cell_highlight(column, ViewRow(0)),
        Some(CellHighlight::Confirmed(_))
    ));
    let work = find.set_viewport(0..3, vec![column]);
    find.highlight_finished(work.highlight.unwrap().run());
    assert!(find.cell_highlight(column, ViewRow(2)).is_none());
}

#[test]
fn batched_highlight_uses_relative_rows_across_cache_blocks() {
    let column = ColumnId::from_raw(3);
    let mut highlights = Highlights::default();
    // A 67-row result starting at display row 64, with matches straddling
    // the cache boundary and a final match in the partial block.
    highlights.store(FindHighlight {
        start: ViewRow(64),
        n_rows: 67,
        columns: vec![ColumnHighlight {
            column,
            matched: vec![0, 0, 0, 0, 0, 0, 0, 0b1000_0000, 0b0000_0101],
        }],
    });
    let hits: Vec<_> = (0..192)
        .filter(|&row| highlights.cached_match(column, ViewRow(row)) == Some(true))
        .collect();
    assert_eq!(hits, [127, 128, 130]);
}

#[test]
fn highlights_stop_at_a_shorter_view_before_the_next_viewport_arrives() {
    let (mut find, column) = session(&["hit"; 150]);
    let shorter = table(&["hit"]);
    find.set_text("hit");
    find.set_viewport(128..150, vec![column]);
    assert!(
        find.set_scope(&shorter, DisplayChange::Rows {
            columns_hidden: false
        })
        .highlight
        .is_none()
    );

    let job = find.set_viewport(0..150, vec![column]).highlight.unwrap();
    assert!(find.highlight_finished(job.run()).highlight.is_none());
    assert_eq!(find.cached_match(column, ViewRow(0)), Some(true));
}

#[test]
fn highlights_read_uncached_visible_blocks_in_one_batch() {
    let values = vec!["hit"; 200];
    let (mut find, column) = session(&values);
    let typed = type_text(&mut find, "hit");
    find.step_finished(typed);
    let job = find.set_viewport(0..130, vec![column]).highlight.unwrap();
    assert_eq!((job.start, job.rows), (ViewRow(0), 192));
    assert!(find.set_viewport(0..130, vec![column]).highlight.is_none());
    assert!(find.highlight_finished(job.run()).highlight.is_none());
    assert_eq!(find.cached_match(column, ViewRow(129)), Some(true));
    assert!(
        find.set_viewport(150..190, vec![column])
            .highlight
            .is_none()
    );
    let next = find.set_viewport(150..200, vec![column]).highlight.unwrap();
    assert_eq!((next.start, next.rows), (ViewRow(192), 64));
}
