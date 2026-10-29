//! `check-links`: every relative link in the documentation points at a file.
//!
//! A page that links to `parity.md` when the file is `legacy-parity.md` is a
//! documentation bug the compiler cannot see. This walks the Markdown we ship
//! and resolves each relative target.

use std::path::{Path, PathBuf};

use crate::workspace_root;

/// Runs the link check over `docs/` and the root-level pages.
pub(crate) fn check_links() -> Result<(), String> {
    let root = workspace_root();
    let mut pages = Vec::new();
    collect(&root.join("docs"), &mut pages)?;
    for name in ["README.md", "AGENTS.md", "CONTRIBUTING.md"] {
        let page = root.join(name);
        if page.is_file() {
            pages.push(page);
        }
    }
    pages.sort();

    let mut links = 0;
    let mut problems = Vec::new();
    for page in &pages {
        let text = std::fs::read_to_string(page)
            .map_err(|error| format!("check-links: {}: {error}", page.display()))?;
        for target in targets(&text) {
            links += 1;
            let target = target.split('#').next().unwrap_or("");
            if target.is_empty() || target.starts_with("http") || target.starts_with("mailto:") {
                continue;
            }
            let path = page.parent().unwrap_or(&root).join(target);
            if !path.exists() {
                problems.push(format!(
                    "check-links: {} links to `{target}`, which does not exist",
                    display(page, &root)
                ));
            }
        }
    }

    if !problems.is_empty() {
        for problem in &problems {
            eprintln!("{problem}");
        }
        return Err(format!("check-links: {} broken link(s)", problems.len()));
    }
    println!(
        "check-links: {} pages, {links} links, all targets exist",
        pages.len()
    );
    Ok(())
}

/// Every `](target)` in a Markdown page, without titles or whitespace.
fn targets(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("](") {
        rest = &rest[start + 2..];
        let Some(end) = rest.find(')') else {
            break;
        };
        let raw = rest[..end].trim();
        let target = if let Some(inner) = raw.strip_prefix('<') {
            inner.split('>').next().unwrap_or("")
        } else {
            raw.split_whitespace().next().unwrap_or("")
        };
        if !target.is_empty() {
            found.push(target);
        }
        rest = &rest[end + 1..];
    }
    found
}

fn collect(directory: &Path, pages: &mut Vec<PathBuf>) -> Result<(), String> {
    if !directory.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(directory).map_err(|error| error.to_string())? {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_dir() {
            collect(&path, pages)?;
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("md") {
            pages.push(path);
        }
    }
    Ok(())
}

fn display(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_may_carry_an_anchor_and_a_title() {
        let found = targets("[a](one.md#part) [b](<two words.md> \"title\") [c](https://x)");
        assert_eq!(found, vec!["one.md#part", "two words.md", "https://x"]);
    }
}
