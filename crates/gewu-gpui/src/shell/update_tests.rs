use std::{fs, time::Duration};

use super::{CHECK_INTERVAL, CheckHistory, RETRY_INTERVAL, next_check_after};

#[test]
fn unwritable_state_keeps_the_check_interval_and_retry_delay() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("blocked");
    fs::write(&file, "").unwrap();
    let mut history = CheckHistory::new(Some(file.join("state.json")));
    let now = 172_800.;
    assert!(history.record(now).is_err());
    for interval in [CHECK_INTERVAL, RETRY_INTERVAL] {
        assert_eq!(
            history.delay(now + 60., interval),
            Duration::from_secs_f64(interval - 60.)
        );
    }
}

#[test]
fn next_check_deadline_accounts_for_elapsed_time_retries_and_clock_changes() {
    let now = 172_800.;
    assert_eq!(next_check_after(now, 0., CHECK_INTERVAL), Duration::ZERO);
    assert_eq!(
        next_check_after(now, now - 60., CHECK_INTERVAL),
        Duration::from_secs(86_340)
    );
    assert_eq!(
        next_check_after(now, now - 60., RETRY_INTERVAL),
        Duration::from_secs(3_540)
    );
    assert_eq!(
        next_check_after(now, now + 60., CHECK_INTERVAL),
        Duration::from_secs(86_400)
    );
}
