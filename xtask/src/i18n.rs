//! Locale keys that no source reads.
//!
//! `i18n-check` keeps the languages on one key set; this gate keeps that set
//! honest. A key counts as read when its exact quoted form appears in a Rust
//! source, which is how every key is passed to the localiser. The only
//! exceptions are keys a `format!` assembles: those are listed with the reason,
//! so an exception cannot be added silently.
//!
//! Existing unused keys sit in `xtask/i18n-baseline.txt`. The baseline may only
//! move down: a new unused key fails the check, and a baselined key that is read
//! again must leave the file.

use std::collections::BTreeSet;
use std::path::Path;

/// Prefixes whose keys are assembled at run time, with the reason.
const DYNAMIC_PREFIXES: &[(&str, &str)] = &[(
    "theme-",
    "`workspaces` builds `theme-{name}` from the theme's own name",
)];

/// Fails when a key is unused and not baselined, or baselined and read again.
///
/// Returns how many keys the baseline still carries.
pub(crate) fn check(keys: &BTreeSet<String>, root: &Path) -> Result<usize, String> {
    let baseline = read_baseline(root)?;
    let mut source = String::new();
    collect_sources(&root.join("crates"), &mut source)?;
    collect_sources(&root.join("xtask"), &mut source)?;

    let mut violations = Vec::new();
    for key in keys {
        let read = is_read(key, &source);
        if !read && !baseline.contains(key) {
            violations.push(format!(
                "i18n-check: `{key}` is not read by any source; remove it or add it to xtask/i18n-baseline.txt"
            ));
        } else if read && baseline.contains(key) {
            violations.push(format!(
                "i18n-check: `{key}` is read again; remove it from xtask/i18n-baseline.txt"
            ));
        }
    }
    if violations.is_empty() {
        Ok(keys.iter().filter(|key| baseline.contains(*key)).count())
    } else {
        Err(violations.join("\n"))
    }
}

/// Whether a key is passed to the localiser, allowing for assembled keys.
fn is_read(key: &str, source: &str) -> bool {
    source.contains(&format!("\"{key}\""))
        || DYNAMIC_PREFIXES
            .iter()
            .any(|(prefix, _reason)| key.starts_with(prefix))
}

fn read_baseline(root: &Path) -> Result<BTreeSet<String>, String> {
    let path = root.join("xtask/i18n-baseline.txt");
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("i18n-check: cannot read {}: {error}", path.display()))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect())
}

fn collect_sources(dir: &Path, out: &mut String) -> Result<(), String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|error| format!("i18n-check: cannot read {}: {error}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("i18n-check: {error}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_sources(&path, out)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("i18n-check: cannot read {}: {error}", path.display()))?;
            out.push_str(&text);
            out.push('\n');
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_counts_when_its_quoted_form_is_in_the_source() {
        let source = r#"localizer.tr("status-busy")"#;
        assert!(is_read("status-busy", source));
        assert!(!is_read("status-bu", source));
        assert!(!is_read("status-busy-extra", source));
    }

    #[test]
    fn an_assembled_theme_key_is_allowed() {
        assert!(is_read("theme-midnight", "format!(\"theme-{}\", name)"));
        assert!(!is_read("status-midnight", "format!(\"theme-{}\", name)"));
    }
}
