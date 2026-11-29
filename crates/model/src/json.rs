//! One bounded reader for every JSON document the program opens.
//!
//! A document arrives from somebody else's tool, so it is untrusted: a depth
//! cap keeps a deeply nested value from becoming a flood of recursive
//! deserialiser errors, and a size cap keeps a large file from being read into
//! memory at all. Both are checked before `serde_json` sees the bytes.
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
    serde_json::from_str(text).map_err(|error| JsonError::Parse(error.to_string()))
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
    serde_json::from_slice(bytes).map_err(|error| JsonError::Parse(error.to_string()))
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
    fn a_missing_file_is_an_error_rather_than_a_default() {
        // `model` may depend only on serde, serde_json and thiserror, so this
        // test cannot take `tempfile`; the path is never created either way.
        let missing = std::path::Path::new("/nonexistent/etcharion-json-does-not-exist.json");
        let error = read_text(missing).expect_err("missing");
        assert!(matches!(error, JsonError::Read { .. }), "{error}");
    }
}
