use std::sync::Arc;

use gewu_core::{Dataset, Export, ExportOptions, FileType};
use gpui_kit::{ClipboardItem, TestAppContext};

use super::{CopyRequest, write_text};

fn tsv_job() -> gewu_core::Result<Export> {
    let data = Arc::new(
        Dataset::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/workflow.csv")).unwrap(),
    );
    let column = data.column_infos()[0].id;
    data.unfiltered()
        .unsorted()
        .export(&[column], FileType::Tsv)
}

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
        let job = first.encoder.prepare(tsv_job).unwrap();
        let second = CopyRequest::begin(cx);
        assert!(!first.is_current(cx));
        assert!(matches!(
            job.write_to_memory(&ExportOptions::default(), 1024),
            Err(gewu_core::Error::Export(gewu_core::ExportError::Cancelled))
        ));
        let other = second.encoder.prepare(tsv_job).unwrap();
        drop(first);
        assert!(second.is_current(cx));
        write_text("newer".into(), cx);
        assert!(matches!(
            other.write_to_memory(&ExportOptions::default(), 1024),
            Err(gewu_core::Error::Export(gewu_core::ExportError::Cancelled))
        ));
    });
}

#[test]
fn closing_a_table_cancels_preparing_and_active_writers() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let request = CopyRequest::begin(cx);
        let worker = request.encoder.clone();
        drop(request);
        assert!(matches!(
            worker.prepare(|| panic!("cancelled before the worker started")),
            Err(gewu_core::Error::Export(gewu_core::ExportError::Cancelled))
        ));

        let request = CopyRequest::begin(cx);
        let worker = request.encoder.clone();
        assert!(matches!(
            worker.prepare(|| {
                drop(request);
                tsv_job()
            }),
            Err(gewu_core::Error::Export(gewu_core::ExportError::Cancelled))
        ));

        let request = CopyRequest::begin(cx);
        let job = request.encoder.prepare(tsv_job).unwrap();
        drop(request);
        assert!(matches!(
            job.write_to_memory(&ExportOptions::default(), 1024),
            Err(gewu_core::Error::Export(gewu_core::ExportError::Cancelled))
        ));
    });
}
