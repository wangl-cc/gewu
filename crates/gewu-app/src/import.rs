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
    Pending,
    Failed(&'a Import, &'a Error),
}

pub struct ImportSession {
    requested: Import,
    displayed: Option<Import>,
    error: Option<Error>,
    sheets: Vec<String>,
}

pub struct ImportJob {
    import: Import,
    needs_catalog: bool,
}

pub struct ImportResult {
    import: Import,
    dataset: Result<Dataset, (Error, Option<Vec<String>>)>,
}

impl ImportJob {
    /// Blocking. Core selects the first worksheet by default and returns its catalog.
    /// If that sheet fails, try to recover the tabs without replacing the read error.
    pub fn run(self, path: &Path) -> ImportResult {
        let options = OpenOptions {
            sheet: self.import.sheet.clone(),
            has_header: self.import.has_header,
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
            import: self.import,
            dataset,
        }
    }
}

impl ImportSession {
    pub fn new(initial: Import) -> Self {
        Self {
            requested: initial,
            displayed: None,
            error: None,
            sheets: Vec::new(),
        }
    }

    pub fn load(&self) -> Load<'_> {
        match &self.error {
            Some(error) => Load::Failed(&self.requested, error),
            None if self.displayed() == Some(&self.requested) => Load::Ready,
            None => Load::Pending,
        }
    }

    pub fn displayed(&self) -> Option<&Import> {
        self.displayed.as_ref()
    }

    pub fn sheets(&self) -> &[String] {
        &self.sheets
    }

    /// A failed replacement leaves the controls on the table that is still displayed.
    pub fn selection(&self) -> &Import {
        match self.load() {
            Load::Failed(..) => self.displayed().unwrap_or(&self.requested),
            _ => &self.requested,
        }
    }

    pub fn request(&mut self, import: Import) {
        self.requested = import;
        self.error = None;
    }

    /// Take the latest request when the reader starts and after each completion.
    pub fn pending(&self) -> Option<ImportJob> {
        matches!(self.load(), Load::Pending).then(|| ImportJob {
            import: self.requested.clone(),
            needs_catalog: self.sheets.is_empty(),
        })
    }

    /// Commit the resolved options and catalog together. Only a current success
    /// returns a dataset for the window to install.
    pub fn finish(&mut self, result: ImportResult) -> Option<Dataset> {
        if result.import != self.requested || !matches!(self.load(), Load::Pending) {
            return None;
        }
        match result.dataset {
            Ok(dataset) => {
                if let FileMetadata::Xlsx { sheet, sheets } = dataset.metadata() {
                    self.requested.sheet = Some(sheet.clone());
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
