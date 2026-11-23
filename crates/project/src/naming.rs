//! File names derived from untrusted input.
//!
//! A layer name comes from a Gerber `%LN` command or from a manifest, so it is
//! file data, not something the user typed into a save dialog. It becomes a
//! single path component here: separators and anything a shell or a filesystem
//! treats specially are replaced, a leading dot cannot hide the file or turn it
//! into `..`, and a collision gains a numeric suffix instead of overwriting the
//! first file.

use std::collections::BTreeSet;

/// Keeps a file-name component to letters, digits, dot, dash and underscore.
///
/// Unicode letters and digits are kept: they are valid in a file name on every
/// supported platform. Everything else, including `/`, `\`, `:`, spaces and
/// control characters, becomes `_`. Leading dots are removed so `.` and `..`
/// cannot be rebuilt and a name cannot hide itself; an empty result becomes
/// `layer`, so a name of only dots still names one file.
///
/// The result is one component: it never contains a separator and is never
/// absolute.
#[must_use]
pub fn sanitize(name: &str) -> String {
    let mut safe = name
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, '.' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    let kept = safe.trim_start_matches('.');
    if kept.is_empty() {
        return "layer".to_owned();
    }
    if kept.len() != safe.len() {
        safe = kept.to_owned();
    }
    safe
}

/// Returns `name`, or `name` with `-2`, `-3`… before its extension when taken.
///
/// The suffix goes before the last extension so `board.gbr` becomes
/// `board-2.gbr` rather than `board.gbr-2`. A collision is never resolved by
/// overwriting the earlier file.
#[must_use]
pub fn unique(name: String, used: &mut BTreeSet<String>) -> String {
    if used.insert(name.clone()) {
        return name;
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, Some(extension)),
        _ => (name.as_str(), None),
    };
    let mut number = 2_u32;
    loop {
        let candidate = match extension {
            Some(extension) => format!("{stem}-{number}.{extension}"),
            None => format!("{stem}-{number}"),
        };
        if used.insert(candidate.clone()) {
            return candidate;
        }
        number += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_traversal_name_becomes_one_component() {
        assert_eq!(sanitize("../../../etc/passwd"), "_.._.._etc_passwd");
        assert_eq!(sanitize("..\\..\\x"), "_.._x");
        assert_eq!(sanitize("/abs/path"), "_abs_path");
        assert_eq!(sanitize("C:\\x"), "C__x");
    }

    #[test]
    fn a_name_of_only_dots_still_names_a_file() {
        assert_eq!(sanitize("..."), "layer");
        assert_eq!(sanitize(".."), "layer");
        assert_eq!(sanitize("."), "layer");
    }

    #[test]
    fn a_valid_name_keeps_its_letters_including_unicode() {
        assert_eq!(sanitize("board-Плата_1.gtl"), "board-Плата_1.gtl");
        assert_eq!(sanitize("F.Cu"), "F.Cu");
    }

    #[test]
    fn a_collision_gains_a_number_instead_of_overwriting() {
        let mut used = BTreeSet::new();
        assert_eq!(unique("board.gbr".to_owned(), &mut used), "board.gbr");
        assert_eq!(unique("board.gbr".to_owned(), &mut used), "board-2.gbr");
        assert_eq!(unique("board.gbr".to_owned(), &mut used), "board-3.gbr");
    }
}
