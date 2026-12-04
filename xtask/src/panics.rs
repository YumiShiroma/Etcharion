//! `check-panics`: the release profile and the code agree about panics.
//!
//! The rule in `AGENTS.md` and the profile in `Cargo.toml` are two places, and
//! two places drift: the tree once carried a release profile with
//! `panic = "abort"` *and* `catch_unwind` boundaries at every worker, so the
//! boundaries were dead code and a panic in a parser ended the program with the
//! board unsaved. This check ties the two together: a profile that aborts
//! forbids the boundaries, a profile that unwinds requires them, and the rule
//! text must name the same choice.

use std::process::Command;

use crate::workspace_root;

/// The sentence the rules must carry for each choice.
const ABORT_RULE: &str = "`panic = \"abort\"` in release";
const UNWIND_RULE: &str = "`panic = \"unwind\"` in release";

/// Runs the check.
pub(crate) fn check_panics() -> Result<(), String> {
    let root = workspace_root();
    let profile = release_panic(&root)?;
    let boundaries = catch_unwind_sites(&root)?;
    match profile.as_str() {
        "abort" => {
            if let Some(site) = boundaries.first() {
                return Err(format!(
                    "check-panics: the release profile aborts, so `catch_unwind` in `{site}` can never run"
                ));
            }
            rule_states(&root, ABORT_RULE)
        }
        "unwind" => {
            if boundaries.is_empty() {
                return Err(
                    "check-panics: the release profile unwinds but no worker catches a panic, so one panic still ends the program"
                        .to_owned(),
                );
            }
            rule_states(&root, UNWIND_RULE)
        }
        other => Err(format!(
            "check-panics: `[profile.release] panic` is `{other}`, which is neither `abort` nor `unwind`"
        )),
    }
    .map(|()| {
        println!(
            "check-panics: release panics {profile}, {} boundaries, rule agrees",
            boundaries.len()
        );
    })
}

/// The `panic` setting of `[profile.release]`.
fn release_panic(root: &std::path::Path) -> Result<String, String> {
    let text = std::fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|error| format!("check-panics: cannot read Cargo.toml: {error}"))?;
    release_panic_in(&text)
}

/// The same setting, read from a `Cargo.toml` already in memory.
fn release_panic_in(text: &str) -> Result<String, String> {
    let mut in_release = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_release = line == "[profile.release]";
            continue;
        }
        if in_release && let Some(value) = line.strip_prefix("panic =") {
            return Ok(value.trim().trim_matches('"').to_owned());
        }
    }
    Err("check-panics: `[profile.release]` has no `panic` setting".to_owned())
}

/// Every tracked crate source that calls a panic boundary, relative to the root.
///
/// The check used to count files that merely mention `catch_unwind`, which made
/// it match its own source and `panic_guard.rs`'s doc comment: with `abort` it
/// failed on itself, and with `unwind` a deleted boundary still passed because
/// the word remained. Match the call on a line that is not a comment, under
/// `crates/` only; `panic_guard.rs` holds the one `catch_unwind` every other
/// caller reaches through `guard`, so it is not a second boundary.
fn catch_unwind_sites(root: &std::path::Path) -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .args([
            "grep",
            "-n",
            "-E",
            "catch_unwind\\(|panic_guard::guard\\(",
            "--",
            "crates",
        ])
        .current_dir(root)
        .output()
        .map_err(|error| format!("check-panics: cannot run git: {error}"))?;
    if !output.status.success() {
        // `git grep` exits 1 when nothing matches.
        return Ok(Vec::new());
    }
    let mut sites: Vec<String> = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        // `path:line:text`; the path has no colon in this tree.
        let Some((path, rest)) = line.split_once(':') else {
            continue;
        };
        let Some((_, text)) = rest.split_once(':') else {
            continue;
        };
        if !is_boundary(path, text) || sites.iter().any(|seen| seen == path) {
            continue;
        }
        sites.push(path.to_owned());
    }
    Ok(sites)
}

/// Whether a matched line is a call, in a crate source that is not the guard.
fn is_boundary(path: &str, text: &str) -> bool {
    path.starts_with("crates/")
        && path.ends_with(".rs")
        && path != "crates/ui/src/panic_guard.rs"
        && !is_comment(text)
}

/// Whether a source line is a comment rather than code.
fn is_comment(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("//") || line.starts_with('*') || line.starts_with("/*")
}

/// The rules must name the same choice as the profile.
fn rule_states(root: &std::path::Path, sentence: &str) -> Result<(), String> {
    let rules = std::fs::read_to_string(root.join("AGENTS.md"))
        .map_err(|error| format!("check-panics: cannot read AGENTS.md: {error}"))?;
    if rules.contains(sentence) {
        Ok(())
    } else {
        Err(format!(
            "check-panics: `Cargo.toml` says one thing and `AGENTS.md` does not mention `{sentence}`"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_is_read_from_its_own_section() {
        let text = "[profile.dev]\npanic = \"abort\"\n\n[profile.release]\nlto = \"thin\"\npanic = \"unwind\"\n";
        assert_eq!(
            release_panic_in(text).expect("the profile parses"),
            "unwind"
        );
    }

    #[test]
    fn a_profile_without_the_setting_is_refused() {
        assert!(release_panic_in("[profile.release]\nlto = \"thin\"\n").is_err());
    }

    #[test]
    fn a_boundary_is_a_call_in_a_crate_source() {
        assert!(is_boundary(
            "crates/ui/src/files/write.rs",
            "let result = crate::panic_guard::guard(\"write\", work);"
        ));
        assert!(is_boundary(
            "crates/ui/src/shell.rs",
            "let result = std::panic::catch_unwind(work);"
        ));
        // The guard's own definition is the boundary every worker uses, not a
        // second site: counting it made the abort profile fail on itself.
        assert!(!is_boundary(
            "crates/ui/src/panic_guard.rs",
            "match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {"
        ));
        assert!(!is_boundary(
            "xtask/src/panics.rs",
            "// catch_unwind( is what this check looks for"
        ));
        assert!(!is_boundary(
            "crates/ui/src/refresh.rs",
            "//! every worker goes through panic_guard::guard("
        ));
    }

    #[test]
    fn a_comment_is_not_a_call() {
        assert!(is_comment("// catch_unwind(work)"));
        assert!(is_comment("/// catch_unwind(work)"));
        assert!(is_comment("   * catch_unwind(work)"));
        assert!(!is_comment("let result = std::panic::catch_unwind(work);"));
    }
}
