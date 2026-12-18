//! Shared datasets and isolated window fixtures for panel workflows.
use std::{cell::RefCell, rc::Rc, sync::Arc};

use gewu_app::AppliedView;
use gewu_core::{Dataset, Filter};
use gpui_kit::{
    AppContext, Bounds, Point, TestAppContext, VisualTestContext, WindowBounds, WindowOptions, px,
    size, test::TestWindowExt,
};

use super::{FilterEditor, FilterEvent};

#[path = "filter_tests.rs"]
mod filter;
#[path = "inspector_tests.rs"]
mod inspector;
#[path = "range_tests.rs"]
mod range;

pub(super) fn dataset() -> AppliedView {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/workflow.csv");
    AppliedView::new(Arc::new(Dataset::open(path).unwrap()))
}

fn options() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: Point::default(),
            size: size(px(850.), px(720.)),
        })),
        ..Default::default()
    }
}

fn settle(ui: &mut VisualTestContext) {
    ui.run_until_parked();
    ui.update(|window, cx| window.render_frame(cx));
    ui.run_until_parked();
}

/// The two long values have identical previews. Only their trailing, multiline text differs.
pub(super) fn long_values() -> (AppliedView, String) {
    use std::io::Write;
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("long-values.csv");
    let mut csv = std::fs::File::create(&path).unwrap();
    writeln!(csv, "value").unwrap();
    let prefix = format!("x{}", "界".repeat(350_000));
    let chosen = format!("{prefix}\nBÉTA[2]");
    for value in [
        format!("{prefix}\nalpha"),
        chosen.clone(),
        "line\r\nbreak".into(),
    ] {
        writeln!(csv, "\"{value}\"").unwrap();
    }
    drop(csv);
    (
        AppliedView::new(Arc::new(Dataset::open(path).unwrap())),
        chosen,
    )
}

fn filter_app() -> TestAppContext {
    let app = TestAppContext::single();
    app.update(|cx| {
        gpui_kit::init(cx);
        crate::keymap::init(cx);
    });
    app
}

type Submission = (gewu_core::ColumnId, Option<Filter>);

struct Submissions {
    latest: Rc<RefCell<Option<Submission>>>,
    _events: gpui_kit::Subscription,
}

impl Submissions {
    fn take(&self) -> Submission {
        self.latest.borrow_mut().take().expect("Apply event")
    }
}

fn open_filter_editor(
    app: &TestAppContext,
    snapshot: AppliedView,
    column: gewu_core::ColumnInfo,
    requested_filter: Option<&Filter>,
) -> (VisualTestContext, Submissions) {
    let submitted = Rc::new(RefCell::new(None));
    let events = submitted.clone();
    let (handle, editor) = crate::ui_fixture::open_window(app, |cx| {
        let requested_filter = requested_filter.cloned();
        gpui_kit::open_window(options(), cx, move |w, cx| {
            cx.new(|cx| FilterEditor::new(&snapshot, column, requested_filter.as_ref(), w, cx))
        })
    });
    let subscription = app.update(|cx| {
        cx.subscribe(&editor, move |_, ev, _| {
            if let FilterEvent::Apply(id, filter) = ev {
                *events.borrow_mut() = Some((*id, filter.clone()));
            }
        })
    });
    let mut ui = VisualTestContext::from_window(handle, app);
    settle(&mut ui);
    (ui, Submissions {
        latest: submitted,
        _events: subscription,
    })
}

#[test]
fn pending_panel_reads_do_not_retain_a_replaced_sort_order() {
    use gewu_app::{SortEdit, TableSession, TableTransition};
    use gewu_core::ColumnSort;

    use super::Inspector;

    let app = TestAppContext::single();
    let (handle, _) = crate::ui_fixture::open_window(&app, |cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options(), cx, move |_, cx| cx.new(|_| gpui_kit::Empty))
    });
    let mut ui = VisualTestContext::from_window(handle, &app);
    let panels = ui.update(|window, cx| {
        let mut table = TableSession::new(dataset());
        let score = table.snapshot().columns().schema()[1].clone();
        let TableTransition::Start(sort) = table.edit_sort(SortEdit::SetDirection(ColumnSort {
            column: score.id,
            descending: true,
        })) else {
            panic!()
        };
        assert!(matches!(
            table.finish(sort.run()),
            TableTransition::Publish(_)
        ));
        let snapshot = table.snapshot();
        let old = Arc::downgrade(snapshot.applied().view());
        let inspector = cx.new(|cx| Inspector::new(snapshot, cx));
        let editor = cx.new(|cx| FilterEditor::new(snapshot.applied(), score, None, window, cx));
        // Deliver a sort-only update before either panel's queued task can run.
        let TableTransition::Start(clear) = table.edit_sort(SortEdit::Clear) else {
            panic!()
        };
        assert!(matches!(
            table.finish(clear.run()),
            TableTransition::Publish(_)
        ));
        let current = table.snapshot();
        inspector.update(cx, |p, cx| p.set_context(current, cx));
        editor.update(cx, |p, cx| p.set_snapshot(current.applied(), cx));
        assert!(
            old.upgrade().is_none(),
            "queued analysis retained the previous order"
        );
        let remaining = Arc::downgrade(current.applied().view());
        drop(table);
        assert!(
            remaining.upgrade().is_none(),
            "an open panel retained the current order"
        );
        (inspector, editor)
    });
    ui.run_until_parked();
    drop(panels);
}
