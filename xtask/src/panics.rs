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
const ABORT_RULE: &str = "`panic = \"abort\"` в release";
const UNWIND_RULE: &str = "`panic = \"unwind\"` в release";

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

/// Every tracked `.rs` file that mentions `catch_unwind`, relative to the root.
fn catch_unwind_sites(root: &std::path::Path) -> Result<Vec<String>, String> {
    let output = Command::new("git")
        .args(["grep", "-l", "catch_unwind", "--", "*.rs"])
        .current_dir(root)
        .output()
        .map_err(|error| format!("check-panics: cannot run git: {error}"))?;
    if !output.status.success() {
        // `git grep` exits 1 when nothing matches.
        return Ok(Vec::new());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect())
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
}
