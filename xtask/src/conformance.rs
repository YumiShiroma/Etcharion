//! `conformance/`: cases that check the program against a source of truth.
//!
//! A case is a directory with a `case.json`: an input, an operation, and what
//! the operation must produce. The rule that keeps this honest is the two-way
//! link with `standards/`: a requirement with no case is reported as open, and a
//! case that names a requirement must name one that exists.
//!
//! Nothing downloaded from a standards body is committed. A case may name an
//! external artifact by URL and hash; the fetch is commit 4's job, and this
//! checker only refuses archives and documents in the tree.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::workspace_root;

/// One case, as read from `conformance/cases/<id>/case.json`.
struct Case {
    /// Directory name and `id` must agree.
    id: String,
    /// What to run.
    operation: String,
    /// Input path, relative to the repository root.
    input: String,
    /// Expected report path, relative to the repository root.
    expected: String,
    /// Requirements this case exercises.
    requires: Vec<String>,
}

/// Validates every case and the tree's licences. No binary needed.
pub(crate) fn check_cases() -> Result<(), String> {
    let root = workspace_root();
    let cases = load_cases(&root)?;
    let requirements = requirement_ids(&root)?;
    let mut problems = Vec::new();
    let mut ids = BTreeSet::new();

    for case in &cases {
        if !ids.insert(case.id.clone()) {
            problems.push(format!("conformance: duplicate case `{}`", case.id));
        }
        if !root.join(&case.input).exists() {
            problems.push(format!(
                "conformance: `{}` input {} does not exist",
                case.id, case.input
            ));
        }
        if !root.join(&case.expected).is_file() {
            problems.push(format!(
                "conformance: `{}` expected {} does not exist",
                case.id, case.expected
            ));
        }
        for name in &case.requires {
            if !requirements.contains(name) {
                problems.push(format!(
                    "conformance: `{}` requires `{name}`, which no standard defines",
                    case.id
                ));
            }
        }
        if !matches!(case.operation.as_str(), "info" | "dfm") {
            problems.push(format!(
                "conformance: `{}` has operation `{}`",
                case.id, case.operation
            ));
        }
    }

    problems.extend(check_tree(&root)?);
    if !problems.is_empty() {
        for problem in &problems {
            eprintln!("{problem}");
        }
        return Err(format!("conformance: {} problem(s)", problems.len()));
    }
    println!(
        "conformance: {} cases, {} requirements linked",
        cases.len(),
        cases.iter().map(|case| case.requires.len()).sum::<usize>()
    );
    Ok(())
}

/// Runs every case against the built binary and compares the projections.
pub(crate) fn run_cases(only: Option<&str>) -> Result<(), String> {
    let root = workspace_root();
    let app = root.join("target/debug/etcharion-app");
    if !app.is_file() {
        return Err("conformance: build the app first: cargo build -p etcharion-app".to_owned());
    }
    let cases = load_cases(&root)?;
    let selected = cases
        .iter()
        .filter(|case| only.is_none_or(|id| case.id == id))
        .collect::<Vec<_>>();
    if selected.is_empty() {
        return Err(format!(
            "conformance: no case matches `{}`",
            only.unwrap_or_default()
        ));
    }

    let total = selected.len();
    let mut failures = 0;
    for case in selected {
        let input = root.join(&case.input);
        let output = Command::new(&app)
            .arg(&case.operation)
            .arg(&input)
            .arg("--json")
            .output()
            .map_err(|error| format!("conformance: cannot run the app: {error}"))?;
        let actual: Value = match serde_json::from_slice(&output.stdout) {
            Ok(value) => value,
            Err(error) => {
                println!("{}: not JSON: {error}", case.id);
                failures += 1;
                continue;
            }
        };
        let actual = match case.operation.as_str() {
            "dfm" => crate::parity::project_dfm(&actual),
            _ => crate::parity::project_info(&actual),
        };
        let expected_path = root.join(&case.expected);
        let expected: Value = serde_json::from_str(
            &std::fs::read_to_string(&expected_path)
                .map_err(|error| format!("conformance: {}: {error}", expected_path.display()))?,
        )
        .map_err(|error| format!("conformance: {}: {error}", expected_path.display()))?;

        let mut actual = actual;
        crate::parity::drop_unmeasured(&expected, &mut actual);
        let differences = crate::parity::compare_facts(&expected, &actual);
        if differences.is_empty() {
            println!("{}: matches", case.id);
        } else {
            failures += 1;
            for difference in &differences {
                println!("{}: {difference}", case.id);
            }
        }
    }

    if failures > 0 {
        Err(format!("conformance: {failures} case(s) differ"))
    } else {
        println!("conformance: {total} case(s) match");
        Ok(())
    }
}

/// Reads and validates one case file each.
fn load_cases(root: &Path) -> Result<Vec<Case>, String> {
    let directory = root.join("conformance/cases");
    let mut entries = Vec::new();
    if directory.is_dir() {
        for entry in std::fs::read_dir(&directory).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            if entry.path().is_dir() {
                entries.push(entry.path());
            }
        }
    }
    entries.sort();

    let mut cases = Vec::new();
    let mut problems = Vec::new();
    for path in entries {
        let file = path.join("case.json");
        if !file.is_file() {
            problems.push(format!("conformance: {} has no case.json", path.display()));
            continue;
        }
        let text = std::fs::read_to_string(&file)
            .map_err(|error| format!("conformance: {}: {error}", file.display()))?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| format!("conformance: {}: {error}", file.display()))?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        if let Some(case) = case_of(&value, &name, &path, &mut problems) {
            cases.push(case);
        }
    }
    if !problems.is_empty() {
        for problem in &problems {
            eprintln!("{problem}");
        }
        return Err(format!("conformance: {} problem(s)", problems.len()));
    }
    Ok(cases)
}

/// Builds one case, recording every problem with it.
fn case_of(value: &Value, name: &str, path: &Path, problems: &mut Vec<String>) -> Option<Case> {
    let id = value["id"].as_str().unwrap_or_default().to_owned();
    if id != name {
        problems.push(format!(
            "conformance: directory `{name}` disagrees with id `{id}`"
        ));
    }
    let string = |path: &[&str]| {
        path.iter()
            .fold(value, |node, key| &node[*key])
            .as_str()
            .map(str::to_owned)
    };
    let Some(operation) = string(&["operation", "kind"]) else {
        problems.push(format!("conformance: `{name}` has no operation kind"));
        return None;
    };
    let Some(input) = string(&["operation", "input"]) else {
        problems.push(format!("conformance: `{name}` has no input"));
        return None;
    };
    let Some(expected) = string(&["expect", "file"]) else {
        problems.push(format!("conformance: `{name}` has no expected file"));
        return None;
    };
    if string(&["expect", "kind"]).as_deref() != Some("facts") {
        problems.push(format!(
            "conformance: `{name}` only supports `facts` expectations for now"
        ));
    }
    let requires = value["requires"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let _ = path;
    Some(Case {
        id,
        operation,
        input,
        expected,
        requires,
    })
}

/// Every id declared under `standards/`.
fn requirement_ids(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut ids = BTreeSet::new();
    for entry in walk(&root.join("standards"))? {
        if entry.file_name().and_then(|name| name.to_str()) == Some("schema.json") {
            continue;
        }
        let text = std::fs::read_to_string(&entry)
            .map_err(|error| format!("conformance: {}: {error}", entry.display()))?;
        let document: Value = serde_json::from_str(&text)
            .map_err(|error| format!("conformance: {}: {error}", entry.display()))?;
        if let Some(list) = document["requirements"].as_array() {
            for requirement in list {
                if let Some(id) = requirement["id"].as_str() {
                    ids.insert(id.to_owned());
                }
            }
        }
    }
    Ok(ids)
}

/// Refuses documents and archives in the tracked data directories.
///
/// The project may download a specification or a test corpus, but it must not
/// redistribute one: the tree holds links and hashes, not files.
fn check_tree(root: &Path) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    for directory in ["standards", "conformance"] {
        for file in walk(&root.join(directory))? {
            let extension = file
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if matches!(
                extension.as_str(),
                "pdf" | "zip" | "gz" | "tgz" | "7z" | "docx"
            ) {
                problems.push(format!(
                    "conformance: {} is a redistributed document or archive",
                    file.strip_prefix(root).unwrap_or(&file).display()
                ));
            }
        }
    }
    Ok(problems)
}

/// Every file under a directory, recursively.
fn walk(directory: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    if !directory.is_dir() {
        return Ok(files);
    }
    let mut stack = vec![directory.to_path_buf()];
    while let Some(path) = stack.pop() {
        for entry in std::fs::read_dir(&path).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_case_directory_and_id_must_agree() {
        let value = serde_json::json!({
            "id": "other",
            "operation": {"kind": "info", "input": "a"},
            "expect": {"kind": "facts", "file": "b"}
        });
        let mut problems = Vec::new();
        let case = case_of(&value, "named", Path::new("/tmp/named"), &mut problems);
        assert!(case.is_some());
        assert!(problems.iter().any(|line| line.contains("disagrees")));
    }

    #[test]
    fn an_expectation_other_than_facts_is_rejected_for_now() {
        let value = serde_json::json!({
            "id": "named",
            "operation": {"kind": "dfm", "input": "a"},
            "expect": {"kind": "verdict", "file": "b"}
        });
        let mut problems = Vec::new();
        let _ = case_of(&value, "named", Path::new("/tmp/named"), &mut problems);
        assert!(problems.iter().any(|line| line.contains("facts")));
    }
}
