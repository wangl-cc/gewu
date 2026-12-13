//! The recent documents list: kept in the app state file and announced to the system.
use std::path::{Path, PathBuf};

use gpui_kit::App;
#[cfg(target_os = "macos")]
use objc2::MainThreadMarker;

use super::storage;

const MAX_RECENT: usize = 10;

pub(crate) struct RecentDocuments {
    paths: Vec<PathBuf>,
    state_path: Option<PathBuf>,
    #[cfg(target_os = "macos")]
    macos: Option<MainThreadMarker>,
}

impl RecentDocuments {
    pub(crate) fn system() -> Self {
        let state_path = storage::state_path();
        let mut paths = state_path
            .as_deref()
            .map(storage::AppState::load_from)
            .map_or_else(Vec::new, |state| state.recent_files);
        paths.truncate(MAX_RECENT);
        Self {
            paths,
            state_path,
            #[cfg(target_os = "macos")]
            macos: MainThreadMarker::new(),
        }
    }

    /// Recent documents of this session only, neither saved nor announced to the system.
    pub(crate) fn session() -> Self {
        Self {
            paths: Vec::new(),
            state_path: None,
            #[cfg(target_os = "macos")]
            macos: None,
        }
    }

    pub(crate) fn paths(&self) -> Vec<PathBuf> {
        self.paths.clone()
    }

    /// Commit the file before changing either menu so a failed clear remains visible and retryable.
    fn replace(&mut self, paths: Vec<PathBuf>) -> Result<(), String> {
        if let Some(state_path) = self.state_path.as_deref() {
            storage::update_state_at(state_path, |state| state.recent_files.clone_from(&paths))?;
        }
        self.paths = paths;
        Ok(())
    }

    pub(crate) fn record(&mut self, path: &Path, cx: &App) -> Result<(), String> {
        let paths = std::iter::once(path.to_owned())
            .chain(self.paths.iter().filter(|entry| *entry != path).cloned())
            .take(MAX_RECENT)
            .collect();
        self.replace(paths)?;
        #[cfg(target_os = "macos")]
        if let Some(main) = self.macos {
            super::macos::note_recent_document(main, path);
        }
        #[cfg(not(target_os = "macos"))]
        cx.add_recent_document(path);
        #[cfg(target_os = "macos")]
        let _ = cx;
        Ok(())
    }

    pub(crate) fn clear(&mut self) -> Result<(), String> {
        self.replace(Vec::new())?;
        #[cfg(target_os = "macos")]
        if let Some(main) = self.macos {
            super::macos::clear_recent_documents(main);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "recent_tests.rs"]
mod tests;
