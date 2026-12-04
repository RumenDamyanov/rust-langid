use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use rumenx_langid::{DetectorConfig, IndexMode, Indexed, LanguageDetector, Outcome, ShareScale};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    paragraphs: std::collections::HashMap<String, String>,
    quote_fr: String,
    basis: std::collections::HashMap<String, Vec<(String, u32)>>,
    decisive: std::collections::HashMap<String, bool>,
}

fn fixture() -> Fixture {
    serde_json::from_str(include_str!("fixtures/samples.json")).expect("fixtures")
}

fn texts(fixture: &Fixture) -> std::collections::HashMap<String, String> {
    let mut texts = fixture.paragraphs.clone();
    texts.insert(
        "quote".to_owned(),
        format!("{} {}", fixture.paragraphs["en"], fixture.quote_fr),
    );
    texts.insert(
        "half".to_owned(),
        format!("{}\n{}", fixture.paragraphs["en"], fixture.paragraphs["fr"]),
    );
    texts.insert(
        "four".to_owned(),
        format!(
            "{}\n{}\n{}\n{}",
            fixture.paragraphs["en"],
            fixture.paragraphs["fr"],
            fixture.paragraphs["de"],
            fixture.paragraphs["sv"]
        ),
    );
    texts
}

fn temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("langid-{nanos}"));
    fs::create_dir(&dir).expect("temp dir");
    dir
}

fn utf16(text: &str, big_endian: bool) -> Vec<u8> {
    let mut bytes = if big_endian {
        vec![0xFE, 0xFF]
    } else {
        vec![0xFF, 0xFE]
    };
    for unit in text.encode_utf16() {
        let pair = if big_endian {
            unit.to_be_bytes()
        } else {
            unit.to_le_bytes()
        };
        bytes.extend_from_slice(&pair);
    }
    bytes
}

#[test]
fn matches_shared_basis_points() {
    let fixture = fixture();
    let texts = texts(&fixture);
    let detector =
        LanguageDetector::new(DetectorConfig::new().with_share_scale(ShareScale::BasisPoints));
    for (key, expected) in &fixture.basis {
        let result = detector.detect(&texts[key]).expect("detect");
        let actual: Vec<(String, u32)> = result
            .languages()
            .iter()
            .map(|language| (language.code().to_owned(), language.share()))
            .collect();
        assert_eq!(&actual, expected, "{key}");
        assert_eq!(result.is_decisive(), fixture.decisive[key], "{key}");
    }
}

#[test]
fn returns_one_language_when_the_lead_is_clear() {
    let fixture = fixture();
    let result = LanguageDetector::default()
        .detect(&fixture.paragraphs["en"])
        .expect("detect");
    assert!(result.is_decisive());
    assert_eq!(result.outcome(), Outcome::Language("en".to_owned()));
    let language = result.language().expect("language");
    assert_eq!(language.code(), "en");
    assert_eq!(language.name(), "English");
    assert_eq!(language.share(), 100);
    assert_eq!(result.primary().code(), "en");
}

#[test]
fn returns_both_languages_when_the_split_is_close() {
    let texts = texts(&fixture());
    let result = LanguageDetector::default()
        .detect(&texts["half"])
        .expect("detect");
    assert!(!result.is_decisive());
    assert!(result.language().is_none());
    assert_eq!(result.primary().code(), "en");
    assert_eq!(
        result.outcome(),
        Outcome::Distribution(Indexed::ByLanguage(vec![
            ("en".to_owned(), 52),
            ("fr".to_owned(), 48),
        ]))
    );
    assert_eq!(result.share_of("en"), 52);
    assert_eq!(result.share_of("de"), 0);
}

#[test]
fn keeps_a_french_quotation_as_english() {
    let texts = texts(&fixture());
    let result = LanguageDetector::default()
        .detect(&texts["quote"])
        .expect("detect");
    assert_eq!(result.outcome(), Outcome::Language("en".to_owned()));
    assert_eq!(
        result.indexed(),
        Indexed::ByLanguage(vec![("en".to_owned(), 75), ("fr".to_owned(), 25)])
    );
}

#[test]
fn indexes_by_share_or_rank() {
    let texts = texts(&fixture());
    let by_share = LanguageDetector::new(DetectorConfig::new().with_index_mode(IndexMode::Share));
    let by_order = LanguageDetector::new(DetectorConfig::new().with_index_mode(IndexMode::Order));
    assert_eq!(
        by_share.detect(&texts["half"]).expect("share").indexed(),
        Indexed::ByShare(vec![(52, "en".to_owned()), (48, "fr".to_owned())])
    );
    let ordered = by_order.detect(&texts["half"]).expect("order").indexed();
    match ordered {
        Indexed::ByOrder(rows) => {
            assert_eq!(rows[0].code(), "en");
            assert_eq!(rows[0].name(), "English");
            assert_eq!(rows[0].share(), 52);
            assert_eq!(rows[1].code(), "fr");
            assert_eq!(rows[1].share(), 48);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn noise_floor_drops_the_small_language() {
    let texts = texts(&fixture());
    let detector = LanguageDetector::new(
        DetectorConfig::new()
            .with_share_scale(ShareScale::BasisPoints)
            .with_noise_floor(2000)
            .expect("floor"),
    );
    let result = detector.detect(&texts["sv"]).expect("detect");
    assert_eq!(result.share_of("sv"), 10_000);
    assert_eq!(result.share_of("nb"), 0);
    assert!(result.is_decisive());
}

#[test]
fn wider_margin_keeps_a_clear_lead_inconclusive() {
    let texts = texts(&fixture());
    let detector =
        LanguageDetector::new(DetectorConfig::new().with_min_margin(9000).expect("margin"));
    let result = detector.detect(&texts["quote"]).expect("detect");
    assert!(!result.is_decisive());
    assert_eq!(result.primary().code(), "en");
}

#[test]
fn max_languages_does_not_change_the_decisive_flag() {
    let texts = texts(&fixture());
    let detector = LanguageDetector::new(DetectorConfig::new().with_max_languages(1));
    let result = detector.detect(&texts["half"]).expect("detect");
    assert!(!result.is_decisive());
    assert_eq!(
        result.indexed(),
        Indexed::ByLanguage(vec![("en".to_owned(), 52)])
    );
}

#[test]
fn lists_supported_languages() {
    let catalog = LanguageDetector::default().languages();
    assert_eq!(catalog.len(), 52);
    assert_eq!(catalog[1].code, "bg");
    assert_eq!(catalog[1].name, "Bulgarian");
    assert_eq!(catalog[1].script, "Cyrillic");
    assert!(catalog.iter().any(|language| language.code == "sv"));
}

#[test]
fn rejects_unknown_codes_and_text_outside_the_selected_script() {
    let english = &fixture().paragraphs["en"];
    let unknown = LanguageDetector::new(
        DetectorConfig::new()
            .with_only_languages(&["zz"])
            .expect("codes"),
    );
    assert_eq!(
        unknown.detect(english).expect_err("unknown").reason(),
        "unknown_language"
    );
    let cyrillic = LanguageDetector::new(
        DetectorConfig::new()
            .with_only_languages(&["bg"])
            .expect("codes"),
    );
    assert_eq!(
        cyrillic.detect(english).expect_err("script").reason(),
        "no_classifiable_text"
    );
}

#[test]
fn rejects_short_text_and_invalid_config() {
    assert_eq!(
        LanguageDetector::default()
            .detect("Hello")
            .expect_err("short")
            .reason(),
        "text_too_short"
    );
    assert_eq!(
        DetectorConfig::new()
            .with_min_share(10_001)
            .expect_err("share")
            .reason(),
        "invalid_config"
    );
    assert!(DetectorConfig::new().with_chunk_chars(19).is_err());
    assert!(DetectorConfig::new().with_min_chunk_letters(0).is_err());
    assert!(DetectorConfig::new().with_min_chunk_letters(281).is_err());
    assert!(DetectorConfig::new().with_chunk_chars(40).is_err());
    assert!(
        DetectorConfig::new()
            .with_min_chunk_letters(100)
            .expect("min")
            .with_chunk_chars(80)
            .is_err()
    );
    assert!(DetectorConfig::new().with_min_letters(0).is_err());
    assert!(DetectorConfig::new().with_max_bytes(0).is_err());
    assert!(DetectorConfig::new().with_max_files(0).is_err());
    assert!(DetectorConfig::new().with_only_languages(&[]).is_err());
    assert!(DetectorConfig::new().with_only_languages(&[""]).is_err());
}

#[test]
fn reads_text_html_and_utf16_and_skips_binary_files() {
    let fixture = fixture();
    let english = &fixture.paragraphs["en"];
    let directory = temp_dir();
    let nested = directory.join("nested");
    fs::create_dir(&nested).expect("nested");
    let french = "Ceci est une phrase française assez longue pour dominer le document. ".repeat(12);
    fs::write(directory.join("note.txt"), english).expect("write");
    fs::write(
        directory.join("page.html"),
        format!(
            "<html><head><script>{french}</script><style>.x{{color:red}}</style></head><body><p>{english}</p></body></html>"
        ),
    )
    .expect("write");
    let mut utf8 = vec![0xEF, 0xBB, 0xBF];
    utf8.extend(english.as_bytes());
    fs::write(directory.join("utf8.txt"), utf8).expect("write");
    fs::write(directory.join("utf16.txt"), utf16(english, false)).expect("write");
    fs::write(directory.join("report.pdf"), "%PDF-1.7\nbinary").expect("write");
    fs::write(directory.join("short.txt"), "Hi").expect("write");
    fs::write(directory.join("broken.txt"), [0xFF]).expect("write");
    fs::write(directory.join(".hidden.txt"), english).expect("write");
    fs::write(directory.join("photo.png"), "not text").expect("write");
    fs::write(nested.join("deep.txt"), &fixture.paragraphs["fr"]).expect("write");
    #[cfg(unix)]
    std::os::unix::fs::symlink(directory.join("note.txt"), directory.join("link.txt"))
        .expect("link");

    let detector = LanguageDetector::default();
    let batch = detector
        .detect_directory(&directory, true)
        .expect("directory");
    let mut by_name = std::collections::HashMap::new();
    for file in batch.files() {
        by_name.insert(
            file.path().file_name().expect("name").to_owned(),
            file.clone(),
        );
    }
    let outcome = |name: &str| {
        by_name[&std::ffi::OsString::from(name)]
            .detection()
            .expect(name)
            .outcome()
    };
    assert_eq!(outcome("note.txt"), Outcome::Language("en".to_owned()));
    assert_eq!(outcome("page.html"), Outcome::Language("en".to_owned()));
    assert_eq!(outcome("utf8.txt"), Outcome::Language("en".to_owned()));
    assert_eq!(outcome("utf16.txt"), Outcome::Language("en".to_owned()));
    assert_eq!(outcome("deep.txt"), Outcome::Language("fr".to_owned()));
    assert_eq!(
        by_name[&std::ffi::OsString::from("report.pdf")]
            .error()
            .expect("pdf")
            .reason(),
        "binary_document"
    );
    assert_eq!(
        by_name[&std::ffi::OsString::from("short.txt")]
            .error()
            .expect("short")
            .reason(),
        "text_too_short"
    );
    assert_eq!(
        by_name[&std::ffi::OsString::from("broken.txt")]
            .error()
            .expect("broken")
            .reason(),
        "invalid_encoding"
    );
    assert!(!by_name.contains_key(&std::ffi::OsString::from("link.txt")));
    assert!(!by_name.contains_key(&std::ffi::OsString::from(".hidden.txt")));
    assert!(!by_name.contains_key(&std::ffi::OsString::from("photo.png")));
    assert!(!batch.detected().is_empty());
    assert!(!batch.errors().is_empty());

    let flat = detector.detect_directory(&directory, false).expect("flat");
    assert!(
        flat.files()
            .iter()
            .all(|file| file.path().file_name().unwrap() != "deep.txt")
    );
    fs::remove_dir_all(&directory).expect("cleanup");
}

#[test]
fn records_missing_paths_and_rejects_bad_paths() {
    let directory = temp_dir();
    let batch = LanguageDetector::default()
        .detect_paths(&[directory.join("missing.txt"), directory.clone()]);
    assert_eq!(
        batch.files()[0].error().expect("missing").reason(),
        "file_not_found"
    );
    assert_eq!(
        batch.files()[1].error().expect("dir").reason(),
        "not_a_file"
    );

    let german = fixture().paragraphs["de"].clone();
    let path = directory.join("note.txt");
    fs::write(&path, &german).expect("write");
    assert_eq!(
        LanguageDetector::default()
            .detect_file(PathBuf::new())
            .expect_err("empty")
            .reason(),
        "invalid_path"
    );
    let detector = LanguageDetector::new(DetectorConfig::new().with_max_bytes(32).expect("bytes"));
    assert_eq!(
        detector.detect_file(&path).expect_err("large").reason(),
        "file_too_large"
    );
    assert_eq!(
        LanguageDetector::default()
            .detect_directory(&path, true)
            .expect_err("not dir")
            .reason(),
        "not_a_directory"
    );

    fs::write(directory.join("a.txt"), &german).expect("write");
    fs::write(directory.join("b.txt"), &german).expect("write");
    let limited = LanguageDetector::new(DetectorConfig::new().with_max_files(1).expect("files"));
    assert_eq!(
        limited
            .detect_directory(&directory, false)
            .expect_err("limit")
            .reason(),
        "too_many_files"
    );
    fs::remove_dir_all(&directory).expect("cleanup");
}

#[test]
fn strips_comments_entities_cdata_and_reads_utf16_be() {
    let english = fixture().paragraphs["en"].clone();
    let french = "Ceci est une phrase française assez longue pour dominer le document. ".repeat(12);
    let html = format!("<!-- {french} --><div>{english} &amp; &#66; &#x41; &nbsp; &unknown; <span");
    assert_eq!(
        LanguageDetector::default()
            .detect(&html)
            .expect("html")
            .outcome(),
        Outcome::Language("en".to_owned())
    );
    let xml = format!("<?xml version=\"1.0\"?><note><![CDATA[{english}]]></note>");
    assert_eq!(
        LanguageDetector::default()
            .detect(&xml)
            .expect("xml")
            .outcome(),
        Outcome::Language("en".to_owned())
    );
    let path = temp_dir().join("be.txt");
    fs::write(&path, utf16(&english, true)).expect("write");
    assert_eq!(
        LanguageDetector::default()
            .detect_file(&path)
            .expect("be")
            .outcome(),
        Outcome::Language("en".to_owned())
    );
    fs::remove_file(&path).expect("cleanup");
    fs::remove_dir(path.parent().expect("parent")).expect("cleanup");
}

#[test]
fn config_getters_keep_the_values_that_were_set() {
    let config = DetectorConfig::new()
        .with_min_share(6000)
        .expect("share")
        .with_min_margin(2000)
        .expect("margin")
        .with_noise_floor(500)
        .expect("floor")
        .with_max_languages(3)
        .with_index_mode(IndexMode::Order)
        .with_share_scale(ShareScale::BasisPoints)
        .with_chunk_chars(200)
        .expect("chunk")
        .with_min_chunk_letters(40)
        .expect("min chunk")
        .with_min_letters(30)
        .expect("letters")
        .with_max_bytes(1000)
        .expect("bytes")
        .with_max_files(10)
        .expect("files")
        .with_only_languages(&["EN", "fr", "fr"])
        .expect("languages");
    assert_eq!(config.min_share(), 6000);
    assert_eq!(config.min_margin(), 2000);
    assert_eq!(config.noise_floor(), 500);
    assert_eq!(config.max_languages(), 3);
    assert_eq!(config.index_mode(), IndexMode::Order);
    assert_eq!(config.share_scale(), ShareScale::BasisPoints);
    assert_eq!(config.chunk_chars(), 200);
    assert_eq!(config.min_chunk_letters(), 40);
    assert_eq!(config.min_letters(), 30);
    assert_eq!(config.max_bytes(), 1000);
    assert_eq!(config.max_files(), 10);
    assert_eq!(
        config.only_languages(),
        Some(["en".to_owned(), "fr".to_owned()].as_slice())
    );
}
