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
            cx.new(|cx| FilterEditor::new(snapshot, column, requested_filter.as_ref(), w, cx))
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
