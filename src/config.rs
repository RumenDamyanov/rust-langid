use crate::error::Error;

/// How an inconclusive distribution is indexed.
///
/// `Language` pairs the language code with its share. `Share` pairs the share
/// with the code, as a list, because two languages can have the same share.
/// `Order` is the rank-ordered rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IndexMode {
    /// `en` then `52`.
    #[default]
    Language,
    /// `52` then `en`.
    Share,
    /// Rank order, with the language name included.
    Order,
}

/// Integer scale used for reported shares.
///
/// Percent values are 0 to 100 and sum to 100. Basis point values are 0 to
/// 10000 and sum to 10000. Both use the largest-remainder method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShareScale {
    /// Whole percents.
    #[default]
    Percent,
    /// Hundredths of a percent.
    BasisPoints,
}

/// Thresholds and presentation options for a detector.
///
/// A result is decisive when the top language reaches `min_share` and leads
/// the second language by at least `min_margin`. Shares are basis points
/// until they are formatted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectorConfig {
    min_share: u32,
    min_margin: u32,
    noise_floor: u32,
    max_languages: usize,
    index_mode: IndexMode,
    share_scale: ShareScale,
    chunk_chars: usize,
    min_chunk_letters: usize,
    min_letters: usize,
    max_bytes: u64,
    max_files: usize,
    only_languages: Option<Vec<String>>,
}

impl Default for DetectorConfig {
    fn default() -> Self {
        Self {
            min_share: 5500,
            min_margin: 1500,
            noise_floor: 200,
            max_languages: 0,
            index_mode: IndexMode::Language,
            share_scale: ShareScale::Percent,
            chunk_chars: 280,
            min_chunk_letters: 50,
            min_letters: 40,
            max_bytes: 5 * 1024 * 1024,
            max_files: 5000,
            only_languages: None,
        }
    }
}

impl DetectorConfig {
    /// Default thresholds: 55% share, 15 point lead, 2% noise floor.
    pub fn new() -> Self {
        Self::default()
    }

    /// Minimum share, in basis points, required to return one language.
    pub fn min_share(&self) -> u32 {
        self.min_share
    }

    /// Minimum lead over the second language, in basis points.
    pub fn min_margin(&self) -> u32 {
        self.min_margin
    }

    /// Languages below this share are dropped before the decisive check.
    pub fn noise_floor(&self) -> u32 {
        self.noise_floor
    }

    /// Cap on returned languages. Zero keeps every language above the noise floor.
    pub fn max_languages(&self) -> usize {
        self.max_languages
    }

    /// Index used for an inconclusive distribution.
    pub fn index_mode(&self) -> IndexMode {
        self.index_mode
    }

    /// Percent or basis points.
    pub fn share_scale(&self) -> ShareScale {
        self.share_scale
    }

    /// Target number of letters in a classified chunk.
    pub fn chunk_chars(&self) -> usize {
        self.chunk_chars
    }

    /// Trailing chunks smaller than this are merged into the previous chunk.
    pub fn min_chunk_letters(&self) -> usize {
        self.min_chunk_letters
    }

    /// Reject text with fewer letters than this.
    pub fn min_letters(&self) -> usize {
        self.min_letters
    }

    /// Largest file, in bytes, that `detect_file` will read.
    pub fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    /// Largest directory listing `detect_directory` will accept.
    pub fn max_files(&self) -> usize {
        self.max_files
    }

    /// Language codes to consider, or all shipped languages when unset.
    pub fn only_languages(&self) -> Option<&[String]> {
        self.only_languages.as_deref()
    }

    /// Set the minimum share in basis points.
    pub fn with_min_share(mut self, basis_points: u32) -> Result<Self, Error> {
        assert_range(basis_points, 0, 10_000, "min_share")?;
        self.min_share = basis_points;
        Ok(self)
    }

    /// Set the minimum lead in basis points.
    pub fn with_min_margin(mut self, basis_points: u32) -> Result<Self, Error> {
        assert_range(basis_points, 0, 10_000, "min_margin")?;
        self.min_margin = basis_points;
        Ok(self)
    }

    /// Set the noise floor in basis points.
    pub fn with_noise_floor(mut self, basis_points: u32) -> Result<Self, Error> {
        assert_range(basis_points, 0, 10_000, "noise_floor")?;
        self.noise_floor = basis_points;
        Ok(self)
    }

    /// Cap how many languages are returned.
    pub fn with_max_languages(mut self, limit: usize) -> Self {
        self.max_languages = limit;
        self
    }

    /// Choose the distribution index.
    pub fn with_index_mode(mut self, index_mode: IndexMode) -> Self {
        self.index_mode = index_mode;
        self
    }

    /// Choose percent or basis points.
    pub fn with_share_scale(mut self, share_scale: ShareScale) -> Self {
        self.share_scale = share_scale;
        self
    }

    /// Set the target chunk size in letters.
    pub fn with_chunk_chars(mut self, chars: usize) -> Result<Self, Error> {
        if chars < 20 {
            return Err(Error::InvalidConfig("chunk_chars must be at least 20"));
        }
        if self.min_chunk_letters > chars {
            return Err(Error::InvalidConfig(
                "chunk_chars must be greater than or equal to min_chunk_letters",
            ));
        }
        self.chunk_chars = chars;
        Ok(self)
    }

    /// Set the smallest chunk that is kept on its own.
    pub fn with_min_chunk_letters(mut self, letters: usize) -> Result<Self, Error> {
        if letters < 1 {
            return Err(Error::InvalidConfig("min_chunk_letters must be at least 1"));
        }
        if letters > self.chunk_chars {
            return Err(Error::InvalidConfig(
                "min_chunk_letters must be less than or equal to chunk_chars",
            ));
        }
        self.min_chunk_letters = letters;
        Ok(self)
    }

    /// Set the minimum number of letters.
    pub fn with_min_letters(mut self, letters: usize) -> Result<Self, Error> {
        if letters < 1 {
            return Err(Error::InvalidConfig("min_letters must be at least 1"));
        }
        self.min_letters = letters;
        Ok(self)
    }

    /// Set the largest file size in bytes.
    pub fn with_max_bytes(mut self, bytes: u64) -> Result<Self, Error> {
        if bytes < 1 {
            return Err(Error::InvalidConfig("max_bytes must be at least 1"));
        }
        self.max_bytes = bytes;
        Ok(self)
    }

    /// Set the largest directory listing.
    pub fn with_max_files(mut self, files: usize) -> Result<Self, Error> {
        if files < 1 {
            return Err(Error::InvalidConfig("max_files must be at least 1"));
        }
        self.max_files = files;
        Ok(self)
    }

    /// Consider only these language codes.
    pub fn with_only_languages(mut self, codes: &[&str]) -> Result<Self, Error> {
        if codes.is_empty() {
            return Err(Error::InvalidConfig(
                "only_languages needs at least one code",
            ));
        }
        let mut normalized = Vec::new();
        for code in codes {
            if code.is_empty() {
                return Err(Error::InvalidConfig("language codes cannot be empty"));
            }
            let lower = code.to_ascii_lowercase();
            if !normalized.contains(&lower) {
                normalized.push(lower);
            }
        }
        self.only_languages = Some(normalized);
        Ok(self)
    }
}

fn assert_range(value: u32, min: u32, max: u32, name: &'static str) -> Result<(), Error> {
    if value < min || value > max {
        return Err(Error::InvalidConfig(match name {
            "min_share" => "min_share must be between 0 and 10000",
            "min_margin" => "min_margin must be between 0 and 10000",
            "noise_floor" => "noise_floor must be between 0 and 10000",
            _ => "value is out of range",
        }));
    }
    Ok(())
}
