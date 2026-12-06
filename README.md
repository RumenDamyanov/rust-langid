# rumenx-langid

[![CI](https://github.com/RumenDamyanov/rust-langid/actions/workflows/ci.yml/badge.svg)](https://github.com/RumenDamyanov/rust-langid/actions/workflows/ci.yml)
[![CodeQL](https://github.com/RumenDamyanov/rust-langid/actions/workflows/github-code-scanning/codeql/badge.svg)](https://github.com/RumenDamyanov/rust-langid/actions/workflows/github-code-scanning/codeql)
[![Dependabot](https://github.com/RumenDamyanov/rust-langid/actions/workflows/dependabot/dependabot-updates/badge.svg)](https://github.com/RumenDamyanov/rust-langid/actions/workflows/dependabot/dependabot-updates)
[![codecov](https://codecov.io/gh/RumenDamyanov/rust-langid/branch/master/graph/badge.svg)](https://codecov.io/gh/RumenDamyanov/rust-langid)
[![crates.io](https://img.shields.io/crates/v/rumenx-langid.svg)](https://crates.io/crates/rumenx-langid)
[![docs.rs](https://docs.rs/rumenx-langid/badge.svg)](https://docs.rs/rumenx-langid)

`rumenx-langid` identifies the language of a text. A document that is clearly one language returns that language. When the leading languages are too close, the result is the distribution, with each language and its share.

This is a beta. It needs use in real projects before a stable 0.1.0. The crate targets Rust 1.85. The same thresholds and profiles are implemented for PHP in [php-langid](https://github.com/RumenDamyanov/php-langid) and for Go in [go-langid](https://github.com/RumenDamyanov/go-langid). Longer examples are on the [Examples](https://github.com/RumenDamyanov/rust-langid/wiki/Examples) wiki page.

## langid family

- [go-langid](https://github.com/RumenDamyanov/go-langid) — Go 1.25+
- [php-langid](https://github.com/RumenDamyanov/php-langid) — PHP 8.3+
- [rust-langid](https://github.com/RumenDamyanov/rust-langid) — this crate

## Rust crates

- [rust-sitemap](https://github.com/RumenDamyanov/rust-sitemap) — XML, text, HTML, and Google News sitemaps
- [rust-feed](https://github.com/RumenDamyanov/rust-feed) — RSS 2.0, Atom 1.0, and JSON Feed 1.1
- [rust-calendar](https://github.com/RumenDamyanov/rust-calendar) — iCalendar events
- [rust-vcard](https://github.com/RumenDamyanov/rust-vcard) — vCard 3.0 and 4.0
- [rust-seo](https://github.com/RumenDamyanov/rust-seo) — meta tags, JSON-LD, and a deterministic score
- [rust-geolocation](https://github.com/RumenDamyanov/rust-geolocation) — Cloudflare country headers and language choice
- [rust-chatbot](https://github.com/RumenDamyanov/rust-chatbot) — conversation state and a model trait

## Same rules as the PHP and Go packages

Method names use snake case. Invalid numbers return `Result` because Rust setters cannot throw. `detect_directory` takes the recursive flag explicitly. `true` walks subdirectories.

`outcome()` is `Outcome::Language("en")` or `Outcome::Distribution(Indexed::...)`. The PHP package returns the code string or the array directly. The Go module returns `Outcome` with `Decisive()` and `Code()`.

The score is the ranked character-trigram distance from Cavnar & Trenkle (1994), the method used by PEAR `Text_LanguageDetect`. Chunks vote by letter count. The decisive check uses basis points: the top share must reach **5500** (55%) and lead by **1500** (15 points). Percent values are rounded afterwards with the largest-remainder method.

Profiles for 52 languages come from public-domain Universal Declaration of Human Rights translations. The crate reads text. It does not extract PDF or Office text. Those files are `Error::BinaryDocument` with reason `binary_document`.

## Install

`0.1.0-beta.1` is a prerelease. `cargo add rumenx-langid` will not select it. Pin the beta:

```toml
[dependencies]
rumenx-langid = "0.1.0-beta.1"
```

## A file

```rust
use rumenx_langid::{LanguageDetector, Outcome};

fn main() -> Result<(), rumenx_langid::Error> {
    let detector = LanguageDetector::default();
    let result = detector.detect_file("notes/sofia.txt")?;

    match result.outcome() {
        Outcome::Language(code) => {
            let language = result.language().expect("decisive result");
            println!("{code} {}", language.name());
        }
        Outcome::Distribution(indexed) => {
            println!("{indexed:?}");
        }
    }
    Ok(())
}
```

A close English and French text returns `Outcome::Distribution(Indexed::ByLanguage([("en", 52), ("fr", 48)]))` with the default percent scale. `primary()` is still the larger share. `share_of("fr")` reads one share.

## Index and scale

```rust
use rumenx_langid::{DetectorConfig, IndexMode, LanguageDetector, ShareScale};

let detector = LanguageDetector::new(
    DetectorConfig::new()
        .with_index_mode(IndexMode::Share)
        .with_share_scale(ShareScale::Percent)
        .with_min_margin(2_000)?,
);

let indexed = detector.detect(text)?.indexed();
// Indexed::ByShare([(52, "en"), (48, "fr")])
```

| Mode | Rust | Shape |
| --- | --- | --- |
| Language, then share | `IndexMode::Language` | `ByLanguage([("en", 52), ("fr", 48)])` |
| Share, then language | `IndexMode::Share` | `ByShare([(52, "en"), (48, "fr")])` |
| Rank order | `IndexMode::Order` | `ByOrder`, each row has `code()`, `name()`, and `share()` |

`ShareScale::BasisPoints` reports integers from 0 to 10000. `with_max_languages(3)` keeps the first rows and does not rescale them.

## A directory

```rust
let batch = detector.detect_directory("/documents", true)?;

for file in batch.files() {
    if let Some(detection) = file.detection() {
        println!("{} {}", file.path().display(), detection.primary().code());
    } else if let Some(error) = file.error() {
        println!("{} {}", file.path().display(), error.reason());
    }
}
```

Text extensions are `txt`, `md`, `markdown`, `html`, `htm`, `xhtml`, `xml`, `csv`, `json`, `rst`, `log`, and `text`. Markup is stripped for HTML and XML. UTF-8 and UTF-16 with a BOM are accepted. Symbolic links and dotfiles are skipped. The default limits are 5 MiB and 5000 files. `detect_paths` records a per-file error and continues.

`with_only_languages(&["en", "bg", "fr", "sv"])?` limits the comparison set. Unknown codes are `unknown_language`. `languages()` lists the shipped catalog.

## Development

```bash
make quality
make coverage
```

`make quality` checks formatting, runs Clippy with warnings denied, and runs the tests. Coverage uses `cargo-tarpaulin`. `make audit` uses `cargo-audit`.

Publishing happens from a GitHub Release. The tag is `v0.1.0-beta.1` or `0.1.0-beta.1`, and the version after an optional `v` must match `Cargo.toml`. A bare tag push does not publish the crate. If the release was saved as a pre-release and the workflow did not start, open Actions, choose **Publish to crates.io**, run it from branch `master`, and enter that tag.

## Guides

- [Examples](https://github.com/RumenDamyanov/rust-langid/wiki/Examples) — index modes, a directory report, HTML, an allow-list, basis points, and a wider margin
- [Configuration](https://github.com/RumenDamyanov/rust-langid/wiki/Configuration)
- [Files](https://github.com/RumenDamyanov/rust-langid/wiki/Files)
- [Quick-Start](https://github.com/RumenDamyanov/rust-langid/wiki/Quick-Start)

## Funding

[![Donate using Liberapay](https://liberapay.com/assets/widgets/donate.svg)](https://liberapay.com/RumenX/donate)

## License

MIT. See [LICENSE.md](LICENSE.md).
