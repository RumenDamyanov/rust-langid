use std::fs;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;

use crate::error::Error;

const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "html", "htm", "xhtml", "xml", "csv", "json", "rst", "log", "text",
];
const BINARY_EXTENSIONS: &[&str] = &[
    "pdf", "doc", "docx", "rtf", "odt", "ppt", "pptx", "xls", "xlsx",
];
const MARKUP_NEEDLES: &[&[u8]] = &[
    b"<html",
    b"<body",
    b"<head",
    b"<div",
    b"<p>",
    b"<p ",
    b"<br",
    b"<span",
    b"</p",
    b"</div",
    b"<!doctype",
    b"<?xml",
    b"<script",
    b"<style",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExtensionKind {
    Text,
    Binary,
    Skip,
}

pub(crate) fn read_file(path: &Path, max_bytes: u64) -> Result<String, Error> {
    validate_path(path)?;
    let meta = fs::metadata(path).map_err(|_| missing_or_unreadable(path))?;
    if meta.is_dir() {
        return Err(Error::NotAFile {
            path: path.display().to_string(),
        });
    }
    if !meta.is_file() {
        return Err(Error::Unreadable {
            path: path.display().to_string(),
        });
    }
    if meta.len() > max_bytes {
        return Err(Error::FileTooLarge {
            path: path.display().to_string(),
            bytes: meta.len(),
            maximum: max_bytes,
        });
    }
    let bytes = fs::read(path).map_err(|_| Error::Unreadable {
        path: path.display().to_string(),
    })?;
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    prepare_string(&decode(&bytes)?, Some(extension.as_str()))
}

pub(crate) fn prepare_string(text: &str, extension: Option<&str>) -> Result<String, Error> {
    if text.starts_with("%PDF") || text.contains('\0') {
        return Err(Error::BinaryDocument);
    }
    if looks_like_markup(text, extension) {
        return Ok(strip_markup(text));
    }
    Ok(text.to_owned())
}

pub(crate) fn collect(
    directory: &Path,
    recursive: bool,
    max_files: usize,
) -> Result<Vec<PathBuf>, Error> {
    validate_path(directory)?;
    if !directory.exists() {
        return Err(Error::FileNotFound {
            path: directory.display().to_string(),
        });
    }
    if !directory.is_dir() {
        return Err(Error::NotADirectory {
            path: directory.display().to_string(),
        });
    }
    let mut paths = Vec::new();
    walk(directory, recursive, &mut paths)?;
    paths.sort();
    if paths.len() > max_files {
        return Err(Error::TooManyFiles(max_files));
    }
    Ok(paths)
}

pub(crate) fn extension_kind(path: &Path) -> ExtensionKind {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    if name.starts_with('.') {
        return ExtensionKind::Skip;
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if BINARY_EXTENSIONS.contains(&extension.as_str()) {
        return ExtensionKind::Binary;
    }
    if TEXT_EXTENSIONS.contains(&extension.as_str()) {
        return ExtensionKind::Text;
    }
    ExtensionKind::Skip
}

fn walk(directory: &Path, recursive: bool, paths: &mut Vec<PathBuf>) -> Result<(), Error> {
    let entries = fs::read_dir(directory).map_err(|_| Error::Unreadable {
        path: directory.display().to_string(),
    })?;
    for entry in entries {
        let entry = entry.map_err(|_| Error::Unreadable {
            path: directory.display().to_string(),
        })?;
        let file_type = entry.file_type().map_err(|_| Error::Unreadable {
            path: directory.display().to_string(),
        })?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if recursive {
                walk(&entry.path(), true, paths)?;
            }
            continue;
        }
        if file_type.is_file() {
            paths.push(entry.path());
        }
    }
    Ok(())
}

fn validate_path(path: &Path) -> Result<(), Error> {
    if path.as_os_str().is_empty() {
        return Err(Error::InvalidPath);
    }
    #[cfg(unix)]
    if path.as_os_str().as_bytes().contains(&0) {
        return Err(Error::InvalidPath);
    }
    Ok(())
}

fn missing_or_unreadable(path: &Path) -> Error {
    if path.exists() {
        Error::Unreadable {
            path: path.display().to_string(),
        }
    } else {
        Error::FileNotFound {
            path: path.display().to_string(),
        }
    }
}

fn decode(bytes: &[u8]) -> Result<String, Error> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return decode_utf8(&bytes[3..]);
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16(&bytes[2..], false);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16(&bytes[2..], true);
    }
    if bytes.starts_with(b"%PDF") || bytes.contains(&0) {
        return Err(Error::BinaryDocument);
    }
    decode_utf8(bytes)
}

fn decode_utf8(bytes: &[u8]) -> Result<String, Error> {
    String::from_utf8(bytes.to_vec()).map_err(|_| Error::InvalidEncoding)
}

fn decode_utf16(bytes: &[u8], big_endian: bool) -> Result<String, Error> {
    if bytes.len() % 2 != 0 {
        return Err(Error::InvalidEncoding);
    }
    let units = bytes
        .chunks_exact(2)
        .map(|pair| {
            if big_endian {
                u16::from_be_bytes([pair[0], pair[1]])
            } else {
                u16::from_le_bytes([pair[0], pair[1]])
            }
        })
        .collect::<Vec<_>>();
    String::from_utf16(&units).map_err(|_| Error::InvalidEncoding)
}

fn looks_like_markup(text: &str, extension: Option<&str>) -> bool {
    if matches!(extension, Some("html" | "htm" | "xhtml" | "xml")) {
        return true;
    }
    let bytes = text.as_bytes();
    let limit = bytes.len().min(20_000);
    for index in 0..limit {
        if bytes[index] != b'<' {
            continue;
        }
        for needle in MARKUP_NEEDLES {
            if starts_with_ignore_case(bytes, index, needle) {
                return true;
            }
        }
    }
    false
}

fn strip_markup(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'<' {
            if starts_with_ignore_case(bytes, index, b"<!--") {
                match find_slice(bytes, index, b"-->") {
                    Some(end) => {
                        index = end + 3;
                        out.push(b' ');
                        continue;
                    }
                    None => break,
                }
            }
            if starts_with_ignore_case(bytes, index, b"<![CDATA[") {
                match find_slice(bytes, index, b"]]>") {
                    Some(end) => {
                        out.extend_from_slice(&bytes[index + 9..end]);
                        index = end + 3;
                        continue;
                    }
                    None => break,
                }
            }
            let Some(end) = find_byte(bytes, index, b'>') else {
                out.extend_from_slice(&bytes[index..]);
                break;
            };
            let name = tag_name(&bytes[index + 1..end]);
            if name == "script" || name == "style" || name == "noscript" {
                index = find_closing(bytes, end + 1, &name).unwrap_or(bytes.len());
                out.push(b' ');
                continue;
            }
            out.push(b' ');
            index = end + 1;
            continue;
        }
        if bytes[index] == b'&' {
            if let Some((replacement, next)) = try_entity(bytes, index) {
                out.extend_from_slice(&replacement);
                index = next;
                continue;
            }
            out.push(b'&');
            index += 1;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(out)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

fn tag_name(body: &[u8]) -> String {
    let mut index = 0;
    if body.first() == Some(&b'/') {
        index = 1;
    }
    while index < body.len() && matches!(body[index], b' ' | b'\n' | b'\r' | b'\t') {
        index += 1;
    }
    let mut name = String::new();
    while index < body.len() {
        let code = body[index];
        if code.is_ascii_uppercase() {
            name.push((code + 32) as char);
            index += 1;
            continue;
        }
        if code.is_ascii_lowercase() {
            name.push(code as char);
            index += 1;
            continue;
        }
        break;
    }
    name
}

fn find_closing(bytes: &[u8], from: usize, name: &str) -> Option<usize> {
    let needle = format!("</{name}");
    let needle = needle.as_bytes();
    let mut index = from;
    while index < bytes.len() {
        if bytes[index] == b'<' && starts_with_ignore_case(bytes, index, needle) {
            return Some(
                find_byte(bytes, index, b'>')
                    .map(|end| end + 1)
                    .unwrap_or(bytes.len()),
            );
        }
        index += 1;
    }
    None
}

fn try_entity(bytes: &[u8], start: usize) -> Option<(Vec<u8>, usize)> {
    let end = find_byte(bytes, start, b';')?;
    if end - start > 32 {
        return None;
    }
    let body = &bytes[start + 1..end];
    if body.is_empty() {
        return None;
    }
    if body[0] == b'#' {
        let codepoint = numeric_entity(body)?;
        let ch = entity_char(codepoint)?;
        return Some((ch.to_string().into_bytes(), end + 1));
    }
    let named = match body {
        b"amp" => "&",
        b"lt" => "<",
        b"gt" => ">",
        b"quot" => "\"",
        b"apos" => "'",
        b"nbsp" => " ",
        _ => return None,
    };
    Some((named.as_bytes().to_vec(), end + 1))
}

fn numeric_entity(body: &[u8]) -> Option<u32> {
    if body.len() > 1 && (body[1] == b'x' || body[1] == b'X') {
        let digits = std::str::from_utf8(&body[2..]).ok()?;
        if digits.is_empty() || !digits.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return None;
        }
        return u32::from_str_radix(digits, 16).ok();
    }
    let digits = std::str::from_utf8(&body[1..]).ok()?;
    if digits.is_empty() || !digits.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn entity_char(codepoint: u32) -> Option<char> {
    if codepoint > 0x10FFFF || (0xD800..=0xDFFF).contains(&codepoint) {
        return None;
    }
    if codepoint < 32 || codepoint == 0x7F || codepoint == 0xA0 {
        return Some(' ');
    }
    char::from_u32(codepoint)
}

fn starts_with_ignore_case(bytes: &[u8], offset: usize, needle: &[u8]) -> bool {
    if offset + needle.len() > bytes.len() {
        return false;
    }
    for (index, expected) in needle.iter().enumerate() {
        let mut left = bytes[offset + index];
        let mut right = *expected;
        if left.is_ascii_uppercase() {
            left += 32;
        }
        if right.is_ascii_uppercase() {
            right += 32;
        }
        if left != right {
            return false;
        }
    }
    true
}

fn find_byte(bytes: &[u8], from: usize, needle: u8) -> Option<usize> {
    bytes[from..]
        .iter()
        .position(|byte| *byte == needle)
        .map(|pos| from + pos)
}

fn find_slice(bytes: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || from >= bytes.len() {
        return None;
    }
    bytes[from..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|pos| from + pos)
}

#[cfg(test)]
mod coverage_tests {
    use super::find_slice;

    #[test]
    fn an_empty_search_does_not_match() {
        assert!(find_slice(b"abc", 0, b"").is_none());
        assert!(find_slice(b"abc", 3, b"a").is_none());
    }
}
