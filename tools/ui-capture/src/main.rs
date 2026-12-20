mod demo;
mod diff;
mod native;
mod report;
mod scenes;
mod session;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context as _, Result, ensure};
use clap::{ArgMatches, arg, value_parser};
use gewu_gpui::capture;

use crate::report::{Report, ReviewMode};

fn cli() -> clap::Command {
    clap::Command::new("gewu-ui-capture")
        .about("Capture every theme and scene, or assemble existing reports for offline review")
        .arg(
            arg!(--output <DIR> "New report directory (default target/ui-capture), existing report for --findings")
                .value_parser(value_parser!(PathBuf)),
        )
        .arg(
            arg!(--theme <ID> ... "Select a theme (repeatable)").value_parser(capture::theme_ids()),
        )
        .arg(
            arg!(--mode <MODE> "Select a light/dark pair")
                .value_parser(["standard", "high-contrast"])
                .conflicts_with("theme"),
        )
        .arg(
            arg!(--native "Capture the sample table in a real desktop window")
                .conflicts_with_all(["group", "sample", "report", "findings", "demo"]),
        )
        .arg(
            arg!(--group <GROUP> ... "Select a scene group (repeatable)")
                .value_parser(scenes::GROUPS.to_vec()),
        )
        .arg(
            arg!(--sample <FILE> "Existing gewu-data-gen 2M-row Parquet")
                .value_parser(value_parser!(PathBuf)),
        )
        .arg(
            arg!(--report <DIR> ... "Import a report instead of rendering (repeatable)")
                .value_parser(value_parser!(PathBuf))
                .conflicts_with_all(["theme", "mode", "group", "sample"]),
        )
        .arg(
            arg!(--baseline <DIR> "Compare with an earlier report")
                .value_parser(value_parser!(PathBuf)),
        )
        .arg(
            arg!(--review <MODE> "Full selects representative scenes, incremental requires --baseline")
                .value_parser(["full", "incremental"]).conflicts_with("demo"),
        )
        .arg(
            arg!(--findings <JSON> "Attach reviewer findings to an existing --output without recapturing")
                .value_parser(value_parser!(PathBuf))
                .requires("output")
                .conflicts_with_all(["report","theme","mode","group","sample","baseline","demo","review"]),
        )
        .arg(
            arg!(--demo "Record README animations instead of a report")
                .conflicts_with_all(["group", "mode", "sample", "report", "baseline"]),
        )
        .arg(
            arg!(--width <PX> "Width for --demo (default 1280)")
                .value_parser(value_parser!(u32).range(1..))
                .requires("demo"),
        )
}

fn main() -> Result<()> {
    let args = cli().get_matches();
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .context("locate workspace root")?;
    let target = env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target"));
    let output = args
        .get_one::<PathBuf>("output")
        .cloned()
        .unwrap_or_else(|| target.join("ui-capture"));
    if let Some(notes) = args.get_one::<PathBuf>("findings") {
        return report::attach_findings(&output, notes);
    }
    let harbor = manifest_dir.join("fixtures/Harbor observations.csv");
    if args.get_flag("demo") {
        return demo::record_demo(
            &harbor,
            headless_text_system()?,
            &output,
            args.get_one::<u32>("width").copied().unwrap_or(1280),
            &selected(&args, "theme"),
        );
    }
    let output = std::path::absolute(output)?;
    ensure!(
        !output.try_exists()?,
        "{} already exists, choose a new --output directory",
        output.display()
    );
    let parent = output.parent().context("missing report parent directory")?;
    fs::create_dir_all(parent)?;
    let input = |root: &PathBuf| {
        root.canonicalize()
            .with_context(|| format!("open {}", root.display()))
    };
    let baseline = args.get_one::<PathBuf>("baseline").map(input).transpose()?;
    let mode = match args.get_one::<String>("review").map(String::as_str) {
        Some("full") => ReviewMode::Full,
        Some("incremental") if baseline.is_none() => {
            anyhow::bail!("incremental review requires --baseline")
        }
        _ if baseline.is_some() => ReviewMode::Incremental,
        _ => ReviewMode::Full,
    };
    // Stage beside the destination so the whole report can move in one rename.
    let stage = tempfile::tempdir_in(parent)?;
    if args.get_flag("native") {
        let dir = stage.path().to_owned();
        return native::run(harbor, selected_themes(&args), dir, move |mut report| {
            if let Some(root) = baseline {
                report.compare(&root, stage.path(), true)?;
            }
            report.publish(stage, &output, mode)
        });
    }
    let mut report = Report::default();
    if let Some(roots) = args.get_many::<PathBuf>("report") {
        for root in roots {
            report
                .import(&input(root)?, stage.path())
                .with_context(|| format!("import {}", root.display()))?;
        }
    } else {
        let workbook = repo_root.join("crates/gewu-gpui/tests/fixtures/multi-sheet.xlsx");
        capture_scenes(
            &args,
            &mut report,
            stage.path(),
            &target.join("ui-capture-work"),
            &harbor,
            &workbook,
        )?;
    }
    if let Some(root) = baseline {
        report.compare(&root, stage.path(), !args.contains_id("report"))?;
    }
    report.publish(stage, &output, mode)
}

fn selected(args: &ArgMatches, key: &str) -> Vec<String> {
    let mut values = Vec::new();
    for value in args.get_many::<String>(key).into_iter().flatten() {
        if !values.contains(value) {
            values.push(value.clone());
        }
    }
    values
}

fn selected_themes(args: &ArgMatches) -> Vec<String> {
    let mut themes = selected(args, "theme");
    if let Some(mode) = args.get_one::<String>("mode") {
        let family = if mode == "standard" { "default" } else { mode };
        themes = vec![format!("{family}-light"), format!("{family}-dark")];
    } else if themes.is_empty() {
        themes = capture::theme_ids()
            .into_iter()
            .map(str::to_owned)
            .collect();
    }
    themes
}

fn headless_text_system() -> Result<std::sync::Arc<dyn gpui_kit::PlatformTextSystem>> {
    #[cfg(feature = "gpui-fast")]
    {
        // The headless Windows platform supplies a no-op text system instead of DirectWrite.
        Ok(gpui_kit::platform::current_text_system())
    }
    #[cfg(feature = "gpui-pre")]
    {
        ensure!(
            !cfg!(windows),
            "GPUI Pre has no Windows headless renderer, use GPUI Fast or --native"
        );
        Ok(gpui_kit::platform::current_platform(true).text_system())
    }
}

fn capture_scenes(
    args: &ArgMatches,
    report: &mut Report,
    output: &Path,
    work: &Path,
    harbor: &Path,
    workbook: &Path,
) -> Result<()> {
    let text_system = headless_text_system()?;
    let themes = selected_themes(args);
    let mut groups = selected(args, "group");
    if groups.is_empty() {
        groups = scenes::GROUPS.iter().map(|g| (*g).to_owned()).collect();
    }

    fs::create_dir_all(work)?;
    let large = match args.get_one::<PathBuf>("sample") {
        Some(path) => path.canonicalize().context("open --sample")?,
        None => work.join("sample.parquet"),
    };
    if groups.iter().any(|g| g == "large") && !large.is_file() {
        let status = Command::new("cargo")
            .args(["run", "--locked", "-p", "gewu-data-gen", "--"])
            .arg(&large)
            .arg("2000000")
            .status()?;
        ensure!(status.success(), "could not generate large fixture");
    }
    let corrupt = work.join("Damaged observations.parquet");
    fs::write(&corrupt, b"Incomplete example data")?;
    for theme in &themes {
        for group in &groups {
            let dataset = match group.as_str() {
                "corrupt" => &corrupt,
                "workbook" => workbook,
                "large" => &large,
                _ => harbor,
            };
            let frames = scenes::run_group(
                group,
                dataset,
                text_system.clone(),
                output.to_path_buf(),
                theme,
            )
            .with_context(|| format!("capture {group} in {theme}"))?;
            report.frames.extend(frames);
        }
    }
    Ok(())
}
