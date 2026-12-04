/// Failures while reading text or deciding its language.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The text has fewer letters than the configured minimum.
    #[error("the text has {letters} letters; at least {minimum} are required")]
    TextTooShort {
        /// Letters found in the text.
        letters: usize,
        /// Configured minimum.
        minimum: usize,
    },

    /// No selected language could be scored.
    #[error("the text has no classifiable letters in the selected languages")]
    NoClassifiableText,

    /// The bytes are not UTF-8 or a supported UTF-16 BOM.
    #[error("text is not valid UTF-8")]
    InvalidEncoding,

    /// PDF and similar files are not decoded by this crate.
    #[error("the file is binary. extract the text before detecting its language")]
    BinaryDocument,

    /// The path does not exist.
    #[error("file not found: {path}")]
    FileNotFound {
        /// Path that was requested.
        path: String,
    },

    /// The file is larger than `max_bytes`.
    #[error("file is {bytes} bytes; the limit is {maximum}")]
    FileTooLarge {
        /// Path that was requested.
        path: String,
        /// Size in bytes.
        bytes: u64,
        /// Configured limit.
        maximum: u64,
    },

    /// The path exists but could not be read.
    #[error("path cannot be read: {path}")]
    Unreadable {
        /// Path that was requested.
        path: String,
    },

    /// A directory was required.
    #[error("expected a directory: {path}")]
    NotADirectory {
        /// Path that was requested.
        path: String,
    },

    /// A file was required.
    #[error("expected a file: {path}")]
    NotAFile {
        /// Path that was requested.
        path: String,
    },

    /// The path is empty or contains a NUL byte.
    #[error("the path is empty or contains a NUL byte")]
    InvalidPath,

    /// A configuration value is outside its allowed range.
    #[error("{0}")]
    InvalidConfig(&'static str),

    /// `only_languages` named a code this crate does not ship.
    #[error("unknown language code: {0}")]
    UnknownLanguage(String),

    /// The directory listing is larger than `max_files`.
    #[error("the directory has more than {0} files")]
    TooManyFiles(usize),
}

impl Error {
    /// Stable reason code shared with the PHP package.
    pub fn reason(&self) -> &'static str {
        match self {
            Self::TextTooShort { .. } => "text_too_short",
            Self::NoClassifiableText => "no_classifiable_text",
            Self::InvalidEncoding => "invalid_encoding",
            Self::BinaryDocument => "binary_document",
            Self::FileNotFound { .. } => "file_not_found",
            Self::FileTooLarge { .. } => "file_too_large",
            Self::Unreadable { .. } => "unreadable",
            Self::NotADirectory { .. } => "not_a_directory",
            Self::NotAFile { .. } => "not_a_file",
            Self::InvalidPath => "invalid_path",
            Self::InvalidConfig(_) => "invalid_config",
            Self::UnknownLanguage(_) => "unknown_language",
            Self::TooManyFiles(_) => "too_many_files",
        }
    }
}
