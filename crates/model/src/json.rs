//! One bounded reader for every JSON document the program opens.
//!
//! A document arrives from somebody else's tool, so it is untrusted: a depth
//! cap keeps a deeply nested value from becoming a flood of recursive
//! deserialiser errors, and a size cap keeps a large file from being read into
//! memory at all. Both are checked before `serde_json` sees the bytes. A
//! deserialisation error names the key or index it happened under, so a
//! wrong-typed field is found without guessing from a column number.
//!
//! The caps are far above a real document. The largest file this program
//! writes is a saved profile or library book of a few kilobytes; a megabyte is
//! two orders of magnitude above that, and a real document nests at most a
//! handful of levels (document, board, layer, object). Sixty-four levels leave
//! room for a future wrapper without allowing a pathological one.

use serde::de::DeserializeOwned;
use std::path::Path;
use thiserror::Error;

/// Largest document accepted, in bytes.
pub const MAX_BYTES: usize = 1024 * 1024;

/// Deepest `{`/`[` nesting accepted outside string literals.
pub const MAX_DEPTH: usize = 64;

/// Why a document was refused before or during parsing.
#[derive(Debug, Error)]
pub enum JsonError {
    /// The document is above [`MAX_BYTES`].
    #[error("the document is {bytes} bytes, over the {limit}-byte limit")]
    TooLarge {
        /// Size of the document.
        bytes: usize,
        /// Cap that it broke.
        limit: usize,
    },
    /// The document nests deeper than [`MAX_DEPTH`].
    #[error("the document nests deeper than the {limit}-level limit")]
    TooDeep {
        /// Cap that it broke.
        limit: usize,
    },
    /// The file could not be opened or read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// Path involved.
        path: String,
        /// Underlying error.
        source: std::io::Error,
    },
    /// `serde_json` refused the document.
    #[error("invalid JSON: {0}")]
    Parse(String),
}

/// Reads and parses a whole JSON file, refusing it before the read when the
/// file on disk is above [`MAX_BYTES`].
///
/// # Errors
///
/// Returns [`JsonError`] for a missing file, a file over the size cap, a
/// document over the depth cap or malformed JSON.
pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T, JsonError> {
    let text = read_text(path)?;
    from_str(&text)
}

/// Reads a whole JSON file as text, refusing it by its metadata size before
/// allocating the contents.
///
/// # Errors
///
/// Returns [`JsonError::TooLarge`] for a file above [`MAX_BYTES`],
/// [`JsonError::Read`] when it cannot be opened or is not UTF-8, and
/// [`JsonError::TooDeep`] when it nests past [`MAX_DEPTH`].
pub fn read_text(path: &Path) -> Result<String, JsonError> {
    let meta = std::fs::metadata(path).map_err(|source| JsonError::Read {
        path: path.display().to_string(),
        source,
    })?;
    let bytes = usize::try_from(meta.len()).unwrap_or(usize::MAX);
    if bytes > MAX_BYTES {
        return Err(JsonError::TooLarge {
            bytes,
            limit: MAX_BYTES,
        });
    }
    let text = std::fs::read_to_string(path).map_err(|source| JsonError::Read {
        path: path.display().to_string(),
        source,
    })?;
    // A file can grow between the metadata call and the read.
    check_bytes(text.len())?;
    check_depth(text.as_bytes())?;
    Ok(text)
}

/// Parses a document after checking its size and nesting.
///
/// # Errors
///
/// Returns [`JsonError::TooLarge`], [`JsonError::TooDeep`] or
/// [`JsonError::Parse`].
pub fn from_str<T: DeserializeOwned>(text: &str) -> Result<T, JsonError> {
    check_bytes(text.len())?;
    check_depth(text.as_bytes())?;
    serde_json::from_str(text).map_err(|error| JsonError::Parse(at_key(text, &error)))
}

/// Parses a document after checking its size and nesting.
///
/// # Errors
///
/// Returns [`JsonError::TooLarge`], [`JsonError::TooDeep`] or
/// [`JsonError::Parse`].
pub fn from_slice<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, JsonError> {
    check_bytes(bytes.len())?;
    check_depth(bytes)?;
    serde_json::from_slice(bytes).map_err(|error| {
        let text = std::str::from_utf8(bytes).ok();
        JsonError::Parse(text.map_or_else(|| error.to_string(), |text| at_key(text, &error)))
    })
}

/// Deserialises one value, naming the key or index when its type is wrong.
///
/// # Errors
///
/// Returns the same [`JsonError`] variants as [`from_str`].
pub fn from_value<T: DeserializeOwned>(value: &serde_json::Value) -> Result<T, JsonError> {
    if let Ok(parsed) = serde_json::from_value(value.clone()) {
        return Ok(parsed);
    }
    let text = match serde_json::to_string(value) {
        Ok(text) => text,
        Err(error) => return Err(JsonError::Parse(error.to_string())),
    };
    from_str(&text)
}

/// Formats a `serde_json` error with the key path it happened under.
fn at_key(text: &str, error: &serde_json::Error) -> String {
    match key_path(text, error.line(), error.column()) {
        Some(path) => format!("{path}: {error}"),
        None => error.to_string(),
    }
}

/// The dotted key and index path of the value at a line and column.
///
/// The scanner is deliberately lenient: it only needs to track containers,
/// keys and array indices up to the error, and a document with a syntax error
/// returns `None` instead of guessing a path.
fn key_path(text: &str, line: usize, column: usize) -> Option<String> {
    let start = byte_offset(text, line, column)?;
    let bytes = text.as_bytes();
    let mut frames: Vec<Frame> = Vec::new();
    let mut i = 0;
    while i <= start && i < bytes.len() {
        match bytes[i] {
            b' ' | b'\n' | b'\r' | b'\t' => i += 1,
            b'{' => {
                frames.push(Frame::Object {
                    key: None,
                    expect_key: true,
                });
                i += 1;
            }
            b'}' | b']' => {
                frames.pop();
                i += 1;
            }
            b'[' => {
                frames.push(Frame::Array { index: 0 });
                i += 1;
            }
            b':' => i += 1,
            b',' => {
                match frames.last_mut() {
                    Some(Frame::Object { expect_key, .. }) => *expect_key = true,
                    Some(Frame::Array { index }) => *index += 1,
                    None => {}
                }
                i += 1;
            }
            b'"' => {
                let (string, next) = read_string(bytes, i)?;
                if let Some(Frame::Object { key, expect_key }) = frames.last_mut()
                    && *expect_key
                {
                    *key = Some(string);
                    *expect_key = false;
                }
                i = next;
            }
            b'-' | b'0'..=b'9' | b't' | b'f' | b'n' => {
                let mut end = i + 1;
                while end < bytes.len()
                    && !matches!(
                        bytes[end],
                        b' ' | b'\n' | b'\r' | b'\t' | b',' | b'}' | b']'
                    )
                {
                    end += 1;
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    let mut path = String::new();
    for frame in &frames {
        match frame {
            Frame::Object { key: Some(key), .. } => {
                if !path.is_empty() {
                    path.push('.');
                }
                path.push_str(key);
            }
            Frame::Array { index } => path.push_str(&format!("[{index}]")),
            Frame::Object { key: None, .. } => {}
        }
    }
    (!path.is_empty()).then_some(path)
}

enum Frame {
    Object {
        key: Option<String>,
        expect_key: bool,
    },
    Array {
        index: usize,
    },
}

/// A JSON string starting at the opening quote, and the byte after its close.
fn read_string(bytes: &[u8], start: usize) -> Option<(String, usize)> {
    let mut out = Vec::new();
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some((String::from_utf8_lossy(&out).into_owned(), i + 1)),
            b'\\' if i + 1 < bytes.len() => {
                // The path only needs the key's readable text; escapes become
                // their escaped character rather than a full Unicode decode.
                out.push(bytes[i + 1]);
                i += 2;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    None
}

/// The byte position of a 1-based line and column reported by `serde_json`.
fn byte_offset(text: &str, line: usize, column: usize) -> Option<usize> {
    if line == 0 || column == 0 {
        return None;
    }
    let mut start = 0;
    for _ in 1..line {
        let newline = text[start..].find('\n')?;
        start += newline + 1;
    }
    let line_len = text[start..].find('\n').unwrap_or(text.len() - start);
    let column = (column - 1).min(line_len);
    let offset = start + column;
    // Columns count bytes in the ASCII keys and values this program writes; a
    // multi-byte character before the error may put the offset inside it, so
    // step back to a character boundary.
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    Some(offset)
}

fn check_bytes(bytes: usize) -> Result<(), JsonError> {
    if bytes > MAX_BYTES {
        Err(JsonError::TooLarge {
            bytes,
            limit: MAX_BYTES,
        })
    } else {
        Ok(())
    }
}

/// Counts `{` and `[` outside string literals, stopping at the first level
/// over the cap. Iterative on purpose: the check must not recurse on the input
/// it is protecting against.
fn check_depth(bytes: &[u8]) -> Result<(), JsonError> {
    let (mut depth, mut string, mut escape) = (0_usize, false, false);
    for &byte in bytes {
        if string {
            if escape {
                escape = false;
            } else if byte == b'\\' {
                escape = true;
            } else if byte == b'"' {
                string = false;
            }
            continue;
        }
        match byte {
            b'"' => string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(JsonError::TooDeep { limit: MAX_DEPTH });
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Settings {
        name: String,
        size: i64,
    }

    #[test]
    fn a_two_mebibyte_settings_file_is_refused_by_size() {
        let text = " ".repeat(2 * 1024 * 1024);
        let error = from_str::<Settings>(&text).expect_err("too large");
        assert!(
            matches!(error, JsonError::TooLarge { limit, .. } if limit == MAX_BYTES),
            "{error}"
        );
    }

    #[test]
    fn a_document_nested_five_hundred_deep_is_refused_without_recursing() {
        let text = format!("{}{}", "[".repeat(500), "]".repeat(500));
        let error = from_str::<serde_json::Value>(&text).expect_err("too deep");
        assert!(matches!(error, JsonError::TooDeep { .. }), "{error}");
    }

    #[test]
    fn brackets_inside_a_string_do_not_count() {
        let text = format!("\"{}\"", "[".repeat(500));
        let value: String = from_str(&text).expect("a string is one level");
        assert_eq!(value.len(), 500);
    }

    #[test]
    fn a_document_nested_a_thousand_deep_is_refused_without_recursing() {
        // The adversarial fixture the security queue names: serde_json would
        // recurse until the stack ran out, so the depth pass stops first.
        let text = format!("{}{}", "[".repeat(1000), "]".repeat(1000));
        let error = from_str::<serde_json::Value>(&text).expect_err("too deep");
        assert!(matches!(error, JsonError::TooDeep { .. }), "{error}");
    }

    #[test]
    fn a_valid_document_still_loads() {
        let text = r#"{"name": "shop", "size": -12}"#;
        let settings: Settings = from_str(text).expect("valid");
        assert_eq!(
            settings,
            Settings {
                name: "shop".to_owned(),
                size: -12,
            }
        );
    }

    #[test]
    fn a_wrong_type_error_names_the_key() {
        let error = from_str::<Settings>(r#"{"name": 5, "size": 1}"#).expect_err("wrong type");
        let text = error.to_string();
        assert!(text.contains("name"), "{text}");
        assert!(text.contains("invalid type"), "{text}");
    }

    #[test]
    fn a_nested_wrong_type_error_names_the_whole_path() {
        #[derive(Debug, Deserialize)]
        #[allow(dead_code)]
        struct Sheet {
            rows: Vec<Settings>,
        }

        let error = from_str::<Sheet>(
            r#"{"rows": [{"name": "a", "size": 1}, {"name": "b", "size": "wide"}]}"#,
        )
        .expect_err("wrong type");
        let text = error.to_string();
        assert!(text.contains("rows[1].size"), "{text}");
    }

    #[test]
    fn from_value_names_a_wrong_typed_key_too() {
        let value: serde_json::Value =
            serde_json::from_str(r#"{"name": "x", "size": []}"#).expect("syntax is valid");
        let error = from_value::<Settings>(&value).expect_err("wrong type");
        assert!(error.to_string().contains("size"), "{error}");
    }

    #[test]
    fn unknown_keys_are_still_ignored() {
        let parsed: Settings =
            from_str(r#"{"name": "shop", "size": 1, "future_key": [1, 2]}"#).expect("ignored");
        assert_eq!(parsed.name, "shop");
        assert_eq!(parsed.size, 1);
    }

    #[test]
    fn a_missing_file_is_an_error_rather_than_a_default() {
        // `model` may depend only on serde, serde_json and thiserror, so this
        // test cannot take `tempfile`; the path is never created either way.
        let missing = std::path::Path::new("/nonexistent/etcharion-json-does-not-exist.json");
        let error = read_text(missing).expect_err("missing");
        assert!(matches!(error, JsonError::Read { .. }), "{error}");
    }
}
