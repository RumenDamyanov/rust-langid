use std::collections::HashMap;
use std::path::Path;

use crate::config::{DetectorConfig, ShareScale};
use crate::engine::{self, apportion};
use crate::error::Error;
use crate::profile::{self, Profile};
use crate::result::{BatchResult, CatalogLanguage, Detection, FileDetection, LanguageShare};
use crate::text::{self, ExtensionKind};

/// Identifies the language of a text.
///
/// A clear document returns one language code. When the top languages are too
/// close, [`Detection::outcome`] returns the distribution instead.
pub struct LanguageDetector {
    config: DetectorConfig,
}

impl Default for LanguageDetector {
    fn default() -> Self {
        Self::new(DetectorConfig::new())
    }
}

impl LanguageDetector {
    /// Detector with the given thresholds.
    pub fn new(config: DetectorConfig) -> Self {
        Self { config }
    }

    /// Languages shipped with the profiles, in profile order.
    pub fn languages(&self) -> Vec<CatalogLanguage> {
        profile::model()
            .profiles
            .iter()
            .map(|profile| CatalogLanguage {
                code: profile.code.clone(),
                name: profile.name.clone(),
                script: profile.script.clone(),
            })
            .collect()
    }

    /// Detect the language of UTF-8 text. HTML is stripped when the text looks like markup.
    pub fn detect(&self, text: &str) -> Result<Detection, Error> {
        let plain = text::prepare_string(text, None)?;
        self.classify(&plain)
    }

    /// Read a text file and detect its language.
    ///
    /// UTF-8 and UTF-16 with a BOM are accepted. PDF and other binary files
    /// return [`Error::BinaryDocument`].
    pub fn detect_file(&self, path: impl AsRef<Path>) -> Result<Detection, Error> {
        let text = text::read_file(path.as_ref(), self.config.max_bytes())?;
        self.classify(&text)
    }

    /// Detect each path. A failure is stored on that entry.
    pub fn detect_paths<P: AsRef<Path>>(&self, paths: &[P]) -> BatchResult {
        let mut files = Vec::with_capacity(paths.len());
        for path in paths {
            let path = path.as_ref();
            match self.detect_file(path) {
                Ok(detection) => files.push(FileDetection::detected(path.to_path_buf(), detection)),
                Err(error) => files.push(FileDetection::failed(path.to_path_buf(), error)),
            }
        }
        BatchResult::new(files)
    }

    /// Detect text files in a directory.
    ///
    /// `recursive` walks subdirectories. Symbolic links are skipped. PDF and
    /// office documents are recorded as binary errors. Other extensions are omitted.
    pub fn detect_directory(
        &self,
        directory: impl AsRef<Path>,
        recursive: bool,
    ) -> Result<BatchResult, Error> {
        let paths = text::collect(directory.as_ref(), recursive, self.config.max_files())?;
        let mut files = Vec::new();
        for path in paths {
            match text::extension_kind(&path) {
                ExtensionKind::Skip => continue,
                ExtensionKind::Binary => {
                    files.push(FileDetection::failed(path, Error::BinaryDocument))
                }
                ExtensionKind::Text => match self.detect_file(&path) {
                    Ok(detection) => files.push(FileDetection::detected(path, detection)),
                    Err(error) => files.push(FileDetection::failed(path, error)),
                },
            }
        }
        Ok(BatchResult::new(files))
    }

    fn classify(&self, text: &str) -> Result<Detection, Error> {
        let model = profile::model();
        let selected = selected_profiles(&self.config, &model.profiles)?;
        let analysis = engine::analyze(text, &self.config, &selected)?;
        let mut rows = analysis.rows;
        if self.config.share_scale() == ShareScale::Percent {
            let counts: HashMap<String, u64> = rows.iter().cloned().collect();
            rows = apportion(&counts, 100);
        }
        if self.config.max_languages() > 0 {
            rows.truncate(self.config.max_languages());
        }
        let names: HashMap<&str, &str> = model
            .profiles
            .iter()
            .map(|profile| (profile.code.as_str(), profile.name.as_str()))
            .collect();
        let languages = rows
            .into_iter()
            .map(|(code, share)| {
                let name = names
                    .get(code.as_str())
                    .map(|value| (*value).to_owned())
                    .unwrap_or_else(|| code.clone());
                LanguageShare::new(code, name, share as u32)
            })
            .collect();
        Ok(Detection::new(
            analysis.decisive,
            languages,
            self.config.index_mode(),
        ))
    }
}

fn selected_profiles<'a>(
    config: &DetectorConfig,
    profiles: &'a [Profile],
) -> Result<Vec<&'a Profile>, Error> {
    let Some(only) = config.only_languages() else {
        return Ok(profiles.iter().collect());
    };
    let mut selected = Vec::with_capacity(only.len());
    for code in only {
        let Some(profile) = profiles.iter().find(|profile| profile.code == *code) else {
            return Err(Error::UnknownLanguage(code.clone()));
        };
        selected.push(profile);
    }
    Ok(selected)
}
