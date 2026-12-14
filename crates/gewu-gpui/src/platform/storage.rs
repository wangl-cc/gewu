//! Where settings and app state live, and writing their JSON files atomically.
use std::{
    fs::{self, OpenOptions, TryLockError},
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

#[cfg(target_os = "macos")]
const APP_DIR: &str = "cc.loongw.Gewu";
#[cfg(not(target_os = "macos"))]
const APP_DIR: &str = "gewu";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct AppState {
    pub recent_files: Vec<PathBuf>,
    pub last_update_check: f64,
}

impl AppState {
    /// Startup can use defaults if the state is unavailable. Writers must first read it.
    pub fn load_from(path: &Path) -> Self {
        Self::try_load_from(path).unwrap_or_default()
    }

    fn try_load_from(path: &Path) -> io::Result<Self> {
        let mut state: Self = try_read_json(path)?.unwrap_or_default();
        if !state.last_update_check.is_finite() || state.last_update_check < 0. {
            state.last_update_check = 0.;
        }
        Ok(state)
    }
}

pub(crate) fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join(APP_DIR).join("settings.json"))
}

/// Shortcuts the person chose, beside the settings. Gewu reads it and never writes it.
pub(crate) fn keymap_path() -> Option<PathBuf> {
    settings_path().map(|path| path.with_file_name("keymap.json"))
}

pub(crate) fn state_path() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    let base = if std::env::var_os("FLATPAK_ID").is_some()
        && std::env::var_os("XDG_STATE_HOME").is_none()
    {
        dirs::data_local_dir()
    } else {
        dirs::state_dir().or_else(dirs::data_local_dir)
    };
    #[cfg(not(target_os = "linux"))]
    let base = dirs::state_dir().or_else(dirs::data_local_dir);
    base.map(|dir| dir.join(APP_DIR).join("state.json"))
}

pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    try_read_json(path).ok().flatten()
}

fn try_read_json<T: DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).ok()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn ensure_parent(path: &Path) -> Result<&Path, String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid storage path: {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    Ok(parent)
}

pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let parent = ensure_parent(path)?;
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|err| err.to_string())?;
    bytes.push(b'\n');

    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("gewu.json");
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(".{name}.{}.{seq}.tmp", std::process::id()));

    let outcome = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(&bytes)?;
        file.flush()?;
        drop(file);
        fs::rename(&temp, path)?;
        Ok(())
    })();

    if let Err(err) = outcome {
        let _ = fs::remove_file(&temp);
        return Err(err.to_string());
    }
    Ok(())
}

/// The lock file stays in place across atomic replacements of the JSON file,
/// so every process locks the same inode.
struct StateLock(fs::File);

impl StateLock {
    fn acquire(path: &Path) -> Result<Self, String> {
        ensure_parent(path)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_added_extension("lock"))
            .map_err(|error| error.to_string())?;
        // This runs on the UI thread. Don't wait for a suspended application instance.
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => {
                "Another Gewu instance is saving state. Try again.".to_owned()
            }
            TryLockError::Error(error) => error.to_string(),
        })?;
        Ok(Self(lock))
    }
}

impl Drop for StateLock {
    fn drop(&mut self) {
        // Closing our handle alone can leave the lock held by a duplicate inherited
        // during process creation. Release it explicitly on every exit path.
        let _ = self.0.unlock();
    }
}

/// Edit the latest state and return what was committed.
pub(crate) fn update_state_at(
    path: &Path,
    f: impl FnOnce(&mut AppState),
) -> Result<AppState, String> {
    let _guard = StateLock::acquire(path)?;
    let mut state = AppState::try_load_from(path).map_err(|error| error.to_string())?;
    f(&mut state);
    write_json(path, &state)?;
    Ok(state)
}

#[cfg(test)]
#[path = "storage_tests.rs"]
mod tests;
