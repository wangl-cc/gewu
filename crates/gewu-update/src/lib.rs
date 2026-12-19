//! Native application updates. Only a verified channel offer can download an archive.
//! Both network and installation work block and belong on a worker thread.
#![deny(unsafe_code, clippy::undocumented_unsafe_blocks)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod cache;
mod release;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::{
    io::{self, Read, Write},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use aws_lc_rs::digest;
use gewu_build_info::BuildInfo;
use same_file::Handle;
use semver::Version;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Update request failed: {0}")]
    Transfer(#[from] ureq::Error),
    #[error("Incomplete download: {0}")]
    Download(#[source] io::Error),
    #[error("Could not access the update cache: {0}")]
    Cache(#[source] io::Error),
    #[error("Invalid signed update record: {0}")]
    Record(#[from] serde_json::Error),
    #[error("Update verification failed: {0}")]
    Rejected(&'static str),
    #[error("Could not install the update: {0}")]
    Install(#[from] io::Error),
}

impl Error {
    /// Only transient network failures warrant an earlier background check.
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::Download(_)
                | Self::Transfer(
                    ureq::Error::Io(_)
                        | ureq::Error::Timeout(_)
                        | ureq::Error::HostNotFound
                        | ureq::Error::ConnectionFailed
                        | ureq::Error::StatusCode(408 | 429 | 500..=599)
                )
        )
    }
}

/// Captured at startup, before another instance can replace the application on disk.
struct Installation {
    executable: PathBuf,
    original: Handle,
}

/// Native builds activate updates only with a release channel, endpoint and signing keys.
#[derive(Clone)]
pub struct Updater {
    installation: Arc<Installation>,
    current: BuildInfo,
    cache: PathBuf,
    base: &'static str,
    keys: String,
}

impl Updater {
    /// Capture this installation and use one cache entry per channel and target.
    /// Development builds have no update service.
    pub fn current(cache_dir: PathBuf) -> Option<Self> {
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
        let current = BuildInfo::current();
        Some(Self {
            installation: Arc::new(Installation {
                executable,
                original,
            }),
            cache: cache_dir.join(format!(
                "{}-{}-{}",
                current.channel,
                std::env::consts::OS,
                release::arch()
            )),
            current,
            base,
            keys: keys.into(),
        })
    }

    /// Fetch the current channel once. The selected offer pins the exact download.
    pub fn check(&self) -> Result<Option<Update>, Error> {
        let url = format!("{}/{}.json", self.base, self.current.channel);
        let feed = fetch(&url, 30)?
            .with_config()
            .limit(cache::MAX_FEED)
            .read_to_vec()?;
        self.select(feed)
    }

    fn select(&self, feed: Vec<u8>) -> Result<Option<Update>, Error> {
        let Some(offer) = self.offer(feed)? else {
            return Ok(None);
        };
        let cached = self.cached().filter(|ready| {
            let cached = &ready.0.record;
            cached.info == offer.record.info
                && cached.size == offer.record.size
                && cached.sha256 == offer.record.sha256
        });
        Ok(Some(match cached {
            Some(ready) => Update::Ready(ready),
            None => Update::Available(offer),
        }))
    }

    fn offer(&self, feed: Vec<u8>) -> Result<Option<AvailableUpdate>, Error> {
        Ok(
            release::select(&feed, &self.current, &self.keys)?.map(|record| AvailableUpdate {
                installation: self.installation.clone(),
                cache: self.cache.clone(),
                feed,
                record,
            }),
        )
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

pub enum Update {
    Available(AvailableUpdate),
    Ready(VerifiedUpdate),
}

pub struct AvailableUpdate {
    installation: Arc<Installation>,
    cache: PathBuf,
    feed: Vec<u8>,
    record: release::Record,
}

impl AvailableUpdate {
    /// The build identified by the signed offer.
    pub fn info(&self) -> &BuildInfo {
        &self.record.info
    }

    /// Publish a verified download to the cache without changing the installation.
    pub fn download(self, progress: impl FnMut(u8)) -> Result<VerifiedUpdate, Error> {
        let mut body = fetch(&self.record.url, 600)?;
        self.save(body.as_reader(), progress)
    }

    fn verify(
        &self,
        mut input: impl Read,
        mut output: impl Write,
        read_error: fn(io::Error) -> Error,
        mut progress: impl FnMut(u8),
    ) -> Result<(), Error> {
        let mut hash = digest::Context::new(&digest::SHA256);
        let mut buffer = [0; 64 * 1024];
        let size = self.record.size;
        let mut total = 0;
        let mut percent = 0;
        loop {
            let n = input.read(&mut buffer).map_err(read_error)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > size {
                return Err(Error::Rejected("Download exceeds the signed size."));
            }
            output.write_all(&buffer[..n]).map_err(Error::Cache)?;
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
        Ok(())
    }
}

/// A signed offer with a verified archive in the persistent cache.
pub struct VerifiedUpdate(AvailableUpdate);

#[derive(Debug)]
pub enum InstallOutcome {
    Installed(Version),
    OnExit(Version),
}

impl VerifiedUpdate {
    /// The build identified by the cached offer.
    pub fn info(&self) -> &BuildInfo {
        self.0.info()
    }

    /// Replace only the original installation. Windows must wait for this process to exit.
    pub fn install(&self) -> Result<InstallOutcome, Error> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("archive");
        self.stage(&archive)?;
        let installed = &self.0.installation;
        let info = &self.0.record.info;
        #[cfg(windows)]
        {
            windows::install(&archive, &installed.executable, &installed.original)?;
            Ok(InstallOutcome::OnExit(info.version.clone()))
        }
        #[cfg(unix)]
        {
            unix::install(&archive, installed, info)?;
            self.clear();
            Ok(InstallOutcome::Installed(info.version.clone()))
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
