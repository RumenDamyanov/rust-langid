use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use rumenx_langid::{DetectorConfig, LanguageDetector, Outcome, ShareScale};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    paragraphs: std::collections::HashMap<String, String>,
}

fn paragraphs() -> std::collections::HashMap<String, String> {
    let fixture: Fixture =
        serde_json::from_str(include_str!("fixtures/samples.json")).expect("fixtures");
    fixture.paragraphs
}

fn temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("langid-edge-{nanos}"));
    fs::create_dir(&dir).expect("temp dir");
    dir
}

fn half(paragraphs: &std::collections::HashMap<String, String>) -> String {
    format!("{}\n{}", paragraphs["en"], paragraphs["fr"])
}

fn quote(paragraphs: &std::collections::HashMap<String, String>) -> String {
    format!(
        "{} Comme on dit en français, moins on parle, mieux on se porte.",
        paragraphs["en"]
    )
}

fn four(paragraphs: &std::collections::HashMap<String, String>) -> String {
    format!(
        "{}\n{}\n{}\n{}",
        paragraphs["en"], paragraphs["fr"], paragraphs["de"], paragraphs["sv"]
    )
}

fn decomposed_french(text: &str) -> String {
    text.replace('é', "e\u{0301}")
        .replace('è', "e\u{0300}")
        .replace('ê', "e\u{0302}")
        .replace('à', "a\u{0300}")
        .replace('ù', "u\u{0300}")
        .replace('ç', "c\u{0327}")
}

#[test]
fn scores_the_remaining_scripts() {
    let cases = [
        (
            "hi",
            "पुस्तकालय प्रत्येक फ़ाइल को पढ़ता है और पाठ की भाषा का अनुमान लगाता है। एक छोटा उद्धरण परिणाम नहीं बदलता जब शेष दस्तावेज़ स्पष्ट हो।",
        ),
        (
            "bn",
            "গ্রন্থাগার প্রতিটি ফাইল পড়ে এবং পাঠ্যের ভাষা অনুমান করে। একটি ছোট উদ্ধৃতি ফলাফল বদলায় না যখন বাকি নথি স্পষ্ট থাকে।",
        ),
        (
            "th",
            "ห้องสมุดอ่านเนื้อหาของแต่ละไฟล์และประเมินภาษาของข้อความ ข้อความสั้นเป็นภาษาอื่นไม่ควรเปลี่ยนผลลัพธ์เมื่อเอกสารที่เหลือชัดเจน",
        ),
        (
            "ka",
            "ბიბლიოთეკა კითხულობს ყველა ფაილის შინაარსს და აფასებს ტექსტის ენას. მოკლე ციტატა არ უნდა ცვლიდეს შედეგს, როცა დანარჩენი ტექსტი ნათელია.",
        ),
        (
            "hy",
            "Գրադարանը կարդում է յուրաքանչյուր ֆայլի բովանդակությունը և գնահատում է տեքստի լեզուն։ Կարճ մեջբերումը չպետք է փոխի արդյունքը, երբ մնացած տեքստը պարզ է։",
        ),
    ];
    let detector = LanguageDetector::default();
    for (code, text) in cases {
        let result = detector.detect(text).expect(code);
        assert!(result.is_decisive(), "{code}");
        assert_eq!(
            result.outcome(),
            Outcome::Language(code.to_owned()),
            "{code}"
        );
    }
}

#[test]
fn keeps_english_when_a_few_kana_are_mixed_in() {
    let text = format!("{} あいう", paragraphs()["en"]);
    let result = LanguageDetector::default().detect(&text).expect("kana");
    assert_eq!(result.outcome(), Outcome::Language("en".to_owned()));
}

#[test]
fn rejects_a_repeating_pattern_with_too_few_trigrams() {
    let detector =
        LanguageDetector::new(DetectorConfig::new().with_min_letters(1).expect("letters"));
    assert_eq!(
        detector.detect("abcdefg").expect_err("short").reason(),
        "no_classifiable_text"
    );
    assert_eq!(
        LanguageDetector::default()
            .detect(&"a\u{0431}".repeat(40))
            .expect_err("repeat")
            .reason(),
        "no_classifiable_text"
    );
}

#[test]
fn strips_the_remaining_markup_shapes() {
    let english = paragraphs()["en"].clone();
    let detector = LanguageDetector::default();
    let samples = [
        format!("<html></ div><p>{english}</p></html>"),
        format!("{english}<script>secret</script"),
        format!("{english}<script>secret"),
        format!("{english}<?xml version=\"1.0\"?><![CDATA[unclosed"),
        format!(
            "<p>{english} &#x7F; &#xA0; &#1; &#65; &gt; &quot; &apos; &; &#; &#x; &#xZZ; &#12a; &#xD800; &#x110000; &{}</p>",
            "a".repeat(40)
        ),
    ];
    for sample in samples {
        assert_eq!(
            detector.detect(&sample).expect("markup").outcome(),
            Outcome::Language("en".to_owned())
        );
    }
}

#[test]
fn reports_unreadable_files_and_directories() {
    let root = temp_dir();
    let file = root.join("secret.txt");
    fs::write(&file, &paragraphs()["en"]).expect("write");
    let mut perms = fs::metadata(&file).expect("meta").permissions();
    perms.set_readonly(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        perms.set_mode(0o0);
    }
    fs::set_permissions(&file, perms).expect("chmod");
    assert_eq!(
        LanguageDetector::default()
            .detect_file(&file)
            .expect_err("file")
            .reason(),
        "unreadable"
    );

    let child = root.join("child");
    fs::create_dir(&child).expect("child");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut child_perms = fs::metadata(&child).expect("meta").permissions();
        child_perms.set_mode(0o0);
        fs::set_permissions(&child, child_perms).expect("chmod");
        assert_eq!(
            LanguageDetector::default()
                .detect_directory(&root, true)
                .expect_err("dir")
                .reason(),
            "unreadable"
        );
        let mut restore = fs::metadata(&child).expect("meta").permissions();
        restore.set_mode(0o755);
        fs::set_permissions(&child, restore).expect("restore");
    }
    let mut restore = fs::metadata(&file).expect("meta").permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        restore.set_mode(0o644);
    }
    fs::set_permissions(&file, restore).expect("restore");
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn rejects_a_nul_path_and_a_fifo() {
    assert_eq!(
        LanguageDetector::default()
            .detect_file(PathBuf::from("bad\0path"))
            .expect_err("nul")
            .reason(),
        "invalid_path"
    );
    #[cfg(unix)]
    {
        let fifo = temp_dir().join("pipe");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .expect("mkfifo")
                .success()
        );
        assert_eq!(
            LanguageDetector::default()
                .detect_file(&fifo)
                .expect_err("fifo")
                .reason(),
            "unreadable"
        );
        fs::remove_dir_all(fifo.parent().expect("parent")).expect("cleanup");
    }
}

#[test]
fn rejects_empty_blank_and_punctuation_only_text() {
    let detector = LanguageDetector::default();
    for text in ["", "   ", "\n\t", "12345 !!!", "---"] {
        assert_eq!(
            detector.detect(text).expect_err(text).reason(),
            "text_too_short"
        );
    }
}

#[test]
fn reads_uppercase_text_and_a_less_than_sign_as_english() {
    let english = paragraphs()["en"].to_uppercase();
    let detector = LanguageDetector::default();
    let upper = detector.detect(&english).expect("upper");
    assert_eq!(upper.outcome(), Outcome::Language("en".to_owned()));
    assert_eq!(upper.language().expect("language").share(), 100);

    let marked = detector
        .detect(
            "The library reads a < b and estimates which language this paragraph is written in. \
             A short mark like a < b is not markup. This paragraph talks about files, directories, and configuration.",
        )
        .expect("marked");
    assert_eq!(marked.outcome(), Outcome::Language("en".to_owned()));

    let company = detector
        .detect(
            "The library reads AT&T reports and estimates which language this paragraph is written in. \
             The ampersand stays in the sentence. This paragraph talks about files, directories, and configuration.",
        )
        .expect("company");
    assert_eq!(company.outcome(), Outcome::Language("en".to_owned()));
}

#[test]
fn shares_sum_to_the_selected_scale() {
    let paragraphs = paragraphs();
    let samples = [
        paragraphs["en"].clone(),
        half(&paragraphs),
        quote(&paragraphs),
        four(&paragraphs),
    ];
    let percent = LanguageDetector::default();
    let basis =
        LanguageDetector::new(DetectorConfig::new().with_share_scale(ShareScale::BasisPoints));
    for sample in samples {
        let percent_sum: u32 = percent
            .detect(&sample)
            .expect("percent")
            .languages()
            .iter()
            .map(|language| language.share())
            .sum();
        let basis_sum: u32 = basis
            .detect(&sample)
            .expect("basis")
            .languages()
            .iter()
            .map(|language| language.share())
            .sum();
        assert_eq!(percent_sum, 100);
        assert_eq!(basis_sum, 10_000);
    }
}

#[test]
fn keeps_a_four_language_text_inconclusive() {
    let result = LanguageDetector::default()
        .detect(&four(&paragraphs()))
        .expect("four");
    assert!(!result.is_decisive());
    assert!(result.language().is_none());
    assert_eq!(result.languages().len(), 5);
    assert!(matches!(result.outcome(), Outcome::Distribution(_)));
}

#[test]
fn identifies_one_script_after_case_folding_and_normalization() {
    let paragraphs = paragraphs();
    let cases = [
        ("bg", paragraphs["bg"].to_uppercase()),
        ("fr", decomposed_french(&paragraphs["fr"])),
        ("el", "Η βιβλιοθήκη διαβάζει κάθε αρχείο και εκτιμά τη γλώσσα του κειμένου. Ένα σύντομο απόσπασμα σε άλλη γλώσσα δεν αλλάζει το αποτέλεσμα όταν το υπόλοιπο κείμενο είναι σαφές. Αυτή η παράγραφος μιλά για αρχεία και φακέλους και για τη ρύθμιση που επιστρέφει πολλές γλώσσες.".to_owned()),
        ("zh", "这个库会读取每个文件的内容，并判断正文主要使用哪一种语言。短短的外语引文不应该改变结果，只要其余的文字保持一致。这一段讨论文件、目录，以及在比例太接近时返回多种语言的设置。".to_owned()),
        ("ja", "このライブラリは各ファイルの内容を読み、文章がどの言語で書かれているかを推定します。短い引用が別の言語でも、残りの文書が一貫していれば結果は変わりません。この段落はファイルとディレクトリについて説明しています。".to_owned()),
        ("ar", "تقرأ المكتبة محتوى كل ملف وتقدّر اللغة التي كُتب بها النص. لا ينبغي لاقتباس قصير بلغة أخرى أن يغيّر النتيجة عندما تكون بقية الوثيقة واضحة. تتحدث هذه الفقرة عن الملفات والمجلدات وعن الإعداد الذي يعيد عدة لغات.".to_owned()),
        ("he", "הספרייה קוראת את התוכן של כל קובץ ומעריכה באיזו שפה נכתב הטקסט. ציטוט קצר בשפה אחרת לא אמור לשנות את התוצאה כששאר המסמך עקבי. הפסקה הזו עוסקת בקבצים ובתיקיות ובהגדרה שמחזירה כמה שפות.".to_owned()),
        ("ko", "이 라이브러리는 각 파일의 내용을 읽고 본문이 어떤 언어로 쓰였는지 추정합니다. 짧은 외국어 인용이 있어도 나머지 문서가 일관되면 결과는 바뀌지 않습니다. 이 문단은 파일과 디렉터리와 설정에 대해 설명합니다.".to_owned()),
    ];
    let detector = LanguageDetector::default();
    for (code, text) in cases {
        let result = detector.detect(&text).expect(code);
        assert!(result.is_decisive(), "{code}");
        assert_eq!(
            result.outcome(),
            Outcome::Language(code.to_owned()),
            "{code}"
        );
        assert!(result.language().expect(code).share() > 50, "{code}");
    }
}

#[test]
fn does_not_call_a_repeated_word_without_spaces_a_single_language() {
    let result = LanguageDetector::default()
        .detect(&"language".repeat(80))
        .expect("word");
    assert!(!result.is_decisive());
    assert_eq!(result.share_of("id"), 50);
    assert_eq!(result.share_of("ms"), 50);
}

#[test]
fn follows_the_share_and_margin_thresholds_exactly() {
    let paragraphs = paragraphs();
    let loose = LanguageDetector::new(
        DetectorConfig::new()
            .with_min_share(0)
            .expect("share")
            .with_min_margin(0)
            .expect("margin"),
    );
    let strict =
        LanguageDetector::new(DetectorConfig::new().with_min_share(10_000).expect("share"));
    let floor = LanguageDetector::new(
        DetectorConfig::new()
            .with_noise_floor(10_000)
            .expect("floor")
            .with_share_scale(ShareScale::BasisPoints),
    );
    let forced = LanguageDetector::new(
        DetectorConfig::new()
            .with_only_languages(&["de"])
            .expect("codes"),
    );
    let short = LanguageDetector::new(
        DetectorConfig::new()
            .with_min_letters(200)
            .expect("letters"),
    );

    let loose_result = loose.detect(&half(&paragraphs)).expect("loose");
    assert!(loose_result.is_decisive());
    assert_eq!(loose_result.outcome(), Outcome::Language("en".to_owned()));

    let strict_result = strict.detect(&quote(&paragraphs)).expect("strict");
    assert!(!strict_result.is_decisive());
    assert_eq!(strict_result.share_of("en"), 75);
    assert_eq!(strict_result.share_of("fr"), 25);

    let floor_result = floor.detect(&half(&paragraphs)).expect("floor");
    assert_eq!(floor_result.outcome(), Outcome::Language("en".to_owned()));
    assert_eq!(floor_result.share_of("fr"), 0);

    assert_eq!(
        forced.detect(&paragraphs["en"]).expect("forced").outcome(),
        Outcome::Language("de".to_owned())
    );
    assert_eq!(
        short
            .detect("The library reads each file and estimates the language today.")
            .expect_err("short")
            .reason(),
        "text_too_short"
    );
}

#[test]
fn drops_text_hidden_in_scripts_styles_and_an_unclosed_comment() {
    let english = &paragraphs()["en"];
    let french = "Ceci est une phrase française assez longue pour dominer le document. ".repeat(12);
    let html = format!(
        "<HTML><HEAD><SCRIPT type=\"text/javascript\">{french}</SCRIPT><STYLE>{french}</STYLE><NOSCRIPT>{french}</NOSCRIPT></HEAD><BODY><p>{english}</p><!-- {french}"
    );
    let result = LanguageDetector::default().detect(&html).expect("html");
    assert_eq!(result.outcome(), Outcome::Language("en".to_owned()));
    assert_eq!(result.share_of("fr"), 0);
}

#[test]
fn rejects_binary_strings_before_scoring_them() {
    let english = &paragraphs()["en"];
    let detector = LanguageDetector::default();
    for text in [
        format!("%PDF-1.7 {english}"),
        format!("{english}\0{english}"),
    ] {
        assert_eq!(
            detector.detect(&text).expect_err("binary").reason(),
            "binary_document"
        );
    }
}

#[test]
fn keeps_path_order_and_accepts_an_empty_list() {
    let directory = temp_dir();
    let english = directory.join("Note.TXT");
    fs::write(&english, &paragraphs()["en"]).expect("write");
    let missing = directory.join("missing.txt");
    let batch = LanguageDetector::default().detect_paths(&[missing.clone(), english.clone()]);

    assert_eq!(batch.files().len(), 2);
    assert_eq!(batch.files()[0].path(), missing.as_path());
    assert_eq!(
        batch.files()[0].error().expect("missing").reason(),
        "file_not_found"
    );
    assert_eq!(
        batch.files()[1].detection().expect("text").outcome(),
        Outcome::Language("en".to_owned())
    );
    assert!(
        LanguageDetector::default()
            .detect_paths(&[] as &[PathBuf])
            .files()
            .is_empty()
    );

    fs::remove_dir_all(directory).expect("cleanup");
}

#[test]
fn reports_an_empty_directory_and_a_missing_directory() {
    let directory = temp_dir();
    let detector = LanguageDetector::default();
    assert!(
        detector
            .detect_directory(&directory, true)
            .expect("empty")
            .files()
            .is_empty()
    );
    assert_eq!(
        detector
            .detect_directory(directory.join("absent"), true)
            .expect_err("missing")
            .reason(),
        "file_not_found"
    );
    fs::remove_dir_all(directory).expect("cleanup");
}

#[test]
fn does_not_follow_a_directory_symlink_and_counts_skipped_files_toward_the_limit() {
    let root = temp_dir();
    let inside = root.join("inside");
    let outside = root.join("outside");
    fs::create_dir(&inside).expect("inside");
    fs::create_dir(&outside).expect("outside");
    fs::write(inside.join("note.txt"), &paragraphs()["en"]).expect("write");
    fs::write(inside.join("photo.png"), "png").expect("write");
    fs::write(inside.join(".hidden.txt"), &paragraphs()["fr"]).expect("write");
    fs::write(inside.join("brief.docx"), "PK").expect("write");
    fs::write(outside.join("secret.txt"), &paragraphs()["de"]).expect("write");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, inside.join("linked")).expect("link");

    let batch = LanguageDetector::default()
        .detect_directory(&inside, true)
        .expect("directory");
    let names: Vec<String> = batch
        .files()
        .iter()
        .map(|file| {
            file.path()
                .file_name()
                .expect("name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert!(names.iter().any(|name| name == "note.txt"));
    assert!(names.iter().any(|name| name == "brief.docx"));
    assert!(names.iter().all(|name| name != "secret.txt"));
    assert!(names.iter().all(|name| name != "photo.png"));
    let docx = batch
        .files()
        .iter()
        .find(|file| file.path().file_name().unwrap() == "brief.docx")
        .expect("docx");
    assert_eq!(docx.error().expect("docx").reason(), "binary_document");

    let limited = LanguageDetector::new(DetectorConfig::new().with_max_files(2).expect("files"));
    assert_eq!(
        limited
            .detect_directory(&inside, false)
            .expect_err("limit")
            .reason(),
        "too_many_files"
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn rejects_a_truncated_utf16_file_and_a_text_file_that_contains_a_nul() {
    let directory = temp_dir();
    let truncated = directory.join("cut.txt");
    let nul = directory.join("nul.txt");
    fs::write(&truncated, [0xFF, 0xFE, 0x00]).expect("write");
    fs::write(&nul, format!("{}\0", paragraphs()["en"])).expect("write");
    let detector = LanguageDetector::default();

    assert_eq!(
        detector.detect_file(&truncated).expect_err("cut").reason(),
        "invalid_encoding"
    );
    assert_eq!(
        detector.detect_file(&nul).expect_err("nul").reason(),
        "binary_document"
    );
    fs::remove_dir_all(directory).expect("cleanup");
}
