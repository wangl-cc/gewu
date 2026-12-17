use std::io::Write;

use gewu_core::{ColumnFilter, ColumnId, ColumnSort, Dataset, Filter};

use super::*;

fn setup() -> (QuerySession, ColumnId) {
    let mut file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    write!(file, "score,group\n6,a\n2,b\n9,a\n").unwrap();
    let dataset = Arc::new(Dataset::open(file.path()).unwrap());
    let score = dataset.column_id("score").unwrap();
    (QuerySession::new(AppliedView::new(dataset)), score)
}

fn sort(column: ColumnId, descending: bool) -> impl FnOnce(&mut TableQuery) {
    move |query| query.sorts = vec![ColumnSort { column, descending }]
}

#[test]
fn filter_order_does_not_schedule_work_or_replace_the_displayed_view() {
    let (mut session, score) = setup();
    let group = session.displayed().dataset().column_id("group").unwrap();
    let first = session
        .edit(|query| {
            query.filters = [group, score]
                .map(|column| ColumnFilter {
                    column,
                    filter: Filter::NotNull,
                })
                .into();
        })
        .unwrap();
    assert!(session.edit(|query| query.filters.reverse()).is_none());
    assert!(matches!(
        session.finish(first.run()),
        QueryCompletion::Installed(_)
    ));
    let displayed = session.displayed().view().clone();
    assert!(session.edit(|query| query.filters.reverse()).is_none());
    assert!(Arc::ptr_eq(session.displayed().view(), &displayed));
}

#[test]
fn obsolete_failure_runs_only_the_latest_edit() {
    let (mut session, score) = setup();
    let original = session.displayed().view().clone();
    let invalid = session
        .edit(sort(ColumnId::from_raw(99), false))
        .unwrap()
        .run();
    assert!(session.edit(sort(score, false)).is_none());
    assert!(session.edit(sort(score, true)).is_none());
    let QueryCompletion::Run(latest) = session.finish(invalid) else {
        panic!("the latest sort must run after the obsolete failure");
    };
    assert!(Arc::ptr_eq(session.displayed().view(), &original));
    assert!(session.is_running());
    assert!(session.error().is_none());
    assert!(matches!(
        session.finish(latest.run()),
        QueryCompletion::Installed(_)
    ));
    assert_eq!(
        session
            .displayed()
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
    let original = session.displayed().view().clone();
    let first = session.edit(sort(score, false)).unwrap().run();
    assert!(session.edit(|q| q.sorts.clear()).is_none());
    assert!(matches!(
        session.finish(first),
        QueryCompletion::Reverted(_)
    ));
    assert!(Arc::ptr_eq(session.displayed().view(), &original));
    assert!(session.requested().sorts.is_empty());
    assert!(!session.is_running());
}

#[test]
fn a_failed_edit_restores_the_last_successful_query_and_allows_retry() {
    let (mut session, score) = setup();
    let first = session.edit(sort(score, false)).unwrap();
    assert!(matches!(
        session.finish(first.run()),
        QueryCompletion::Installed(_)
    ));
    let original = session.displayed().view().clone();
    let invalid = session.edit(sort(ColumnId::from_raw(99), false)).unwrap();
    assert!(matches!(
        session.finish(invalid.run()),
        QueryCompletion::Failed
    ));
    assert!(session.error().is_some());
    assert!(Arc::ptr_eq(session.displayed().view(), &original));
    assert!(session.requested() == session.displayed().query().as_ref());
    let retry = session.edit(sort(score, true)).unwrap();
    assert!(session.error().is_none());
    assert!(matches!(
        session.finish(retry.run()),
        QueryCompletion::Installed(_)
    ));
    assert_eq!(
        session
            .displayed()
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
    let mut other = QuerySession::new(session.displayed().clone());
    let job = session.edit(sort(score, false)).unwrap();
    let foreign = other.edit(sort(score, false)).unwrap();
    assert!(matches!(
        session.finish(foreign.run()),
        QueryCompletion::Ignored
    ));
    assert!(session.is_running());
    assert!(matches!(
        session.finish(job.run()),
        QueryCompletion::Installed(_)
    ));
}

#[test]
fn queued_work_reads_the_latest_request_when_the_worker_starts() {
    let (mut session, score) = setup();
    let queued = session.edit(sort(ColumnId::from_raw(99), false)).unwrap();
    assert!(session.edit(sort(score, true)).is_none());
    assert!(matches!(
        session.finish(queued.run()),
        QueryCompletion::Installed(_)
    ));
    assert!(session.displayed().query().sorts[0].descending);
}

#[test]
fn a_sort_during_filtering_keeps_the_finished_filter_without_publishing_it() {
    let (mut session, score) = setup();
    let original = session.displayed().view().clone();
    let filtered = session
        .edit(|q| {
            q.filters.push(ColumnFilter {
                column: score,
                filter: Filter::NotNull,
            })
        })
        .unwrap()
        .run();
    let rows = filtered.result.as_ref().unwrap().filtered().clone();
    assert!(session.edit(sort(score, true)).is_none());
    let QueryCompletion::Run(next) = session.finish(filtered) else {
        panic!()
    };
    assert!(Arc::ptr_eq(&original, session.displayed().view()));
    assert!(matches!(
        session.finish(next.run()),
        QueryCompletion::Installed(_)
    ));
    assert!(Arc::ptr_eq(&rows, session.displayed().filtered()));
}

#[test]
fn returning_to_displayed_filters_keeps_their_analyses() {
    let (mut session, score) = setup();
    let rows = session.displayed().filtered().clone();
    let filtered = session
        .edit(|q| {
            q.filters.push(ColumnFilter {
                column: score,
                filter: Filter::NotNull,
            })
        })
        .unwrap()
        .run();
    assert!(
        session
            .edit(|q| {
                q.filters.clear();
                sort(score, true)(q);
            })
            .is_none()
    );
    let QueryCompletion::Run(next) = session.finish(filtered) else {
        panic!()
    };
    assert!(matches!(
        session.finish(next.run()),
        QueryCompletion::Installed(_)
    ));
    assert!(Arc::ptr_eq(&rows, session.displayed().filtered()));
}

#[test]
fn a_failed_request_abandons_its_hides_before_retry() {
    let (mut session, score) = setup();
    let job = session.edit(sort(score, false)).unwrap();
    assert!(matches!(
        session.hide(&[score].into()),
        Hide::Deferred(None)
    ));
    assert!(session.edit(sort(ColumnId::from_raw(99), false)).is_none());
    assert!(matches!(session.finish(job.run()), QueryCompletion::Failed));
    let other = session.displayed().dataset().column_id("group").unwrap();
    let retry = session.edit(sort(other, false)).unwrap();
    assert!(
        matches!(session.finish(retry.run()), QueryCompletion::Installed(ids) if ids.is_empty())
    );
}

#[test]
fn only_committed_hides_survive_a_withdrawal_and_a_restored_rule() {
    let (mut session, score) = setup();
    let other = session.displayed().dataset().column_id("group").unwrap();
    let job = session.edit(sort(score, false)).unwrap();
    assert!(matches!(
        session.hide(&[score, other].into()),
        Hide::Deferred(None)
    ));
    session.withdraw_hide(&[other].into());
    assert!(session.edit(sort(score, true)).is_none());
    assert!(matches!(session.finish(job.run()), QueryCompletion::Installed(ids) if ids.is_empty()));
    let Hide::Deferred(Some(job)) = session.hide(&[score].into()) else {
        panic!()
    };
    assert!(
        matches!(session.finish(job.run()), QueryCompletion::Installed(ids) if ids == [score].into())
    );
}
