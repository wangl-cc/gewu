//! A document runs one reader at a time. Only the latest request can replace the
//! displayed table, its worksheet list or its error.

use std::path::Path;

use gewu_core::{Dataset, Error, FileMetadata, FileType, OpenOptions};

/// The options a document reads its file with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub sheet: Option<String>,
    pub has_header: bool,
}

pub enum Load<'a> {
    Ready,
    Changed,
    Pending,
    Failed(&'a Import, &'a Error),
}

#[derive(Clone, PartialEq, Eq)]
struct Request {
    options: Import,
    revision: u64,
}

pub struct ImportSession {
    revision: u64,
    requested: Request,
    displayed: Option<Request>,
    error: Option<Error>,
    sheets: Vec<String>,
}

pub struct ImportJob {
    request: Request,
    needs_catalog: bool,
}

pub struct ImportResult {
    request: Request,
    dataset: Result<Dataset, (Error, Option<Vec<String>>)>,
}

impl ImportJob {
    /// Blocking. Core selects the first worksheet by default and returns its catalog.
    /// If that sheet fails, try to recover the tabs without replacing the read error.
    pub fn run(self, path: &Path) -> ImportResult {
        let options = OpenOptions {
            sheet: self.request.options.sheet.clone(),
            has_header: self.request.options.has_header,
            ..Default::default()
        };
        let dataset = Dataset::open_with_options(path, &options).map_err(|error| {
            let sheets = if self.needs_catalog
                && FileType::from_path(path).is_some_and(FileType::has_worksheets)
            {
                gewu_core::xlsx_sheet_names(path).ok()
            } else {
                None
            };
            (error, sheets)
        });
        ImportResult {
            request: self.request,
            dataset,
        }
    }
}

impl ImportSession {
    pub fn new(initial: Import) -> Self {
        Self {
            revision: 0,
            requested: Request {
                options: initial,
                revision: 0,
            },
            displayed: None,
            error: None,
            sheets: Vec::new(),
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

    pub fn displayed(&self) -> Option<&Import> {
        self.displayed.as_ref().map(|request| &request.options)
    }

    pub fn sheets(&self) -> &[String] {
        &self.sheets
    }

    /// A failed replacement leaves the controls on the table that is still displayed.
    pub fn selection(&self) -> &Import {
        match self.load() {
            Load::Failed(..) | Load::Changed => self.displayed().unwrap_or(&self.requested.options),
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
        let has_header = self.selection().has_header;
        self.revision += 1;
        self.request(Import {
            sheet: None,
            has_header,
        });
    }

    pub fn request(&mut self, options: Import) {
        self.requested = Request {
            options,
            revision: self.revision,
        };
        self.error = None;
    }

    /// Take the latest request when the reader starts and after each completion.
    pub fn pending(&self) -> Option<ImportJob> {
        matches!(self.load(), Load::Pending).then(|| ImportJob {
            request: self.requested.clone(),
            needs_catalog: self.sheets.is_empty(),
        })
    }

    /// Commit the resolved options and catalog together. Only a current success
    /// returns a dataset for the window to install.
    pub fn finish(&mut self, result: ImportResult) -> Option<Dataset> {
        if result.request != self.requested || !matches!(self.load(), Load::Pending) {
            return None;
        }
        match result.dataset {
            Ok(dataset) => {
                if let FileMetadata::Xlsx { sheet, sheets } = dataset.metadata() {
                    self.requested.options.sheet = Some(sheet.clone());
                    self.sheets.clone_from(sheets);
                }
                self.displayed = Some(self.requested.clone());
                Some(dataset)
            }
            Err((error, sheets)) => {
                if let Some(sheets) = sheets {
                    self.sheets = sheets;
                }
                self.error = Some(error);
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
