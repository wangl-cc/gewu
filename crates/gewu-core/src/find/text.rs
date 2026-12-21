//! Literal matching shared by cell search, text filters and list searches.
use regex::{Regex, RegexBuilder};

use super::FindError;
use crate::TextMatch;

/// A literal substring search with Unicode simple case folding.
/// Input is not trimmed. An empty query matches every string.
pub struct TextSearch {
    pub(crate) literal: Box<str>,
    pub(crate) mode: TextMatch,
    pub(crate) pattern: Regex,
}

impl TextSearch {
    /// Compile once per edit. An oversized query returns a compilation error.
    pub fn new(text: &str) -> Result<Self, FindError> {
        Self::compile(text, TextMatch::Contains)
            .map_err(|source| FindError::QueryCompilationFailed { source })
    }

    pub(crate) fn compile(text: &str, mode: TextMatch) -> Result<Self, regex::Error> {
        let literal = regex::escape(text);
        let pattern = match mode {
            TextMatch::Contains => literal,
            TextMatch::Equals => format!(r"\A{literal}\z"),
        };
        Ok(Self {
            literal: text.into(),
            mode,
            pattern: RegexBuilder::new(&pattern).case_insensitive(true).build()?,
        })
    }

    pub fn is_match(&self, value: &str) -> bool {
        self.pattern.is_match(value)
    }
}
