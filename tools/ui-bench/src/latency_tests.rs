use std::{cell::Cell, rc::Rc};

use gpui_kit::{AppContext, TestAppContext, VisualTestContext, test::TestWindowExt};

use super::{DocumentSession, Host, Instant, Scenario, measure};

#[test]
fn each_interaction_reaches_its_painted_result() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("table.csv");
    let mut csv = String::from("id,label,price,city\n");
    for i in 0..128 {
        csv.push_str(&format!("{i},test,{},city-{}\n", 128 - i, i % 3));
    }
    std::fs::write(&path, csv).unwrap();
    for scenario in [
        Scenario::Sort,
        Scenario::Filter,
        Scenario::Find,
        Scenario::Inspect,
        Scenario::Reload,
        Scenario::Sheet,
    ] {
        let file = if matches!(scenario, Scenario::Sheet) {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../crates/gewu-gpui/tests/fixtures/unicode-sheets.xlsx")
        } else {
            path.clone()
        };
        let app = TestAppContext::single();
        let done = Rc::new(Cell::new(false));
        let finished = done.clone();
        let opening = app.update(|cx| {
            DocumentSession::open_hosted(file, None, cx, move |doc, window, cx| {
                let host = cx.new(|_| Host(doc.view()));
                window
                    .spawn(cx, async move |cx| {
                        measure(scenario, doc, Instant::now(), cx).await.unwrap();
                        finished.set(true);
                    })
                    .detach();
                host
            })
        });
        let (handle, _) = app.foreground_executor.block_test(opening).unwrap();
        let mut ui = VisualTestContext::from_window(handle, &app);
        ui.update(|w, _| w.activate_window());
        for _ in 0..32 {
            app.executor()
                .advance_clock(std::time::Duration::from_millis(16));
            ui.run_until_parked();
            if done.get() {
                break;
            }
            ui.update(|w, cx| {
                w.render_frame(cx);
                w.simulate_next_frame(cx);
            });
        }
        assert!(done.get(), "{scenario:?} did not finish");
        app.quit();
    }
}
