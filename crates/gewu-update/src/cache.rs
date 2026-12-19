//! One replaceable download per channel and target. Keep the original signed feed
//! and the archive in one file so a crash cannot publish two different versions.
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

use tempfile::NamedTempFile;

use super::{AvailableUpdate, Error, Updater, VerifiedUpdate};

pub(super) const MAX_FEED: u64 = 64 * 1024;

fn open(path: &Path) -> io::Result<(Vec<u8>, File)> {
    let mut file = File::open(path)?;
    let mut len = [0; 4];
    file.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len);
    if u64::from(len) > MAX_FEED {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut feed = vec![0; len as usize];
    file.read_exact(&mut feed)?;
    Ok((feed, file))
}

impl Updater {
    /// Restore an offline download only if the current keys, channel, target and
    /// installed build still accept it. Missing or damaged cache entries are misses.
    pub fn cached(&self) -> Option<VerifiedUpdate> {
        let (feed, file) = open(&self.cache).ok()?;
        let Some(offer) = self.offer(feed).ok()? else {
            // Also retires a Windows download on first launch after replacement.
            let _ = fs::remove_file(&self.cache);
            return None;
        };
        offer.verify(file, io::sink(), Error::Cache, |_| {}).ok()?;
        Some(VerifiedUpdate(offer))
    }
}

impl AvailableUpdate {
    pub(super) fn save(
        self,
        input: impl Read,
        progress: impl FnMut(u8),
    ) -> Result<VerifiedUpdate, Error> {
        let parent = self
            .cache
            .parent()
            .ok_or_else(|| Error::Cache(io::ErrorKind::InvalidInput.into()))?;
        fs::create_dir_all(parent).map_err(Error::Cache)?;
        let mut temp = NamedTempFile::new_in(parent).map_err(Error::Cache)?;
        temp.write_all(&(self.feed.len() as u32).to_le_bytes())
            .and_then(|()| temp.write_all(&self.feed))
            .map_err(Error::Cache)?;
        self.verify(input, &mut temp, Error::Download, progress)?;
        temp.persist(&self.cache)
            .map_err(|e| Error::Cache(e.error))?;
        Ok(VerifiedUpdate(self))
    }
}

impl VerifiedUpdate {
    /// A cache path can be changed after the user sees the offer. Only hand
    /// the installer a private copy hashed against the offer they accepted.
    pub(super) fn stage(&self, archive: &Path) -> Result<(), Error> {
        let (_, file) = open(&self.0.cache).map_err(Error::Cache)?;
        self.0
            .verify(file, File::create(archive)?, Error::Cache, |_| {})
    }

    #[cfg(unix)]
    pub(super) fn clear(&self) {
        let path = &self.0.cache;
        if open(path).is_ok_and(|(feed, _)| feed == self.0.feed) {
            let _ = fs::remove_file(path);
        }
    }
}
