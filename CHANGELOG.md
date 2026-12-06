# Changelog

## 0.1.0 - 2026-12-06

First stable release. Detection behavior matches `0.1.0-beta.1`.

- The public API, thresholds, profiles, and shared sample results are unchanged.
- The README names the Go module `go.rumenx.com/langid` beside the PHP package.
- Donations are listed on Liberapay only.
- `unicode-normalization` is 0.1.26.

## 0.1.0-beta.1

First beta of `rumenx-langid`.

- Identify the main language of a text, or return a share distribution when the lead is inside the configured margin.
- Ranked character-trigram scoring for 52 languages, shared with `rumenx/php-langid`.
- `IndexMode` and `ShareScale` for language-first, share-first, and rank-ordered results.
- `detect`, `detect_file`, `detect_paths`, and `detect_directory`.
- HTML and XML stripping, UTF-8 and UTF-16 BOM input, and a binary-file error for PDF and Office documents.
