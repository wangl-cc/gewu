//! A real window exercises the platform renderer even without a headless backend.
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result, ensure};
use gewu_gpui::capture;
use gpui_kit::{
    AppContext as _, AsyncApp, QuitMode, Window,
    base::ThemeAppearance,
    px, size,
    test::{TestQueryExt as _, TestWindowExt as _},
};

use crate::{
    report::{Frame, Report},
    session,
};

pub(super) fn run(
    dataset: PathBuf,
    themes: Vec<String>,
    dir: PathBuf,
    publish: impl FnOnce(Report) -> Result<()> + 'static,
) -> Result<()> {
    ensure!(
        cfg!(any(windows, target_os = "macos")),
        "use headless capture on Linux"
    );
    gewu_gpui::examples::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            cx.spawn(async move |cx| {
                // Publish before quitting. macOS can exit inside the event loop.
                let result = capture_window(dataset, &themes, &dir, cx)
                    .await
                    .and_then(publish);
                if let Err(err) = result {
                    eprintln!("Native capture failed: {err:#}");
                    std::process::exit(1);
                }
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    Ok(())
}

async fn capture_window(
    dataset: PathBuf,
    themes: &[String],
    dir: &Path,
    cx: &mut AsyncApp,
) -> Result<Report> {
    let doc = cx
        .update(|cx| capture::open_document(dataset, Some(size(px(1050.), px(660.))), cx))
        .await
        .context("open the native sample window")?;
    cx.update(|cx| cx.activate(false));
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let dimensions = cx.update(|cx| capture::table_dimensions(&doc, cx));
        if dimensions == Some((96, 7)) {
            break;
        }
        ensure!(
            Instant::now() < deadline,
            "timed out waiting for the sample table (dimensions={dimensions:?})"
        );
        cx.background_executor()
            .timer(Duration::from_millis(40))
            .await;
    }
    let mut report = Report::default();
    for theme in themes {
        ensure!(
            cx.update(|cx| capture::select_theme(theme, cx)),
            "unknown theme {theme}"
        );
        let menu = cx.update_window(doc.window, |_, w, cx| -> Result<bool> {
            w.render_frame(cx);
            w.render_frame(cx);
            ensure!(
                capture::installed_theme_id(cx) == Some(theme.as_str()),
                "wrong palette for {theme}"
            );
            session::check_document_layout(w)?;
            report.frames.push(snapshot(w, "native-table", theme, dir)?);
            if w.try_find("desktop-menu").is_some() {
                w.click("File", cx);
                return Ok(true);
            }
            Ok(false)
        })??;
        if menu {
            cx.update_window(doc.window, |_, w, cx| -> Result<()> {
                w.render_frame(cx);
                w.render_frame(cx);
                ensure!(
                    w.elements()
                        .iter()
                        .any(|el| el.label() == Some("Import Options…") && el.visible()),
                    "File menu did not open"
                );
                report
                    .frames
                    .push(snapshot(w, "native-file-menu", theme, dir)?);
                w.press("escape", cx);
                Ok(())
            })??;
        }
    }
    Ok(report)
}

fn snapshot(w: &Window, scene: &str, theme: &str, dir: &Path) -> Result<Frame> {
    // A desktop session may deny foreground activation. Record the actual state.
    let image = w.render_to_image()?;
    session::check_dimensions(scene, &image, w.viewport_size(), w.scale_factor())?;
    ensure!(
        image.pixels().any(|pixel| pixel != image.get_pixel(0, 0)),
        "solid-color frame for {scene}"
    );
    let appearance = match capture::theme_appearance(theme).context("unknown theme")? {
        ThemeAppearance::Light => "light",
        ThemeAppearance::Dark => "dark",
    };
    let mut frame = Frame::new(
        scene,
        theme,
        appearance,
        w.is_window_active(),
        w.scale_factor(),
        image.dimensions(),
    );
    frame.group = "native".into();
    session::write_png(&image, &dir.join(&frame.path))?;
    println!("{}", frame.path);
    Ok(frame)
}
