//! The Gewu application: opens each path given on the command line.
#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

use gewu_build_info::BuildInfo;

fn main() -> ExitCode {
    #[cfg(all(windows, feature = "native-updates"))]
    if let Some(result) = gewu_update::finish_pending() {
        return result;
    }
    let mut args = std::env::args_os().skip(1).peekable();
    if args.len() == 1 && args.peek().is_some_and(|s| s == "--gewu-build-info") {
        return match serde_json::to_writer(std::io::stdout(), &BuildInfo::current()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    args.next_if(|arg| arg == "--");
    gewu_gpui::run(args.map(std::path::PathBuf::from));
    ExitCode::SUCCESS
}
