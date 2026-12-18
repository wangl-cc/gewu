use std::io::Write;

use gewu_core::{ColumnId, ColumnSort, Dataset, Filter};

use super::*;
use crate::{SortEdit, find};

fn setup() -> (TableSession, ColumnId) {
    let mut file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    write!(file, "score,group,note\n6,a,hit\n2,b,hit\n9,a,hit\n").unwrap();
    let dataset = Arc::new(Dataset::open(file.path()).unwrap());
    let score = dataset.column_id("score").unwrap();
    (TableSession::new(AppliedView::new(dataset)), score)
}

const ROWS: DisplayChange = DisplayChange::Rows {
    columns_hidden: false,
};
const ROWS_AND_HIDE: DisplayChange = DisplayChange::Rows {
    columns_hidden: true,
};

fn start(change: TableTransition) -> QueryJob {
    let TableTransition::Start(job) = change else {
        panic!("expected a query to start")
    };
    job
}

fn sort(column: ColumnId, descending: bool) -> impl FnOnce(&mut TableQuery) {
    move |query| {
        query.edit_sort(SortEdit::Clear);
        query.edit_sort(SortEdit::SetDirection(ColumnSort { column, descending }));
    }
}

#[test]
fn filter_order_does_not_schedule_work_or_replace_the_displayed_view() {
    let (mut session, score) = setup();
    let group = session
        .snapshot()
        .applied()
        .dataset()
        .column_id("group")
        .unwrap();
    let set = |columns: [ColumnId; 2]| {
        move |query: &mut TableQuery| {
            query.clear_filters();
            for column in columns {
                query.set_filter(column, Filter::NotNull);
            }
        }
    };
    let first = start(session.edit(set([group, score]))).run();
    assert!(matches!(
        session.edit(set([score, group])),
        TableTransition::Requested
    ));
    assert!(matches!(
        session.finish(first),
        TableTransition::Settled(ROWS)
    ));
    let displayed = session.snapshot().applied().view().clone();
    assert!(matches!(
        session.edit(set([group, score])),
        TableTransition::Requested
    ));
    assert!(Arc::ptr_eq(session.snapshot().applied().view(), &displayed));
}

#[test]
fn obsolete_failure_runs_only_the_latest_edit() {
    let (mut session, score) = setup();
    let original = session.snapshot().applied().view().clone();
    let invalid = start(session.edit(sort(ColumnId::from_raw(99), false))).run();
    assert!(matches!(
        session.edit(sort(score, false)),
        TableTransition::Requested
    ));
    assert!(matches!(
        session.edit(sort(score, true)),
        TableTransition::Requested
    ));
    let TableTransition::Continue(latest) = session.finish(invalid) else {
        panic!("the latest sort must run after the obsolete failure");
    };
    assert!(Arc::ptr_eq(session.snapshot().applied().view(), &original));
    assert!(session.is_running());
    assert!(session.error().is_none());
    assert!(matches!(
        session.finish(latest.run()),
        TableTransition::Settled(ROWS)
    ));
    assert_eq!(
        session
            .snapshot()
            .applied()
            .view()
            .source_rows(gewu_core::ViewRow(0), 3)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [2, 0, 1]
    );
    assert!(!session.is_running());
}

#[test]
fn reverting_an_active_sort_discards_its_result_without_another_job() {
    let (mut session, score) = setup();
    let original = session.snapshot().applied().view().clone();
    let first = start(session.edit(sort(score, false))).run();
    assert!(matches!(
        session.edit(|q| q.edit_sort(SortEdit::Clear)),
        TableTransition::Requested
    ));
    assert!(matches!(
        session.finish(first),
        TableTransition::Settled(DisplayChange::Unchanged)
    ));
    assert!(Arc::ptr_eq(session.snapshot().applied().view(), &original));
    assert!(session.requested().sorts().is_empty());
    assert!(!session.is_running());
}

#[test]
fn a_failed_edit_restores_the_last_successful_query_and_allows_retry() {
    let (mut session, score) = setup();
    let first = start(session.edit(sort(score, false)));
    assert!(matches!(
        session.finish(first.run()),
        TableTransition::Settled(ROWS)
    ));
    let original = session.snapshot().applied().view().clone();
    let invalid = start(session.edit(sort(ColumnId::from_raw(99), false)));
    assert!(matches!(
        session.finish(invalid.run()),
        TableTransition::Settled(DisplayChange::Unchanged)
    ));
    assert!(session.error().is_some());
    assert!(Arc::ptr_eq(session.snapshot().applied().view(), &original));
    assert!(session.requested() == session.snapshot().applied().query().as_ref());
    let retry = start(session.edit(sort(score, true)));
    assert!(session.error().is_none());
    assert!(matches!(
        session.finish(retry.run()),
        TableTransition::Settled(ROWS)
    ));
    assert_eq!(
        session
            .snapshot()
            .applied()
            .view()
            .source_rows(gewu_core::ViewRow(0), 3)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [2, 0, 1]
    );
}

#[test]
fn another_sessions_result_leaves_the_active_job_running() {
    let (mut session, score) = setup();
    let mut other = TableSession::new(session.snapshot().applied().clone());
    let job = start(session.edit(sort(score, false)));
    let foreign = start(other.edit(sort(score, false)));
    assert!(matches!(
        session.finish(foreign.run()),
        TableTransition::Ignored
    ));
    assert!(session.is_running());
    assert!(matches!(
        session.finish(job.run()),
        TableTransition::Settled(ROWS)
    ));
}

#[test]
fn queued_work_reads_the_latest_request_when_the_worker_starts() {
    let (mut session, score) = setup();
    let queued = start(session.edit(sort(ColumnId::from_raw(99), false)));
    assert!(matches!(
        session.edit(sort(score, true)),
        TableTransition::Requested
    ));
    assert!(matches!(
        session.finish(queued.run()),
        TableTransition::Settled(ROWS)
    ));
    assert!(session.snapshot().applied().query().sorts()[0].descending);
}

#[test]
fn a_sort_during_filtering_keeps_the_finished_filter_without_publishing_it() {
    let (mut session, score) = setup();
    let original = session.snapshot().applied().view().clone();
    let filtered = start(session.edit(|q| q.set_filter(score, Filter::NotNull))).run();
    let rows = filtered.result.as_ref().unwrap().filtered().clone();
    assert!(matches!(
        session.edit(sort(score, true)),
        TableTransition::Requested
    ));
    let TableTransition::Continue(next) = session.finish(filtered) else {
        panic!()
    };
    assert!(Arc::ptr_eq(&original, session.snapshot().applied().view()));
    assert!(matches!(
        session.finish(next.run()),
        TableTransition::Settled(ROWS)
    ));
    assert!(Arc::ptr_eq(&rows, session.snapshot().applied().filtered()));
}

#[test]
fn returning_to_displayed_filters_keeps_their_analyses() {
    let (mut session, score) = setup();
    let rows = session.snapshot().applied().filtered().clone();
    let filtered = start(session.edit(|q| q.set_filter(score, Filter::NotNull))).run();
    assert!(matches!(
        session.edit(|q| {
            q.clear_filters();
            sort(score, true)(q);
        }),
        TableTransition::Requested
    ));
    let TableTransition::Continue(next) = session.finish(filtered) else {
        panic!()
    };
    assert!(matches!(
        session.finish(next.run()),
        TableTransition::Settled(ROWS)
    ));
    assert!(Arc::ptr_eq(&rows, session.snapshot().applied().filtered()));
}

fn ids(table: &TableSession) -> Vec<ColumnId> {
    table.snapshot().columns().ids()
}

fn ascending(column: ColumnId) -> SortEdit {
    SortEdit::SetDirection(ColumnSort {
        column,
        descending: false,
    })
}

#[test]
fn stale_commands_cannot_install_hidden_rules_or_replace_valid_ones() {
    let (mut table, score) = setup();
    let group = ids(&table)[1];
    let job = start(table.edit_sort(ascending(score)));
    assert!(matches!(
        table.edit_columns(ColumnEdit::Hide([group].into())),
        TableTransition::Columns(ColumnChange::Visibility)
    ));
    let before = table.requested().clone();
    for edit in [
        SortEdit::Cycle {
            column: group,
            multiple: false,
        },
        SortEdit::Choose {
            priority: Some(0),
            column: group,
        },
        ascending(group),
    ] {
        assert!(matches!(table.edit_sort(edit), TableTransition::Ignored));
    }
    assert!(matches!(
        table.set_filter(group, Some(Filter::NotNull)),
        TableTransition::Ignored
    ));
    assert_eq!(table.requested(), &before);
    assert!(matches!(
        table.finish(job.run()),
        TableTransition::Settled(ROWS)
    ));
    assert_eq!(table.snapshot().applied().query().as_ref(), &before);
}

#[test]
fn obsolete_success_waits_for_the_remaining_sort_before_hiding() {
    let (mut table, score) = setup();
    let original = ids(&table);
    let job = start(table.edit_sort(ascending(score)));
    assert!(matches!(
        table.edit_sort(ascending(original[1])),
        TableTransition::Requested
    ));
    let result = job.run();
    assert!(matches!(
        table.edit_columns(ColumnEdit::Hide([score].into())),
        TableTransition::Requested
    ));
    let TableTransition::Continue(next) = table.finish(result) else {
        panic!()
    };
    assert!(table.is_running());
    assert_eq!(ids(&table), original);
    assert!(table.snapshot().applied().query().sorts().is_empty());
    assert_eq!(table.requested().sorts()[0].column, original[1]);
    assert!(matches!(
        table.finish(next.run()),
        TableTransition::Settled(ROWS_AND_HIDE)
    ));
    assert_eq!(ids(&table), original[1..]);
    assert_eq!(
        table.snapshot().applied().query().sorts()[0].column,
        original[1]
    );
}

#[test]
fn a_failed_batch_hide_retains_the_latest_order_and_abandons_hides_before_retry() {
    let (mut table, score) = setup();
    let all = ids(&table);
    let (group, note) = (all[1], all[2]);
    let job = start(table.edit_sort(ascending(group)));
    assert!(matches!(
        table.finish(job.run()),
        TableTransition::Settled(_)
    ));
    let sorted = table.snapshot().clone();
    let hide = start(table.edit_columns(ColumnEdit::Hide([group, note].into())));
    assert!(matches!(
        table.edit_columns(ColumnEdit::Move { from: 2, to: 0 }),
        TableTransition::Columns(ColumnChange::Reordered)
    ));
    let invalid = Filter::range(Some("invalid".into()), None, false);
    assert!(matches!(
        table.set_filter(score, Some(invalid)),
        TableTransition::Requested
    ));
    assert_eq!(ids(&table), [note, score, group]);
    assert!(matches!(
        table.finish(hide.run()),
        TableTransition::Settled(DisplayChange::Unchanged)
    ));
    assert!(table.error().is_some());
    assert_eq!(ids(&table), [note, score, group]);
    assert!(Arc::ptr_eq(
        sorted.applied().view(),
        table.snapshot().applied().view()
    ));
    assert_eq!(table.requested(), sorted.applied().query().as_ref());
    let retry = start(table.edit_sort(SortEdit::Clear));
    assert!(matches!(
        table.finish(retry.run()),
        TableTransition::Settled(ROWS)
    ));
    assert_eq!(ids(&table), [note, score, group]);
}

#[test]
fn a_show_and_a_restored_rule_each_withdraw_only_their_own_hide() {
    let (mut table, score) = setup();
    let all = ids(&table);
    let job = start(table.edit_sort(ascending(score)));
    assert!(matches!(
        table.edit_columns(ColumnEdit::Hide(all.iter().copied().collect())),
        TableTransition::Requested
    ));
    assert_eq!(ids(&table), all);
    // Repeating a hide before the worker starts cannot split the pending batch.
    assert!(matches!(
        table.edit_columns(ColumnEdit::Hide([all[2]].into())),
        TableTransition::Requested
    ));
    assert_eq!(ids(&table), all);
    assert!(matches!(
        table.edit_columns(ColumnEdit::Show([all[1]].into())),
        TableTransition::Ignored
    ));
    assert!(matches!(
        table.edit_sort(ascending(score)),
        TableTransition::Requested
    ));
    assert!(matches!(
        table.finish(job.run()),
        TableTransition::Settled(ROWS_AND_HIDE)
    ));
    assert_eq!(ids(&table), all[..2]);
    let next = start(table.edit_columns(ColumnEdit::Hide([score].into())));
    assert!(matches!(
        table.edit_columns(ColumnEdit::Show([score].into())),
        TableTransition::Ignored
    ));
    assert!(table.requested().sorts().is_empty());
    assert!(matches!(
        table.finish(next.run()),
        TableTransition::Settled(ROWS)
    ));
    assert_eq!(ids(&table), all[..2]);
}

#[test]
fn a_reverted_query_settles_hides_against_the_final_rules_and_order() {
    let (mut table, score) = setup();
    let old = table.snapshot().clone();
    let all = ids(&table);
    let result = start(table.edit_sort(ascending(score))).run();
    assert!(matches!(
        table.edit_columns(ColumnEdit::Hide([score].into())),
        TableTransition::Requested
    ));
    assert!(matches!(
        table.edit_sort(ascending(score)),
        TableTransition::Requested
    ));
    assert!(matches!(
        table.edit_sort(SortEdit::Clear),
        TableTransition::Requested
    ));
    assert!(matches!(
        table.edit_columns(ColumnEdit::Move { from: 2, to: 0 }),
        TableTransition::Columns(ColumnChange::Reordered)
    ));
    assert!(table.is_running());
    assert_eq!(ids(&table), [all[2], score, all[1]]);
    assert!(matches!(
        table.finish(result),
        TableTransition::Settled(DisplayChange::Columns(ColumnChange::Visibility))
    ));
    assert_eq!(ids(&table), [all[2], all[1]]);
    assert!(!table.is_running());
    assert!(matches!(
        table.edit_columns(ColumnEdit::Show([score].into())),
        TableTransition::Columns(_)
    ));
    assert!(matches!(
        table.edit_columns(ColumnEdit::RestoreOrder),
        TableTransition::Columns(ColumnChange::Reordered)
    ));
    assert_eq!(ids(&table), all);
    assert!(Arc::ptr_eq(
        table.snapshot().applied().view(),
        old.applied().view()
    ));
    assert!(std::ptr::eq(
        table.snapshot().applied().analyses(),
        old.applied().analyses()
    ));
}

#[test]
fn find_resumes_once_on_the_settled_rows_and_columns() {
    let (mut table, score) = setup();
    let all = ids(&table);
    let note = all[2];
    let first = start(table.edit_sort(ascending(score)));
    assert!(matches!(
        table.finish(first.run()),
        TableTransition::Settled(_)
    ));
    let mut find = find::FindSession::new(table.snapshot());
    find.open();
    let old = find.set_text("hit").step.unwrap();
    let job = start(table.edit_columns(ColumnEdit::Hide([score].into())));
    assert!(
        find.set_scope(&table, DisplayChange::Unchanged)
            .step
            .is_none()
    );
    let TableTransition::Columns(change) = table.edit_columns(ColumnEdit::Move { from: 2, to: 0 })
    else {
        panic!()
    };
    assert!(
        find.set_scope(&table, DisplayChange::Columns(change))
            .step
            .is_none()
    );
    assert!(find.set_viewport(0..3, vec![note]).highlight.is_none());
    let TableTransition::Settled(change) = table.finish(job.run()) else {
        panic!()
    };
    assert_eq!(change, ROWS_AND_HIDE);
    let work = find.set_scope(&table, change);
    assert!(work.highlight.is_none() && work.count.is_none());
    assert!(find.step_finished(old.run()).reveal.is_none());
    let current = find.step_finished(work.step.unwrap().run());
    let hit = current.reveal.unwrap();
    assert_eq!(hit.column, note);
    assert_eq!(hit.display_row.0, 0);
    assert!(current.step.is_none() && current.count.is_some());
    assert!(find.set_viewport(0..3, vec![note]).highlight.is_some());
}

#[test]
fn only_worker_payloads_need_to_cross_threads() {
    fn send<T: Send>() {}
    send::<QueryJob>();
    send::<QueryResult>();
    send::<find::StepJob>();
    send::<find::CountJob>();
    send::<find::HighlightJob>();
    send::<Arc<crate::Analyses>>();
}
