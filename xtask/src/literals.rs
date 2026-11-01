//! Rejects literal interface text.
//!
//! The rule "no interface string in code" was prose only, and it had already
//! drifted: `ui.label("V-score")` and `ui.label("D-code")` survived several
//! stages before an audit found them. Prose does not fail a build; this does.
//!
//! The scan is deliberately narrow. It looks at the common render calls with an
//! immediate string literal and skips `format!`, which carries numbers and
//! separators rather than copy. A one-character literal is allowed: `X` and `Y`
//! are axis symbols, not text.

use std::path::Path;

/// Calls that render text.
const CALLS: [&str; 6] = [
    ".label(",
    ".button(",
    ".heading(",
    ".small(",
    ".on_hover_text(",
    ".selectable_label(",
];

/// Runs the literal scan over the interface crate.
pub(crate) fn check_literals() -> Result<(), String> {
    let root = super::workspace_root();
    let mut violations = Vec::new();
    scan(&root.join("crates/ui/src"), &root, &mut violations)?;
    let missing = missing_keys(&root)?;
    if violations.is_empty() && missing.is_empty() {
        println!("i18n-check: no literal interface text, every tr() key exists");
        Ok(())
    } else {
        let mut report = violations;
        report.extend(missing);
        Err(report.join("\n"))
    }
}

/// Keys passed to `tr("...")` that the English bundle does not define.
///
/// A missing key renders as the key itself — the tab strip showed `tab-parts`
/// until this check existed. The bundle is read directly: the gate runs before
/// anything is built, and the localiser is not a dependency of the checker.
fn missing_keys(root: &Path) -> Result<Vec<String>, String> {
    let bundle = std::fs::read_to_string(root.join("crates/i18n/locales/en/etcharion.ftl"))
        .map_err(|error| format!("i18n-check: cannot read the bundle: {error}"))?;
    let defined: std::collections::BTreeSet<&str> = bundle
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .map(|(key, _)| key.trim())
        .collect();

    let mut used = std::collections::BTreeSet::new();
    collect_keys(&root.join("crates/ui/src"), &mut used)?;
    let mut missing = used
        .into_iter()
        .filter(|key| !defined.contains(key.as_str()))
        .map(|key| format!("i18n-check: tr(\"{key}\") is not defined in en"))
        .collect::<Vec<_>>();
    missing.sort();
    Ok(missing)
}

/// Collects the literal keys of `tr("...")` calls under a directory.
fn collect_keys(dir: &Path, used: &mut std::collections::BTreeSet<String>) -> Result<(), String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(format!(
                "i18n-check: cannot read {}: {error}",
                dir.display()
            ));
        }
    };
    for entry in entries {
        let entry = entry.map_err(|error| format!("i18n-check: {error}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_keys(&path, used)?;
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("i18n-check: cannot read {}: {error}", path.display()))?;
        for (index, _) in text.match_indices("tr(\"") {
            let rest = &text[index + 4..];
            if let Some(end) = rest.find('"') {
                used.insert(rest[..end].to_owned());
            }
        }
    }
    Ok(())
}

fn scan(dir: &Path, root: &Path, violations: &mut Vec<String>) -> Result<(), String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(format!(
                "i18n-check: cannot read {}: {error}",
                dir.display()
            ));
        }
    };
    for entry in entries {
        let entry = entry.map_err(|error| format!("i18n-check: {error}"))?;
        let path = entry.path();
        if path.is_dir() {
            scan(&path, root, violations)?;
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("i18n-check: cannot read {}: {error}", path.display()))?;
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        for (number, line) in text.lines().enumerate() {
            for call in CALLS {
                for literal in literals_after(line, call) {
                    if is_copy(literal) {
                        violations.push(format!(
                            "i18n-check: {}:{}: `{call}\"{literal}\"` is interface text; use a Fluent key",
                            relative,
                            number + 1
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

fn literals_after<'a>(line: &'a str, call: &str) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut rest = line;
    while let Some(position) = rest.find(call) {
        let after = &rest[position + call.len()..];
        if let Some(literal) = plain_literal(after) {
            found.push(literal);
        }
        rest = after;
    }
    found
}

fn plain_literal(after: &str) -> Option<&str> {
    let tail = after.strip_prefix('"')?;
    let end = tail.find('"')?;
    Some(&tail[..end])
}

fn is_copy(literal: &str) -> bool {
    let letters = literal.chars().filter(char::is_ascii_alphabetic).count();
    // "X", "Y", "" and pure numbers are data or symbols; a word is copy.
    letters > 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_in_a_label_is_copy() {
        assert!(is_copy("V-score"));
        assert!(is_copy("Fit to board"));
        assert!(!is_copy("X"));
        assert!(!is_copy(""));
        assert!(!is_copy("3.14"));
    }

    #[test]
    fn format_calls_are_not_literals() {
        let line = r#"ui.label(format!("{:.2} mm", value));"#;
        assert!(literals_after(line, ".label(").is_empty());
    }

    #[test]
    fn a_key_lookup_is_not_a_literal() {
        let line = r#"ui.label(self.localizer.tr("panel-size"));"#;
        assert!(literals_after(line, ".label(").is_empty());
    }

    #[test]
    fn two_calls_on_one_line_are_both_read() {
        let line = r#"ui.label("One"); ui.button("Two");"#;
        assert_eq!(literals_after(line, ".label("), vec!["One"]);
        assert_eq!(literals_after(line, ".button("), vec!["Two"]);
    }
}
