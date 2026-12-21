//! A document runs one reader at a time. Only the latest request can replace the
//! displayed table, its worksheet list or its error.

use std::{path::Path, sync::Arc};

use gewu_core::{Dataset, Error, FileError, FileMetadata, OpenOptions};

pub enum Load<'a> {
    Ready,
    Changed,
    Pending,
    Failed(&'a OpenOptions, &'a Error),
}

#[derive(Clone, PartialEq, Eq)]
pub struct ImportRequest {
    options: OpenOptions,
    revision: u64,
}

pub struct ImportSession {
    revision: u64,
    requested: ImportRequest,
    displayed: Option<ImportRequest>,
    error: Option<Error>,
    sheets: Arc<[String]>,
}

pub struct ImportResult {
    request: ImportRequest,
    dataset: gewu_core::Result<Dataset>,
}

impl ImportRequest {
    /// Blocking. The dataset and any worksheet choices come from the same read.
    pub fn run(self, path: &Path) -> ImportResult {
        ImportResult {
            dataset: Dataset::open_with_options(path, &self.options),
            request: self,
        }
    }
}

impl ImportSession {
    pub fn new(initial: OpenOptions) -> Self {
        Self {
            revision: 0,
            requested: ImportRequest {
                options: initial,
                revision: 0,
            },
            displayed: None,
            error: None,
            sheets: Arc::default(),
        }
    }

    pub fn load(&self) -> Load<'_> {
        if self.requested.revision != self.revision {
            return Load::Changed;
        }
        match &self.error {
            Some(error) => Load::Failed(&self.requested.options, error),
            None if self.displayed.as_ref() == Some(&self.requested) => Load::Ready,
            None => Load::Pending,
        }
    }

    pub fn displayed(&self) -> Option<&OpenOptions> {
        self.displayed.as_ref().map(|request| &request.options)
    }

    pub fn sheets(&self) -> &[String] {
        &self.sheets
    }

    /// Revert edits on failure only within the same workbook. A namesake tab
    /// in a replacement file does not represent the table still on screen.
    pub fn selection(&self) -> &OpenOptions {
        match self.load() {
            Load::Failed(..) | Load::Changed => self
                .displayed
                .as_ref()
                .filter(|shown| shown.revision == self.requested.revision)
                .map_or(&self.requested.options, |shown| &shown.options),
            _ => &self.requested.options,
        }
    }

    /// A completed export replaced this path. Retire any outstanding read, but
    /// leave the current table in place until the user requests another read.
    pub fn source_changed(&mut self) {
        self.revision += 1;
    }

    /// Read the file afresh. Worksheet names belong to the previous revision.
    pub fn reload(&mut self) {
        let mut options = self.selection().clone();
        options.sheet = None;
        self.revision += 1;
        self.request(options);
    }

    pub fn request(&mut self, options: OpenOptions) {
        self.requested = ImportRequest {
            options,
            revision: self.revision,
        };
        self.error = None;
    }

    /// Take the latest request when the reader starts and after each completion.
    pub fn pending(&self) -> Option<ImportRequest> {
        matches!(self.load(), Load::Pending).then(|| self.requested.clone())
    }

    /// Commit the resolved options and catalog together. Only a current success
    /// returns a dataset for the window to install.
    pub fn finish(&mut self, result: ImportResult) -> Option<Dataset> {
        if result.request != self.requested || !matches!(self.load(), Load::Pending) {
            return None;
        }
        match result.dataset {
            Ok(dataset) => {
                self.sheets = match dataset.metadata() {
                    FileMetadata::Xlsx { sheet, sheets } => {
                        self.requested.options.sheet = Some(sheet.clone());
                        sheets.clone()
                    }
                    _ => Arc::default(),
                };
                self.displayed = Some(self.requested.clone());
                Some(dataset)
            }
            Err(error) => {
                self.sheets = match &error {
                    Error::File(FileError::Worksheet { sheets, .. }) => sheets.clone(),
                    _ => Arc::default(),
                };
                self.error = Some(error);
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
