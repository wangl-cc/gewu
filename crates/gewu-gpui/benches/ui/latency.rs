//! One interaction per process, from input to an observable, painted result.
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use gewu_gpui::dev::{self, DocumentSession};
use gpui_kit::{
    test::{TestEventExt, TestWindowExt},
    *,
};

use crate::{Result, fail};

#[derive(Clone, Copy, Debug)]
pub(super) enum Scenario {
    Open,
    Sort,
    Filter,
    Find,
    Inspect,
    Reload,
    Sheet,
}

impl Scenario {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "open" => Self::Open,
            "sort" => Self::Sort,
            "filter" => Self::Filter,
            "find" => Self::Find,
            "inspect" => Self::Inspect,
            "reload" => Self::Reload,
            "sheet" => Self::Sheet,
            _ => return None,
        })
    }
}

struct Host(AnyView);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.clone()
    }
}

pub(super) fn start(path: PathBuf, scenario: Scenario, cx: &mut App) {
    let opened = Instant::now();
    crate::open(
        path,
        Some(size(px(1280.), px(800.))),
        cx,
        move |doc, window, cx| {
            let host = cx.new(|_| Host(doc.view()));
            window
                .spawn(cx, async move |cx| {
                    if let Err(error) = measure(scenario, doc, opened, cx).await {
                        fail(error);
                    }
                    AsyncApp::update(cx, |cx| cx.quit());
                })
                .detach();
            host
        },
    );
    cx.spawn(async |cx| {
        cx.background_executor()
            .timer(Duration::from_secs(90))
            .await;
        fail("timed out waiting for a benchmark result (requires an unlocked display and the expected sample)");
    })
    .detach();
}

// Observe completed frames without forcing extra draws or sleeping between samples.
async fn until<T>(
    cx: &mut AsyncWindowContext,
    mut ready: impl FnMut(&Window, &App) -> Option<T>,
) -> Result<T> {
    let (send, receive) = async_channel::bounded(1);
    loop {
        let wake = send.clone();
        cx.on_next_frame(move |_, _| {
            let _ = wake.try_send(());
        });
        receive.recv().await?;
        if let Some(result) = cx.update(|w, cx| ready(w, cx))? {
            return Ok(result);
        }
    }
}

fn click(point: Point<Pixels>, w: &mut Window, cx: &mut App) {
    w.pointer_move(point, None, cx);
    w.pointer_down(point, MouseButton::Left, cx);
    w.pointer_up(point, MouseButton::Left, cx);
}

fn report(name: &str, start: Instant) {
    println!("{name}_ms={:.2}", start.elapsed().as_secs_f64() * 1000.);
}

async fn measure(
    scenario: Scenario,
    doc: DocumentSession,
    opened: Instant,
    cx: &mut AsyncWindowContext,
) -> Result<()> {
    let view = until(cx, |w, cx| {
        if w.try_find("open-error").is_some() {
            return Some(Err("could not open the benchmark file"));
        }
        doc.painted_rows(cx).map(Ok)
    })
    .await??;
    report("open", opened);
    let rows = view.row_count();
    println!(
        "rows={rows} columns={}",
        view.filtered().dataset().schema().fields().len()
    );
    let previous = Arc::downgrade(view.filtered().dataset());
    drop(view);
    until(cx, |w, _| {
        (w.is_window_active() && w.is_visible()).then_some(())
    })
    .await?;
    match scenario {
        Scenario::Open => (),
        Scenario::Sort => {
            let pos = cx
                .update(|_, cx| doc.header_bounds("price", cx))?
                .ok_or("missing price header")?
                .center();
            let start = Instant::now();
            cx.update(|w, cx| click(pos, w, cx))?;
            until(cx, |w, cx| {
                w.try_find("sort-count")?;
                (doc.painted_rows(cx)?.row_count() == rows).then_some(())
            })
            .await?;
            report("sort", start);
        }
        Scenario::Filter | Scenario::Inspect => {
            let filter = matches!(scenario, Scenario::Filter);
            let column = if filter { "city" } else { "price" };
            let pos = cx
                .update(|_, cx| doc.cell_point(column, 0, cx))?
                .ok_or("missing benchmark column")?;
            cx.update(|w, cx| click(pos, w, cx))?;
            until(cx, |_, _| Some(())).await?;
            let start = Instant::now();
            if filter {
                cx.update(|w, cx| w.press("secondary-alt-shift-l", cx))?;
                let remaining = until(cx, |w, cx| {
                    w.try_find("filter-count")?;
                    Some(doc.painted_rows(cx)?.row_count())
                })
                .await?;
                if !(1..rows).contains(&remaining) {
                    return Err("filter did not select a proper subset".into());
                }
                report("filter", start);
            } else {
                cx.update(|w, cx| dev::dispatch_action("analyze", w, cx))?;
                until(cx, |w, _| w.try_find(("inspector-histogram-bin", 0usize))).await?;
                report("inspect", start);
            }
        }
        Scenario::Find => {
            cx.update(|w, cx| w.press("secondary-f", cx))?;
            until(cx, |w, _| w.try_find("table-search")).await?;
            let start = Instant::now();
            cx.update(|w, cx| w.input("city-", cx))?;
            let mut first = false;
            until(cx, |w, _| {
                if !first && w.try_find("table-search")?.description() == Some("Row 1 · city") {
                    report("find_first", start);
                    first = true;
                }
                let count = w.try_find("find-count")?;
                let total = count.label()?.strip_prefix("Match 1 of ")?;
                (first && total.replace(',', "") == rows.to_string()).then_some(())
            })
            .await?;
            report("find_count", start);
        }
        Scenario::Reload | Scenario::Sheet => {
            let (name, start) = if matches!(scenario, Scenario::Sheet) {
                let tab = ("sheet", 1usize);
                cx.update(|w, _| w.try_find(tab))?
                    .ok_or("expected a workbook with two readable sheets")?;
                let start = Instant::now();
                cx.update(|w, cx| w.click(tab, cx))?;
                ("sheet", start)
            } else {
                let action = cx.update(|_, cx| cx.build_action("gewu::Reload", None))??;
                let start = Instant::now();
                cx.update(|w, cx| w.dispatch_action(action, cx))?;
                ("reload", start)
            };
            let next = until(cx, |w, cx| {
                if w.try_find("open-error").is_some() {
                    return Some(Err("replacement failed"));
                }
                let next = doc.painted_rows(cx)?;
                (!previous.ptr_eq(&Arc::downgrade(next.filtered().dataset()))).then_some(Ok(next))
            })
            .await??;
            let painted = start.elapsed();
            if matches!(scenario, Scenario::Sheet) {
                if !matches!(next.filtered().dataset().metadata(),
                    gewu_core::FileMetadata::Xlsx { sheet, sheets } if sheets.get(1) == Some(sheet))
                {
                    return Err("expected the second worksheet".into());
                }
            } else if next.row_count() != rows {
                return Err("row count changed during reload".into());
            }
            if previous.strong_count() != 0 {
                until(cx, |_, _| (previous.strong_count() == 0).then_some(())).await?;
            }
            let released = start.elapsed();
            println!(
                "{name}_ms={:.2} previous_dataset_released_ms={:.2}",
                painted.as_secs_f64() * 1000.,
                released.as_secs_f64() * 1000.
            );
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "latency_tests.rs"]
mod tests;
