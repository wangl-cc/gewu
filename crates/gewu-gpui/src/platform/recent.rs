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

    #[cfg(any(test, feature = "dev-tools"))]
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

    /// Update the latest saved list, which another instance may have cleared since startup.
    /// Neither menu changes until the file is committed.
    fn update_paths(
        &mut self,
        edit: impl FnOnce(&mut Vec<PathBuf>),
    ) -> Result<(), storage::StorageError> {
        if let Some(state_path) = self.state_path.as_deref() {
            self.paths =
                storage::update_state_at(state_path, |state| edit(&mut state.recent_files))?
                    .recent_files;
        } else {
            edit(&mut self.paths);
        }
        Ok(())
    }

    pub(crate) fn record(&mut self, path: &Path, cx: &App) -> Result<(), storage::StorageError> {
        self.update_paths(|paths| {
            paths.retain(|entry| entry != path);
            paths.insert(0, path.to_owned());
            paths.truncate(MAX_RECENT);
        })?;
        #[cfg(target_os = "macos")]
        if let Some(main) = self.macos {
            super::macos::note_recent_document(main, path);
        }
        #[cfg(not(target_os = "macos"))]
        if self.state_path.is_some() {
            cx.add_recent_document(path);
        }
        #[cfg(target_os = "macos")]
        let _ = cx;
        Ok(())
    }

    pub(crate) fn clear(&mut self) -> Result<(), storage::StorageError> {
        self.update_paths(Vec::clear)?;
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
