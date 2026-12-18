use gewu_core::{ColumnSort, Dataset, ViewRow};

use super::{DisplayChange::*, TableTransition::*, *};
use crate::find;

fn setup() -> (TableSession, [ColumnId; 3]) {
    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), "score,group,note\n6,a,x\n2,b,y\n9,a,z\n").unwrap();
    let data = Arc::new(Dataset::open(file.path()).unwrap());
    let ids = ["score", "group", "note"].map(|name| data.column_id(name).unwrap());
    (TableSession::new(AppliedView::new(data)), ids)
}

fn ascending(column: ColumnId) -> SortEdit {
    SortEdit::SetDirection(ColumnSort {
        column,
        descending: false,
    })
}

fn start(change: TableTransition) -> QueryJob {
    let Start(job) = change else {
        panic!("expected a query to start")
    };
    job
}

fn publish(table: &mut TableSession, job: QueryJob) -> DisplayChange {
    let Publish(change) = table.finish(job.run()) else {
        panic!("expected the query to settle")
    };
    assert!(!table.is_running());
    change
}

#[test]
fn equivalent_filters_do_not_restart_or_replace_the_displayed_view() {
    let (mut table, [score, group, _]) = setup();
    let job = start(table.set_filter(group, Some(Filter::NotNull)));
    assert!(matches!(
        table.set_filter(score, Some(Filter::NotNull)),
        Requested
    ));
    let result = job.run();
    // Reinsert the first filter while the completed result is waiting for delivery.
    assert!(matches!(table.set_filter(group, None), Requested));
    assert!(matches!(
        table.set_filter(group, Some(Filter::NotNull)),
        Requested
    ));
    assert!(matches!(table.finish(result), Publish(Rows)));
    let displayed = table.snapshot().applied().view().clone();
    assert!(matches!(
        table.set_filter(score, Some(Filter::NotNull)),
        Requested
    ));
    assert!(Arc::ptr_eq(table.snapshot().applied().view(), &displayed));
}

#[test]
fn obsolete_failure_runs_only_the_latest_edit() {
    let (mut table, [score, ..]) = setup();
    let original = table.snapshot().applied().view().clone();
    let invalid = Filter::range(Some("invalid".into()), None, false);
    let failed = start(table.set_filter(score, Some(invalid))).run();
    assert!(matches!(table.clear_filters(), Requested));
    assert!(matches!(table.edit_sort(ascending(score)), Requested));
    let Continue(latest) = table.finish(failed) else {
        panic!()
    };
    assert!(table.is_running() && table.error().is_none());
    assert!(Arc::ptr_eq(table.snapshot().applied().view(), &original));
    assert_eq!(publish(&mut table, latest), Rows);
    let view = table.snapshot().applied().view();
    assert_eq!(
        view.source_rows(ViewRow(0), 3)
            .map(|r| r.0)
            .collect::<Vec<_>>(),
        [1, 0, 2]
    );
}

#[test]
fn another_sessions_result_leaves_the_active_job_running() {
    let (mut table, [score, ..]) = setup();
    let mut other = TableSession::new(table.snapshot().applied().clone());
    let job = start(table.edit_sort(ascending(score)));
    let foreign = start(other.edit_sort(ascending(score)));
    assert!(matches!(table.finish(foreign.run()), Ignored));
    assert!(table.is_running());
    assert_eq!(publish(&mut table, job), Rows);
}

#[test]
fn a_sort_during_filtering_keeps_the_finished_filter_without_publishing_it() {
    let (mut table, [score, ..]) = setup();
    let original = table.snapshot().applied().view().clone();
    let filtered = start(table.set_filter(score, Some(Filter::NotNull))).run();
    let rows = filtered.result.as_ref().unwrap().filtered().clone();
    assert!(matches!(table.edit_sort(ascending(score)), Requested));
    let Continue(next) = table.finish(filtered) else {
        panic!()
    };
    assert!(Arc::ptr_eq(&original, table.snapshot().applied().view()));
    assert_eq!(publish(&mut table, next), Rows);
    assert!(Arc::ptr_eq(&rows, table.snapshot().applied().filtered()));
}

#[test]
fn returning_to_displayed_filters_keeps_their_analyses() {
    let (mut table, [score, ..]) = setup();
    let analyses = table.snapshot().applied().analyses().clone();
    let filtered = start(table.set_filter(score, Some(Filter::NotNull))).run();
    assert!(matches!(table.clear_filters(), Requested));
    assert!(matches!(table.edit_sort(ascending(score)), Requested));
    let Continue(next) = table.finish(filtered) else {
        panic!()
    };
    assert_eq!(publish(&mut table, next), Rows);
    assert!(Arc::ptr_eq(
        &analyses,
        table.snapshot().applied().analyses()
    ));
}

#[test]
fn stale_commands_cannot_install_hidden_rules_or_replace_valid_ones() {
    let (mut table, [score, group, _]) = setup();
    let job = start(table.edit_sort(ascending(score)));
    assert!(matches!(
        table.edit_columns(ColumnEdit::Hide([group].into())),
        Publish(Visibility)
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
        assert!(matches!(table.edit_sort(edit), Ignored));
    }
    assert!(matches!(
        table.set_filter(group, Some(Filter::NotNull)),
        Ignored
    ));
    assert_eq!(table.requested(), &before);
    assert_eq!(publish(&mut table, job), Rows);
    assert_eq!(table.snapshot().applied().query().as_ref(), &before);
}

#[test]
fn obsolete_success_waits_for_the_remaining_sort_before_hiding() {
    let (mut table, all @ [score, group, note]) = setup();
    let job = start(table.edit_sort(ascending(score)));
    assert!(matches!(table.edit_sort(ascending(group)), Requested));
    let result = job.run();
    let hide = table.edit_columns(ColumnEdit::Hide([score].into()));
    assert!(matches!(hide, Requested));
    let Continue(next) = table.finish(result) else {
        panic!()
    };
    assert!(table.is_running());
    assert_eq!(table.snapshot().columns().ids(), all);
    assert!(table.snapshot().applied().query().sorts().is_empty());
    assert_eq!(table.requested().sorts()[0].column, group);
    assert_eq!(publish(&mut table, next), Rows);
    assert_eq!(table.snapshot().columns().ids(), [group, note]);
    assert_eq!(table.snapshot().applied().query().sorts()[0].column, group);
}

#[test]
fn a_failed_batch_hide_retains_the_latest_order_and_abandons_hides_before_retry() {
    let (mut table, [score, group, note]) = setup();
    let sort = start(table.edit_sort(ascending(group)));
    assert_eq!(publish(&mut table, sort), Rows);
    let sorted = table.snapshot().applied().clone();
    let hide = start(table.edit_columns(ColumnEdit::Hide([group, note].into())));
    let moved = table.edit_columns(ColumnEdit::Move { from: 2, to: 0 });
    assert!(matches!(moved, Publish(Reordered)));
    // The queued job must pick up the invalid range before it starts.
    let invalid = Filter::range(Some("invalid".into()), None, false);
    assert!(matches!(table.set_filter(score, Some(invalid)), Requested));
    assert_eq!(table.snapshot().columns().ids(), [note, score, group]);
    assert_eq!(publish(&mut table, hide), Unchanged);
    assert!(table.error().is_some());
    assert_eq!(table.snapshot().columns().ids(), [note, score, group]);
    assert!(Arc::ptr_eq(
        sorted.view(),
        table.snapshot().applied().view()
    ));
    assert_eq!(table.requested(), sorted.query().as_ref());
    let retry = start(table.edit_sort(SortEdit::Clear));
    assert!(table.error().is_none());
    assert_eq!(publish(&mut table, retry), Rows);
    assert_eq!(table.snapshot().columns().ids(), [note, score, group]);
    assert!(table.snapshot().applied().query().sorts().is_empty());
}

#[test]
fn showing_a_column_and_restoring_a_rule_withdraw_only_their_own_hides() {
    use ColumnEdit::{Hide, Show};

    let (mut table, all @ [score, group, note]) = setup();
    let job = start(table.edit_sort(ascending(score)));
    assert!(matches!(table.edit_columns(Hide(all.into())), Requested));
    // A second hide must not split the pending batch.
    assert!(matches!(table.edit_columns(Hide([note].into())), Requested));
    assert_eq!(table.snapshot().columns().ids(), all);
    assert!(matches!(table.edit_columns(Show([group].into())), Ignored));
    assert!(matches!(table.edit_sort(ascending(score)), Requested));
    assert_eq!(publish(&mut table, job), Rows);
    assert_eq!(table.snapshot().columns().ids(), [score, group]);
    let next = start(table.edit_columns(Hide([score].into())));
    assert!(matches!(table.edit_columns(Show([score].into())), Ignored));
    assert!(table.requested().sorts().is_empty());
    assert_eq!(publish(&mut table, next), Rows);
    assert_eq!(table.snapshot().columns().ids(), [score, group]);
}

#[test]
fn a_reverted_query_settles_hides_against_the_final_rules_and_order() {
    use ColumnEdit::{Hide, Move, RestoreOrder, Show};

    let (mut table, all @ [score, group, note]) = setup();
    let old = table.snapshot().applied().clone();
    let result = start(table.edit_sort(ascending(score))).run();
    assert!(matches!(
        table.edit_columns(Hide([score].into())),
        Requested
    ));
    assert!(matches!(table.edit_sort(ascending(score)), Requested));
    assert!(matches!(table.edit_sort(SortEdit::Clear), Requested));
    let moved = table.edit_columns(Move { from: 2, to: 0 });
    assert!(matches!(moved, Publish(Reordered)));
    assert!(table.is_running());
    assert_eq!(table.snapshot().columns().ids(), [note, score, group]);
    assert!(matches!(table.finish(result), Publish(Visibility)));
    assert!(!table.is_running());
    assert_eq!(table.snapshot().columns().ids(), [note, group]);
    assert!(matches!(
        table.edit_columns(Show([score].into())),
        Publish(Visibility)
    ));
    assert!(matches!(
        table.edit_columns(RestoreOrder),
        Publish(Reordered)
    ));
    assert_eq!(table.snapshot().columns().ids(), all);
    let current = table.snapshot().applied();
    assert!(Arc::ptr_eq(current.view(), old.view()));
    assert!(Arc::ptr_eq(current.analyses(), old.analyses()));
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
