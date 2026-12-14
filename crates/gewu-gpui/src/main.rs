//! The Gewu application: opens each path given on the command line.
#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    gewu_gpui::run(std::env::args_os().skip(1).map(std::path::PathBuf::from));
}
