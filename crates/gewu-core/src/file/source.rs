//! The file actually decoded, shared by the dataset and outstanding exports.
use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
};

use crate::{ExportError, IoError, IoOperation};

pub(crate) struct Source {
    pub path: PathBuf,
    pub size: u64,
    // Pin the file, even across renames and unlink. A file ID alone can be reused.
    identity: same_file::Handle,
}

impl Source {
    pub fn capture(path: PathBuf, file: &File) -> Result<Self, IoError> {
        let metadata_error = |error| IoError::new(IoOperation::ReadMetadata, &path, error);
        let size = file.metadata().map_err(metadata_error)?.len();
        let identity = file
            .try_clone()
            .and_then(same_file::Handle::from_file)
            .map_err(metadata_error)?;
        Ok(Self {
            path,
            size,
            identity,
        })
    }

    pub fn check_destination(&self, path: &Path) -> Result<(), ExportError> {
        let same_file = match self.matches(path) {
            Ok(same) => same,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(IoError::new(IoOperation::ReadMetadata, path, error).into()),
        };
        if same_file || path.canonicalize().is_ok_and(|p| p == self.path) {
            return Err(ExportError::SourceIsDestination {
                source_path: self.path.clone(),
                destination: path.to_owned(),
            });
        }
        Ok(())
    }

    #[cfg(unix)]
    fn matches(&self, path: &Path) -> io::Result<bool> {
        // Do not open a potentially unreadable destination or block on a FIFO.
        use std::os::unix::fs::MetadataExt;
        let dest = path.metadata()?;
        Ok(self.identity.dev() == dest.dev() && self.identity.ino() == dest.ino())
    }

    #[cfg(not(unix))]
    fn matches(&self, path: &Path) -> io::Result<bool> {
        Ok(self.identity == same_file::Handle::from_path(path)?)
    }
}
