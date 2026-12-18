//! Native application updates. Only a verified channel offer can download an archive.
//! Both network and installation work block and belong on a worker thread.
#![deny(unsafe_code, clippy::undocumented_unsafe_blocks)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod release;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::{
    fs::File,
    io::{self, Read, Write},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use aws_lc_rs::digest;
use same_file::Handle;
use semver::Version;
use serde::{Deserialize, Serialize};
use tempfile::TempDir;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildInfo {
    pub version: Version,
    pub build: u64,
    pub channel: String,
    pub commit: String,
}

impl BuildInfo {
    /// The same identity is embedded in every native package from a release run.
    pub fn current() -> Self {
        Self {
            version: Version::parse(
                option_env!("GEWU_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")),
            )
            .unwrap_or_else(|_| panic!("Invalid build version")),
            build: option_env!("GEWU_BUILD")
                .unwrap_or("0")
                .parse()
                .unwrap_or_else(|_| panic!("Invalid build number")),
            channel: option_env!("GEWU_CHANNEL").unwrap_or("development").into(),
            commit: option_env!("GEWU_COMMIT").unwrap_or("unknown").into(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Update request failed: {0}")]
    Transfer(#[from] ureq::Error),
    #[error("Incomplete download: {0}")]
    Download(#[source] io::Error),
    #[error("Invalid signed update record: {0}")]
    Record(#[from] serde_json::Error),
    #[error("Update verification failed: {0}")]
    Rejected(&'static str),
    #[error("Could not install the update: {0}")]
    Install(#[from] io::Error),
}

/// Captured at startup, before another instance can replace the application on disk.
struct Installation {
    executable: PathBuf,
    original: Handle,
}

/// Development and package-manager builds have no update endpoint or signing keys.
#[derive(Clone)]
pub struct Updater {
    installation: Arc<Installation>,
    base: &'static str,
    keys: &'static str,
}

impl Updater {
    pub fn current() -> Option<Self> {
        let base = option_env!("GEWU_UPDATE_BASE")?;
        let keys = option_env!("GEWU_UPDATE_KEYS")?;
        if !matches!(option_env!("GEWU_CHANNEL"), Some("stable" | "nightly"))
            || !base.starts_with("https://")
            || keys.is_empty()
        {
            return None;
        }
        let executable = std::env::current_exe().ok()?;
        let original = Handle::from_path(&executable).ok()?;
        Some(Self {
            installation: Arc::new(Installation {
                executable,
                original,
            }),
            base,
            keys,
        })
    }

    /// Fetch the current channel once. The selected offer pins the exact download.
    pub fn check(&self) -> Result<Option<AvailableUpdate>, Error> {
        let current = BuildInfo::current();
        let url = format!("{}/{}.json", self.base, current.channel);
        let body = fetch(&url, 30)?
            .with_config()
            .limit(64 * 1024)
            .read_to_vec()?;
        let Some(record) = release::select(&body, &current, self.keys)? else {
            return Ok(None);
        };
        Ok(Some(AvailableUpdate {
            installation: self.installation.clone(),
            record,
        }))
    }
}

fn fetch(url: &str, seconds: u64) -> Result<ureq::Body, Error> {
    let agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build()
        .new_agent();
    let response = agent.get(url).call()?;
    if response.status() != 200 {
        return Err(Error::Rejected("Unexpected HTTP response."));
    }
    Ok(response.into_body())
}

#[derive(Clone)]
pub struct AvailableUpdate {
    installation: Arc<Installation>,
    record: release::Record,
}

impl AvailableUpdate {
    pub fn version(&self) -> &Version {
        &self.record.info.version
    }

    /// Stream to private storage, reporting completed percentages. A partial or
    /// mismatched archive is discarded before any platform installer sees it.
    pub fn download(self, progress: impl FnMut(u8)) -> Result<VerifiedUpdate, Error> {
        let mut body = fetch(&self.record.url, 600)?;
        self.verify(body.as_reader(), progress)
    }

    fn verify(
        self,
        mut input: impl Read,
        mut progress: impl FnMut(u8),
    ) -> Result<VerifiedUpdate, Error> {
        let dir = tempfile::tempdir()?;
        let mut output = File::create(dir.path().join("archive"))?;
        let mut hash = digest::Context::new(&digest::SHA256);
        let mut buffer = [0; 64 * 1024];
        let size = self.record.size;
        let mut total = 0;
        let mut percent = 0;
        loop {
            let n = input.read(&mut buffer).map_err(Error::Download)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > size {
                return Err(Error::Rejected("Download exceeds the signed size."));
            }
            output.write_all(&buffer[..n])?;
            hash.update(&buffer[..n]);
            let next = (100 * total / size) as u8;
            if next != percent {
                progress(next);
                percent = next;
            }
        }
        if total != size || hex::encode(hash.finish()) != self.record.sha256 {
            return Err(Error::Rejected(
                "The download does not match its signed digest.",
            ));
        }
        Ok(VerifiedUpdate { dir, update: self })
    }
}

/// Owns the checked archive until installation or cancellation.
pub struct VerifiedUpdate {
    dir: TempDir,
    update: AvailableUpdate,
}

#[derive(Debug)]
pub enum InstallOutcome {
    Installed(Version),
    OnExit(Version),
}

impl VerifiedUpdate {
    /// Replace only the original installation. Windows must wait for this process to exit.
    pub fn install(self) -> Result<InstallOutcome, Error> {
        let archive = self.dir.path().join("archive");
        let installed = &self.update.installation;
        let info = self.update.record.info;
        #[cfg(windows)]
        {
            windows::install(&archive, &installed.executable, &installed.original)?;
            Ok(InstallOutcome::OnExit(info.version))
        }
        #[cfg(unix)]
        {
            unix::install(&archive, installed, &info)?;
            Ok(InstallOutcome::Installed(info.version))
        }
    }
}

/// Called before initializing GPUI in the temporary Windows updater process.
#[cfg(windows)]
pub fn finish_pending() -> Option<std::process::ExitCode> {
    windows::finish_pending()
}

#[cfg(test)]
mod tests;
