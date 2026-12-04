#![deny(missing_docs)]

//! Detect the main language of a text.
//!
//! A document that is mostly one language returns that language. When the top
//! shares are too close, the result keeps the distribution instead of
//! assigning the larger one. The scores are the ranked character-trigram
//! distance described by Cavnar and Trenkle (1994), the same family of
//! algorithm as PEAR `Text_LanguageDetect`, applied to chunks of the text.
//!
//! Profiles are trained on public-domain Universal Declaration of Human Rights
//! translations. The crate reads text you pass in. It does not fetch a network
//! resource or extract text from PDF.

mod config;
mod detector;
mod engine;
mod error;
mod profile;
mod result;
mod text;

pub use config::{DetectorConfig, IndexMode, ShareScale};
pub use detector::LanguageDetector;
pub use error::Error;
pub use result::{
    BatchResult, CatalogLanguage, Detection, FileDetection, Indexed, LanguageShare, Outcome,
};
