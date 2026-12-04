use std::path::{Path, PathBuf};

use crate::config::IndexMode;
use crate::error::Error;

/// One language and its share of the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageShare {
    code: String,
    name: String,
    share: u32,
}

impl LanguageShare {
    pub(crate) fn new(code: impl Into<String>, name: impl Into<String>, share: u32) -> Self {
        Self {
            code: code.into(),
            name: name.into(),
            share,
        }
    }

    /// ISO 639-1 code, for example `en`.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// English name of the language.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Share in the configured scale.
    pub fn share(&self) -> u32 {
        self.share
    }
}

/// A language shipped with the profiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogLanguage {
    /// ISO 639-1 code.
    pub code: String,
    /// English name.
    pub name: String,
    /// Writing system used to choose the comparison set.
    pub script: String,
}

/// Distribution in the configured index mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Indexed {
    /// Language code, then share. Highest share first.
    ByLanguage(Vec<(String, u32)>),
    /// Share, then language code.
    ByShare(Vec<(u32, String)>),
    /// Rank order, including the English name.
    ByOrder(Vec<LanguageShare>),
}

/// The value to keep: one language, or the distribution when the lead is too small.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Decisive language code.
    Language(String),
    /// Inconclusive distribution.
    Distribution(Indexed),
}

/// Language decision for one text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    decisive: bool,
    languages: Vec<LanguageShare>,
    index_mode: IndexMode,
}

impl Detection {
    pub(crate) fn new(
        decisive: bool,
        languages: Vec<LanguageShare>,
        index_mode: IndexMode,
    ) -> Self {
        Self {
            decisive,
            languages,
            index_mode,
        }
    }

    /// Whether one language leads by the configured margin.
    pub fn is_decisive(&self) -> bool {
        self.decisive
    }

    /// The main language when the lead is large enough.
    pub fn language(&self) -> Option<&LanguageShare> {
        if self.decisive {
            self.languages.first()
        } else {
            None
        }
    }

    /// The language with the largest share, even when the result is inconclusive.
    pub fn primary(&self) -> &LanguageShare {
        &self.languages[0]
    }

    /// Languages above the noise floor, highest share first.
    pub fn languages(&self) -> &[LanguageShare] {
        &self.languages
    }

    /// Language code when the result is decisive, otherwise the indexed distribution.
    pub fn outcome(&self) -> Outcome {
        if self.decisive {
            Outcome::Language(self.languages[0].code.clone())
        } else {
            Outcome::Distribution(self.indexed())
        }
    }

    /// Share for a language code, or zero when that language was dropped.
    pub fn share_of(&self, code: &str) -> u32 {
        self.languages
            .iter()
            .find(|language| language.code == code)
            .map(|language| language.share)
            .unwrap_or(0)
    }

    /// Distribution in the configured index mode.
    pub fn indexed(&self) -> Indexed {
        match self.index_mode {
            IndexMode::Language => Indexed::ByLanguage(
                self.languages
                    .iter()
                    .map(|language| (language.code.clone(), language.share))
                    .collect(),
            ),
            IndexMode::Share => Indexed::ByShare(
                self.languages
                    .iter()
                    .map(|language| (language.share, language.code.clone()))
                    .collect(),
            ),
            IndexMode::Order => Indexed::ByOrder(self.languages.clone()),
        }
    }
}

/// One path from a directory or a list of paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDetection {
    path: PathBuf,
    detection: Option<Detection>,
    error: Option<Error>,
}

impl FileDetection {
    pub(crate) fn detected(path: PathBuf, detection: Detection) -> Self {
        Self {
            path,
            detection: Some(detection),
            error: None,
        }
    }

    pub(crate) fn failed(path: PathBuf, error: Error) -> Self {
        Self {
            path,
            detection: None,
            error: Some(error),
        }
    }

    /// Path that was requested.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether this path produced a detection.
    pub fn ok(&self) -> bool {
        self.detection.is_some()
    }

    /// Detection, when the file could be read and classified.
    pub fn detection(&self) -> Option<&Detection> {
        self.detection.as_ref()
    }

    /// Error, when the file was skipped or rejected.
    pub fn error(&self) -> Option<&Error> {
        self.error.as_ref()
    }
}

/// Per-file results. One unreadable file does not discard the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchResult {
    files: Vec<FileDetection>,
}

impl BatchResult {
    pub(crate) fn new(files: Vec<FileDetection>) -> Self {
        Self { files }
    }

    /// Every recorded path, in listing order.
    pub fn files(&self) -> &[FileDetection] {
        &self.files
    }

    /// Paths that produced a detection.
    pub fn detected(&self) -> Vec<&FileDetection> {
        self.files.iter().filter(|file| file.ok()).collect()
    }

    /// Paths that failed.
    pub fn errors(&self) -> Vec<&FileDetection> {
        self.files.iter().filter(|file| !file.ok()).collect()
    }
}
