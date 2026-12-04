use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use crate::config::DetectorConfig;
use crate::error::Error;
use crate::profile::{Profile, model};

const PROFILE_SIZE: usize = 300;
const DISTANCE_CEILING: u64 = 300;
const MIN_TRIGRAMS: usize = 8;
const WINNER_GAP_NUM: u64 = 5;
const WINNER_GAP_DEN: u64 = 100;
const SPLIT_BAND_NUM: u64 = 5;
const SPLIT_BAND_DEN: u64 = 100;

struct Word {
    text: String,
    sentence: bool,
}

pub(crate) struct Analysis {
    pub decisive: bool,
    pub rows: Vec<(String, u64)>,
}

pub(crate) fn analyze(
    text: &str,
    config: &DetectorConfig,
    profiles: &[&Profile],
) -> Result<Analysis, Error> {
    let words = tokenize(text);
    let letters: usize = words.iter().map(|word| word.text.chars().count()).sum();
    if letters < config.min_letters() {
        return Err(Error::TextTooShort {
            letters,
            minimum: config.min_letters(),
        });
    }

    let mut by_script: HashMap<&str, Vec<&Profile>> = HashMap::new();
    for profile in profiles {
        by_script
            .entry(profile.script.as_str())
            .or_default()
            .push(*profile);
    }

    let mut counts: HashMap<String, u64> = HashMap::new();
    for chunk in chunk_words(words, config) {
        let Some(script) = majority_script(&chunk) else {
            continue;
        };
        let Some(candidates_profiles) = by_script.get(script.as_str()) else {
            continue;
        };
        let sample = ranked(&trigram_counts(&chunk));
        if sample.len() < MIN_TRIGRAMS {
            continue;
        }
        let mut candidates: Vec<(u64, &str)> = candidates_profiles
            .iter()
            .map(|profile| (distance(&sample, &profile.ranks), profile.code.as_str()))
            .collect();
        candidates.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(right.1)));
        let chunk_letters: u64 = chunk
            .iter()
            .map(|word| word.text.chars().count() as u64)
            .sum();
        let best_distance = candidates[0].0;
        let best_code = candidates[0].1;
        let sole = candidates.len() == 1
            || (candidates[1].0 - best_distance) * WINNER_GAP_DEN
                >= candidates[1].0 * WINNER_GAP_NUM;
        if sole {
            *counts.entry(best_code.to_owned()).or_insert(0) += chunk_letters;
            continue;
        }
        let band: Vec<(u64, &str)> = candidates
            .iter()
            .copied()
            .filter(|(distance, _)| {
                distance * SPLIT_BAND_DEN <= best_distance * (SPLIT_BAND_DEN + SPLIT_BAND_NUM)
            })
            .collect();
        let weights: Vec<u64> = band
            .iter()
            .map(|(distance, _)| 1_000_000 / (distance + 1))
            .collect();
        let shares = allocate(chunk_letters, &weights);
        for (share, (_distance, code)) in shares.into_iter().zip(band) {
            *counts.entry(code.to_owned()).or_insert(0) += share;
        }
    }

    if counts.values().sum::<u64>() == 0 {
        return Err(Error::NoClassifiableText);
    }
    Ok(decide(&apportion(&counts, 10_000), config))
}

pub(crate) fn apportion(counts: &HashMap<String, u64>, target: u64) -> Vec<(String, u64)> {
    let total: u64 = counts.values().sum();
    if total == 0 {
        return Vec::new();
    }
    let mut rows = Vec::new();
    for (code, count) in counts {
        if *count == 0 {
            continue;
        }
        let exact = count * target;
        rows.push((code.clone(), exact / total, exact % total));
    }
    let shortfall = target - rows.iter().map(|row| row.1).sum::<u64>();
    rows.sort_by(|left, right| right.2.cmp(&left.2).then_with(|| left.0.cmp(&right.0)));
    let mut adjusted = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        let mut points = row.1;
        if (index as u64) < shortfall {
            points += 1;
        }
        adjusted.push((row.0, points, row.2));
    }
    adjusted.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    adjusted.into_iter().map(|row| (row.0, row.1)).collect()
}

fn decide(rows: &[(String, u64)], config: &DetectorConfig) -> Analysis {
    let mut kept: Vec<(String, u64)> = rows
        .iter()
        .filter(|row| row.1 >= u64::from(config.noise_floor()))
        .cloned()
        .collect();
    if kept.is_empty() {
        kept = rows.iter().take(1).cloned().collect();
    }
    let counts: HashMap<String, u64> = kept.into_iter().collect();
    let renormalized = apportion(&counts, 10_000);
    let top = renormalized[0].1;
    let second = renormalized.get(1).map(|row| row.1).unwrap_or(0);
    let decisive =
        top >= u64::from(config.min_share()) && top - second >= u64::from(config.min_margin());
    Analysis {
        decisive,
        rows: renormalized,
    }
}

fn distance(sample: &[String], ranks: &HashMap<String, u32>) -> u64 {
    let mut total = 0u64;
    for (index, trigram) in sample.iter().enumerate() {
        total += match ranks.get(trigram) {
            Some(rank) => (index as i64 - i64::from(*rank)).unsigned_abs(),
            None => DISTANCE_CEILING,
        };
    }
    total
}

fn ranked(counts: &HashMap<String, u64>) -> Vec<String> {
    let mut items: Vec<(&str, u64)> = counts
        .iter()
        .map(|(trigram, count)| (trigram.as_str(), *count))
        .collect();
    items.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(right.0)));
    items
        .into_iter()
        .take(PROFILE_SIZE)
        .map(|(trigram, _)| trigram.to_owned())
        .collect()
}

fn trigram_counts(words: &[Word]) -> HashMap<String, u64> {
    let mut counts = HashMap::new();
    for word in words {
        if word.text.is_empty() {
            continue;
        }
        let mut padded: Vec<char> = Vec::new();
        padded.push('_');
        padded.extend(word.text.chars());
        padded.push('_');
        for window in padded.windows(3) {
            let trigram: String = window.iter().collect();
            *counts.entry(trigram).or_insert(0) += 1;
        }
    }
    counts
}

fn chunk_words(words: Vec<Word>, config: &DetectorConfig) -> Vec<Vec<Word>> {
    let words = split_long_words(words, config.chunk_chars());
    let mut chunks: Vec<Vec<Word>> = Vec::new();
    let mut current: Vec<Word> = Vec::new();
    let mut letters = 0usize;
    for word in words {
        let word_letters = word.text.chars().count();
        let sentence = word.sentence;
        current.push(word);
        letters += word_letters;
        if (sentence && letters >= config.min_chunk_letters()) || letters >= config.chunk_chars() {
            chunks.push(std::mem::take(&mut current));
            letters = 0;
        }
    }
    if !current.is_empty() {
        let extra: usize = current.iter().map(|word| word.text.chars().count()).sum();
        if !chunks.is_empty() && extra < config.min_chunk_letters() {
            chunks.last_mut().expect("chunk").extend(current);
        } else {
            chunks.push(current);
        }
    }
    chunks
}

fn split_long_words(words: Vec<Word>, chunk_chars: usize) -> Vec<Word> {
    let mut pieces = Vec::new();
    for word in words {
        let chars: Vec<char> = word.text.chars().collect();
        if chars.len() <= chunk_chars {
            pieces.push(word);
            continue;
        }
        let mut start = 0;
        while start < chars.len() {
            let end = (start + chunk_chars).min(chars.len());
            let piece: String = chars[start..end].iter().collect();
            start += chunk_chars;
            pieces.push(Word {
                text: piece,
                sentence: word.sentence && start >= chars.len(),
            });
        }
    }
    pieces
}

fn majority_script(words: &[Word]) -> Option<String> {
    let mut counts: HashMap<&str, u64> = HashMap::new();
    for word in words {
        for ch in word.text.chars() {
            let Some(script) = script_of(ch as u32) else {
                continue;
            };
            let key = match script {
                "Hiragana" | "Katakana" => "Kana",
                "Hangul" => "Hangul",
                "Han" => "Han",
                other => other,
            };
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    if counts.is_empty() {
        return None;
    }
    let hangul = counts.get("Hangul").copied().unwrap_or(0);
    let han = counts.get("Han").copied().unwrap_or(0);
    let kana = counts.get("Kana").copied().unwrap_or(0);
    let latin = counts.get("Latin").copied().unwrap_or(0);
    if hangul > 0 && hangul >= han && hangul >= kana {
        return Some("Hangul".to_owned());
    }
    if kana > 0 && kana + han >= latin {
        return Some("Japanese".to_owned());
    }
    if han > 0 && han >= latin && kana == 0 && hangul == 0 {
        return Some("Han".to_owned());
    }
    let mut plain = counts;
    plain.remove("Kana");
    if kana > 0 {
        *plain.entry("Japanese").or_insert(0) += kana;
    }
    let mut items: Vec<(&str, u64)> = plain.into_iter().collect();
    items.sort_by(|left, right| {
        right
            .1
            .cmp(&left.1)
            .then_with(|| priority(left.0).cmp(&priority(right.0)))
    });
    items.first().map(|(script, _)| (*script).to_owned())
}

fn priority(script: &str) -> u8 {
    match script {
        "Latin" => 0,
        "Cyrillic" => 1,
        "Greek" => 2,
        "Arabic" => 3,
        "Hebrew" => 4,
        "Devanagari" => 5,
        "Bengali" => 6,
        "Thai" => 7,
        "Han" => 8,
        "Japanese" => 9,
        "Hangul" => 10,
        "Georgian" => 11,
        "Armenian" => 12,
        _ => 99,
    }
}

fn allocate(total: u64, weights: &[u64]) -> Vec<u64> {
    if total == 0 || weights.is_empty() {
        return vec![0; weights.len()];
    }
    let weight_sum: u64 = weights.iter().sum();
    if weight_sum == 0 {
        return vec![0; weights.len()];
    }
    let mut points = Vec::with_capacity(weights.len());
    let mut raw = Vec::with_capacity(weights.len());
    for weight in weights {
        let exact = total * weight;
        points.push(exact / weight_sum);
        raw.push(exact % weight_sum);
    }
    let shortfall = total - points.iter().sum::<u64>();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|left, right| raw[*right].cmp(&raw[*left]).then_with(|| left.cmp(right)));
    for index in order.into_iter().take(shortfall as usize) {
        points[index] += 1;
    }
    points
}

fn tokenize(text: &str) -> Vec<Word> {
    let folded = fold(text);
    let mut words = Vec::new();
    let mut current = String::new();
    let mut sentence = false;
    for ch in folded.chars() {
        let cp = ch as u32;
        if script_of(cp).is_some() || (!current.is_empty() && is_mark(cp)) {
            current.push(ch);
            continue;
        }
        if !current.is_empty() {
            if is_sentence_end(ch) {
                sentence = true;
            }
            words.push(Word {
                text: std::mem::take(&mut current),
                sentence,
            });
            sentence = false;
            continue;
        }
        sentence = is_sentence_end(ch);
    }
    if !current.is_empty() {
        words.push(Word {
            text: current,
            sentence,
        });
    }
    words
}

fn fold(text: &str) -> String {
    let casefold = &model().casefold;
    text.nfc()
        .map(|ch| {
            let mapped = casefold.get(&(ch as u32)).copied().unwrap_or(ch as u32);
            char::from_u32(mapped).unwrap_or(ch)
        })
        .collect()
}

fn is_sentence_end(ch: char) -> bool {
    matches!(ch, '.' | '!' | '?' | '。' | '！' | '？' | '…')
}

fn is_mark(cp: u32) -> bool {
    (0x0300..=0x036F).contains(&cp)
        || (0x1AB0..=0x1AFF).contains(&cp)
        || (0x1DC0..=0x1DFF).contains(&cp)
        || (0x20D0..=0x20FF).contains(&cp)
        || (0xFE20..=0xFE2F).contains(&cp)
}

fn script_of(cp: u32) -> Option<&'static str> {
    if (0x0041..=0x005A).contains(&cp)
        || (0x0061..=0x007A).contains(&cp)
        || (0x00C0..=0x00D6).contains(&cp)
        || (0x00D8..=0x00F6).contains(&cp)
        || (0x00F8..=0x024F).contains(&cp)
        || (0x1E00..=0x1EFF).contains(&cp)
        || (0x2C60..=0x2C7F).contains(&cp)
        || (0xA720..=0xA7FF).contains(&cp)
        || (0xAB30..=0xAB6F).contains(&cp)
    {
        return Some("Latin");
    }
    if (0x0400..=0x04FF).contains(&cp)
        || (0x0500..=0x052F).contains(&cp)
        || (0x2DE0..=0x2DFF).contains(&cp)
        || (0xA640..=0xA69F).contains(&cp)
    {
        return Some("Cyrillic");
    }
    if (0x0370..=0x03FF).contains(&cp) || (0x1F00..=0x1FFF).contains(&cp) {
        return Some("Greek");
    }
    if (0x0600..=0x06FF).contains(&cp)
        || (0x0750..=0x077F).contains(&cp)
        || (0x08A0..=0x08FF).contains(&cp)
        || (0xFB50..=0xFDFF).contains(&cp)
        || (0xFE70..=0xFEFF).contains(&cp)
    {
        return Some("Arabic");
    }
    if (0x0590..=0x05FF).contains(&cp) {
        return Some("Hebrew");
    }
    if (0x0900..=0x097F).contains(&cp) || (0xA8E0..=0xA8FF).contains(&cp) {
        return Some("Devanagari");
    }
    if (0x0980..=0x09FF).contains(&cp) {
        return Some("Bengali");
    }
    if (0x0E00..=0x0E7F).contains(&cp) {
        return Some("Thai");
    }
    if (0x1100..=0x11FF).contains(&cp)
        || (0x3130..=0x318F).contains(&cp)
        || (0xA960..=0xA97F).contains(&cp)
        || (0xAC00..=0xD7AF).contains(&cp)
        || (0xD7B0..=0xD7FF).contains(&cp)
    {
        return Some("Hangul");
    }
    if (0x3040..=0x309F).contains(&cp) {
        return Some("Hiragana");
    }
    if (0x30A0..=0x30FF).contains(&cp) || (0x31F0..=0x31FF).contains(&cp) {
        return Some("Katakana");
    }
    if (0x3400..=0x4DBF).contains(&cp)
        || (0x4E00..=0x9FFF).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
    {
        return Some("Han");
    }
    if (0x10A0..=0x10FF).contains(&cp) || (0x2D00..=0x2D2F).contains(&cp) {
        return Some("Georgian");
    }
    if (0x0530..=0x058F).contains(&cp) {
        return Some("Armenian");
    }
    None
}

#[cfg(test)]
mod coverage_tests {
    use super::{Word, allocate, apportion, majority_script, priority, trigram_counts};
    use std::collections::HashMap;

    #[test]
    fn apportion_skips_an_empty_tally_and_a_zero_count() {
        assert!(apportion(&HashMap::new(), 100).is_empty());
        let mut counts = HashMap::new();
        counts.insert("en".to_owned(), 0);
        counts.insert("fr".to_owned(), 4);
        assert_eq!(apportion(&counts, 100), vec![("fr".to_owned(), 100)]);
    }

    #[test]
    fn guards_around_empty_words_marks_and_zero_weights() {
        assert!(
            trigram_counts(&[Word {
                text: String::new(),
                sentence: false,
            }])
            .is_empty()
        );
        assert!(
            majority_script(&[Word {
                text: "\u{0301}".to_owned(),
                sentence: false,
            }])
            .is_none()
        );
        assert_eq!(allocate(0, &[1]), vec![0]);
        assert!(allocate(5, &[]).is_empty());
        assert_eq!(allocate(5, &[0]), vec![0]);
    }

    #[test]
    fn every_script_has_a_priority() {
        for script in [
            "Latin",
            "Cyrillic",
            "Greek",
            "Arabic",
            "Hebrew",
            "Devanagari",
            "Bengali",
            "Thai",
            "Han",
            "Japanese",
            "Hangul",
            "Georgian",
            "Armenian",
            "Other",
        ] {
            let _rank = priority(script);
        }
        assert_eq!(priority("Other"), 99);
        assert_eq!(priority("Latin"), 0);
    }
}
