use std::sync::atomic::Ordering;

use gpui_kit::{ClipboardItem, TestAppContext};

use super::{CopyRequest, write_text};

#[test]
fn clipboard_writes_outside_gewu_invalidate_a_pending_table_copy() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let request = CopyRequest::begin(cx);
        assert!(request.is_current(cx));
        cx.write_to_clipboard(ClipboardItem::new_string("newer text".into()));
        assert!(!request.is_current(cx));
        assert!(CopyRequest::begin(cx).is_current(cx));
    });
}

#[test]
fn replacing_a_copy_cancels_the_previous_tsv_writer() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let first = CopyRequest::begin(cx);
        let worker = first.cancelled.clone();
        let second = CopyRequest::begin(cx);
        assert!(!first.is_current(cx));
        assert!(worker.load(Ordering::Relaxed));
        drop(first);
        assert!(second.is_current(cx));
        write_text("newer".into(), cx);
        assert!(second.cancelled.load(Ordering::Relaxed));
    });
}

#[test]
fn closing_a_table_cancels_the_worker_and_releases_clipboard_priority() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let request = CopyRequest::begin(cx);
        let worker = request.cancelled.clone();
        assert!(super::has_pending_copy(cx));
        drop(request);
        assert!(worker.load(Ordering::Relaxed));
        assert!(!super::has_pending_copy(cx));
    });
}
