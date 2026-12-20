// Native document workloads. The benchmark process owns its event loop.

use std::{error::Error, fmt::Display, path::PathBuf};

use gewu_gpui::dev::{self, DocumentSession};
use gpui_kit::{ActivationPolicy, App, Bounds, Entity, Pixels, QuitMode, Render, Size, Window};

mod latency;
mod scroll;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn fail(error: impl Display) -> ! {
    // On macOS quitting the event loop can terminate the process with status 0.
    eprintln!("Benchmark failed: {error}");
    std::process::exit(1)
}

fn open<V: Render>(
    path: PathBuf,
    size: Option<Size<Pixels>>,
    cx: &mut App,
    host: impl FnOnce(DocumentSession, &mut Window, &mut App) -> Entity<V> + 'static,
) {
    let bounds = size.map(|size| Bounds::centered(None, size, cx));
    let opening = DocumentSession::open_hosted(path, bounds, cx, host);
    cx.spawn(async move |cx| {
        if let Err(error) = opening.await {
            fail(error);
        }
        cx.update(|cx| cx.activate(true));
    })
    .detach();
}

enum Command {
    Scroll(scroll::Options),
    Measure(latency::Scenario),
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    // Cargo appends --bench only for benchmarks. Never start a window for cargo test --all-targets.
    if !args.next_back().is_some_and(|arg| arg == "--bench") {
        return Ok(());
    }
    let usage = "cargo bench --bench ui --features dev-tools -- <scenario> FILE [ARGS...]
  open | sort | filter | find | inspect | reload | sheet
  scroll [SECONDS [WIDTH HEIGHT | fullscreen]]
  verify [FRAMES [WIDTH HEIGHT | fullscreen [PNG]]]";
    let Some(command) = args.next().filter(|arg| arg != "--help") else {
        println!("{usage}");
        return Ok(());
    };
    let path = PathBuf::from(args.next().ok_or(usage)?);
    let command = match command.to_str() {
        Some("scroll" | "verify") => {
            Command::Scroll(scroll::Options::read(command == "verify", args)?)
        }
        Some(name) if args.next().is_none() => {
            Command::Measure(latency::Scenario::parse(name).ok_or(usage)?)
        }
        _ => return Err(usage.into()),
    };
    if !path.is_file() {
        return Err(format!("expected a file at {}", path.display()).into());
    }
    dev::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            cx.set_activation_policy(ActivationPolicy::Regular);
            cx.activate(true);
            match command {
                Command::Scroll(options) => scroll::start(path, options, cx),
                Command::Measure(scenario) => latency::start(path, scenario, cx),
            }
        });
    Ok(())
}
