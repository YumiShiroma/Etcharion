//! Version strings for the date-stamped release scheme (`0.1.1-2512`).
//!
//! The repository publishes tags such as `v0.1.1-2512`: three numeric version
//! fields and a numeric day-month suffix. The comparison accepts that shape and
//! ordinary semver suffixes without pulling a semver crate into either binary.

/// The longest version string the cache will hold.
const MAX_LEN: usize = 64;

/// Removes a leading `v` and checks that `tag` names a release version.
///
/// Returns the normalised version without the `v`, or `None` for anything that
/// is not a plain numeric version with an optional suffix.
#[must_use]
pub fn normalize_version(tag: &str) -> Option<String> {
    let text = tag.trim();
    let text = text
        .strip_prefix('v')
        .or_else(|| text.strip_prefix('V'))
        .unwrap_or(text);
    if text.is_empty() || text.len() > MAX_LEN || !text.is_ascii() {
        return None;
    }
    parse(text)?;
    Some(text.to_owned())
}

/// Whether `latest` is a release newer than `current`.
///
/// Malformed input is never newer, so a broken cache or a development build
/// whose version is `unknown` cannot raise a notification.
#[must_use]
pub fn is_newer_version(latest: &str, current: &str) -> bool {
    let Some(latest) = parse(latest) else {
        return false;
    };
    let Some(current) = parse(current) else {
        return false;
    };
    let fields = latest.main.len().max(current.main.len());
    for index in 0..fields {
        let left = latest.main.get(index).copied().unwrap_or(0);
        let right = current.main.get(index).copied().unwrap_or(0);
        match left.cmp(&right) {
            std::cmp::Ordering::Equal => {}
            order => return order.is_gt(),
        }
    }
    match (&latest.suffix, &current.suffix) {
        (None, None) => false,
        (None, Some(_)) => true,
        (Some(_), None) => false,
        (Some(left), Some(right)) => compare_suffix(left, right).is_gt(),
    }
}

struct Parsed<'a> {
    main: Vec<u64>,
    suffix: Option<&'a str>,
}

fn parse(text: &str) -> Option<Parsed<'_>> {
    let text = text
        .strip_prefix('v')
        .or_else(|| text.strip_prefix('V'))
        .unwrap_or(text);
    if text.is_empty() || text.len() > MAX_LEN || !text.is_ascii() {
        return None;
    }
    let (main, suffix) = match text.split_once('-') {
        Some((main, suffix)) => {
            if suffix.is_empty() || !valid_suffix(suffix) {
                return None;
            }
            (main, Some(suffix))
        }
        None => (text, None),
    };
    // Build metadata is not part of the precedence.
    let main = main.split_once('+').map_or(main, |(main, _)| main);
    if main.is_empty() || main.len() > 16 {
        return None;
    }
    let mut fields = Vec::new();
    for field in main.split('.') {
        if field.is_empty() || !field.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        fields.push(field.parse::<u64>().ok()?);
    }
    if fields.len() > 4 {
        return None;
    }
    Some(Parsed {
        main: fields,
        suffix,
    })
}

fn valid_suffix(suffix: &str) -> bool {
    suffix.len() <= 32
        && suffix
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn compare_suffix(left: &str, right: &str) -> std::cmp::Ordering {
    match (left.parse::<u64>(), right.parse::<u64>()) {
        (Ok(left), Ok(right)) => left.cmp(&right),
        _ => left.cmp(right),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_date_stamp_wins() {
        assert!(is_newer_version("0.1.1-2712", "0.1.1-2512"));
        assert!(!is_newer_version("0.1.1-2512", "0.1.1-2512"));
        assert!(!is_newer_version("0.1.1-2412", "0.1.1-2512"));
        assert!(is_newer_version("v0.1.2-0101", "0.1.1-9999"));
        assert!(is_newer_version("0.2.0", "0.1.9"));
    }

    #[test]
    fn malformed_versions_are_never_newer() {
        for text in [
            "",
            "unknown",
            "v",
            "0.1.x",
            "0.1.1-",
            "0.1.1-2512/evil",
            "1.2.3.4.5",
        ] {
            assert!(!is_newer_version(text, "0.1.1-2512"), "{text}");
            assert!(!is_newer_version("0.2.0", text), "{text}");
        }
        assert_eq!(
            normalize_version(" v0.1.1-2512 "),
            Some("0.1.1-2512".to_owned())
        );
        assert_eq!(normalize_version("latest"), None);
    }

    #[test]
    fn a_release_without_a_suffix_beats_a_prerelease() {
        assert!(is_newer_version("0.2.0", "0.2.0-2712"));
        assert!(!is_newer_version("0.2.0-2712", "0.2.0"));
    }
}
