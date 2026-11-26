//! `standards/`: fabrication requirements as data, with a source.
//!
//! The project cannot buy IPC-2221B or IPC-A-600 and must not redistribute their
//! text, so a requirement here is an identifier, a limit, a unit and a source
//! reference — never a quoted clause. The checker enforces that shape, keeps the
//! identifiers unique, and ties every limit a profile uses back to the
//! requirement that justifies it, so a profile cannot drift from its citation.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::workspace_root;

/// Source classes, in the order the matrix reports them.
const KINDS: [&str; 3] = ["public", "fabricator", "own"];
/// Units a limit may carry.
const UNITS: [&str; 4] = ["count", "mm", "ratio", "layers"];
/// Kinds a limit may be.
const LIMIT_KINDS: [&str; 4] = ["minimum", "maximum", "exact", "range"];

/// One requirement, as read from `standards/`.
pub(crate) struct Requirement {
    /// Dotted identifier, unique across the directory.
    pub id: String,
    /// Source class.
    pub kind: String,
    /// `profile` link, when the requirement is a numeric limit a profile uses.
    pub profile: Option<(String, String)>,
    /// Whether a person compared the value with the source.
    pub checked: bool,
    /// Whether a conformance case covers it.
    pub covered: bool,
    /// Cases named by the requirement.
    pub cases: Vec<String>,
    /// Limit unit.
    pub unit: String,
    /// Limit kind.
    pub limit_kind: String,
    /// Limit value; nanometres for millimetres by the time it is compared.
    pub value: f64,
    /// Name of the document the requirement comes from.
    pub source_name: String,
    /// Revision of that document.
    pub source_revision: String,
    /// Clause inside it, when the source has one.
    pub clause: Option<String>,
}

/// Every requirement, without running the profile checks.
pub(crate) fn requirements() -> Result<Vec<Requirement>, String> {
    load_requirements(&workspace_root())
}

/// Checks every document under `standards/` and the profile links.
pub(crate) fn check_standards() -> Result<(), String> {
    let root = workspace_root();
    let requirements = load_requirements(&root)?;
    let cases = case_ids(&root);
    let mut problems = Vec::new();
    let mut ids = BTreeSet::new();

    for requirement in &requirements {
        if !ids.insert(requirement.id.clone()) {
            problems.push(format!("standards: duplicate id `{}`", requirement.id));
        }
        if requirement.covered
            && !requirement
                .cases
                .iter()
                .any(|case| cases.contains(case.as_str()))
        {
            problems.push(format!(
                "standards: `{}` is covered but names no existing case",
                requirement.id
            ));
        }
    }

    problems.extend(check_profiles(&root, &requirements)?);
    if !problems.is_empty() {
        for problem in &problems {
            eprintln!("{problem}");
        }
        return Err(format!("standards: {} problem(s)", problems.len()));
    }

    report(&requirements);
    Ok(())
}

/// Prints the summary the coverage matrix is built from.
fn report(requirements: &[Requirement]) {
    let mut by_kind = BTreeMap::new();
    let mut covered = 0;
    let mut checked = 0;
    for requirement in requirements {
        *by_kind.entry(requirement.kind.clone()).or_insert(0) += 1;
        if requirement.covered {
            covered += 1;
        }
        if requirement.checked {
            checked += 1;
        }
    }
    let kinds = KINDS
        .iter()
        .map(|kind| format!("{kind} {}", by_kind.get(*kind).copied().unwrap_or(0)))
        .collect::<Vec<_>>()
        .join(", ");
    println!(
        "standards: {} requirements ({kinds}), {covered} covered by a case, {checked} checked against the source",
        requirements.len()
    );
    let open = requirements
        .iter()
        .filter(|requirement| !requirement.covered)
        .map(|requirement| requirement.id.as_str())
        .collect::<Vec<_>>();
    if !open.is_empty() {
        println!("standards: {} open: {}", open.len(), open.join(", "));
    }
}

/// Reads every document except the schema and validates the fields.
fn load_requirements(root: &Path) -> Result<Vec<Requirement>, String> {
    let directory = root.join("standards");
    let mut files = Vec::new();
    collect(&directory, &mut files)?;
    files.sort();

    let mut requirements = Vec::new();
    let mut problems = Vec::new();
    for file in files {
        if file.file_name().and_then(|name| name.to_str()) == Some("schema.json") {
            continue;
        }
        let text = std::fs::read_to_string(&file)
            .map_err(|error| format!("standards: cannot read {}: {error}", file.display()))?;
        let document: Value = serde_json::from_str(&text)
            .map_err(|error| format!("standards: {}: {error}", file.display()))?;
        let name = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .display()
            .to_string();
        validate_document(&document, &name, &mut problems);

        let Some(list) = document["requirements"].as_array() else {
            continue;
        };
        for entry in list {
            match requirement_of(entry, &name) {
                Ok(requirement) => requirements.push(requirement),
                Err(problem) => problems.push(problem),
            }
        }
    }
    if !problems.is_empty() {
        for problem in &problems {
            eprintln!("{problem}");
        }
        return Err(format!("standards: {} problem(s)", problems.len()));
    }
    Ok(requirements)
}

/// Validates the document header: title and a usable source.
fn validate_document(document: &Value, name: &str, problems: &mut Vec<String>) {
    if document["document"]["title"]
        .as_str()
        .is_none_or(str::is_empty)
    {
        problems.push(format!("standards: {name}: missing document.title"));
    }
    if !is_source(&document["document"]["source"]) {
        problems.push(format!("standards: {name}: bad document.source"));
    }
}

/// Builds one requirement, collecting every problem with it.
fn requirement_of(entry: &Value, name: &str) -> Result<Requirement, String> {
    let mut problems = Vec::new();
    let id = entry["id"].as_str().unwrap_or_default().to_owned();
    if !valid_id(&id) {
        problems.push(format!("standards: {name}: bad id `{id}`"));
    }
    if entry["title"].as_str().is_none_or(str::is_empty) {
        problems.push(format!("standards: {name}: `{id}` has no title"));
    }
    let kind = entry["kind"].as_str().unwrap_or_default().to_owned();
    if !KINDS.contains(&kind.as_str()) {
        problems.push(format!("standards: {name}: `{id}` has kind `{kind}`"));
    }
    let source = &entry["source"];
    if !is_source(source) {
        problems.push(format!("standards: {name}: `{id}` has a bad source"));
    } else if source["kind"].as_str() != Some(kind.as_str()) {
        problems.push(format!(
            "standards: {name}: `{id}` kind `{kind}` disagrees with its source"
        ));
    }
    problems.extend(validate_limit(&entry["limit"], name, &id));

    let cases = entry["verified_by"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let status = entry["status"].as_str().unwrap_or_default();
    if status != "open" && status != "covered" {
        problems.push(format!("standards: {name}: `{id}` has status `{status}`"));
    }
    if status == "covered" && cases.is_empty() {
        problems.push(format!(
            "standards: {name}: `{id}` is covered but lists no case"
        ));
    }
    if status == "open" && !cases.is_empty() {
        problems.push(format!(
            "standards: {name}: `{id}` is open but names a case"
        ));
    }
    // A `profile` key that exists but lacks `id` or `field` used to be skipped
    // silently: `and_then` turned it into "no link", and the profile it meant
    // to cite was never compared. Present means well-formed.
    let profile = match entry.get("profile") {
        None => None,
        Some(profile) => match (profile["id"].as_str(), profile["field"].as_str()) {
            (Some(id), Some(field)) if !id.is_empty() && !field.is_empty() => {
                Some((id.to_owned(), field.to_owned()))
            }
            _ => {
                problems.push(format!(
                    "standards: {name}: `{id}` has a profile link without id or field"
                ));
                None
            }
        },
    };
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(Requirement {
        id,
        kind,
        profile,
        checked: source["checked"].as_bool().unwrap_or(false),
        covered: status == "covered",
        cases,
        unit: entry["limit"]["unit"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        limit_kind: entry["limit"]["kind"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        value: entry["limit"]["value"].as_f64().unwrap_or(f64::NAN),
        source_name: source["name"].as_str().unwrap_or_default().to_owned(),
        source_revision: source["revision"].as_str().unwrap_or_default().to_owned(),
        clause: source["clause"].as_str().map(str::to_owned),
    })
}

/// A source needs a class, a name, a revision, an https url and a check flag.
fn is_source(source: &Value) -> bool {
    let string = |key: &str| source[key].as_str().is_some_and(|value| !value.is_empty());
    string("kind")
        && KINDS.contains(&source["kind"].as_str().unwrap_or_default())
        && string("name")
        && string("revision")
        && source["url"]
            .as_str()
            .is_some_and(|url| url.starts_with("https://"))
        && source["checked"].is_boolean()
}

/// A limit needs a value, a known unit and a known kind.
fn validate_limit(limit: &Value, name: &str, id: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let unit = limit["unit"].as_str().unwrap_or_default();
    let kind = limit["kind"].as_str().unwrap_or_default();
    if !UNITS.contains(&unit) {
        problems.push(format!("standards: {name}: `{id}` has unit `{unit}`"));
    }
    if !LIMIT_KINDS.contains(&kind) {
        problems.push(format!("standards: {name}: `{id}` has limit kind `{kind}`"));
    }
    let numeric = limit["value"].as_f64().is_some()
        || limit["value"]
            .as_array()
            .is_some_and(|values| values.iter().all(Value::is_number));
    if !numeric {
        problems.push(format!("standards: {name}: `{id}` has no numeric limit"));
    }
    problems
}

/// Every profile link resolves against the conformance fixture, and every
/// fixture's map points back at it.
///
/// No profile ships in the binary any more; these files are explicit inputs a
/// conformance case passes with `--profile`, so the citation still has a value
/// to check without becoming a built-in.
fn check_profiles(root: &Path, requirements: &[Requirement]) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    let mut fields = BTreeSet::new();

    for requirement in requirements {
        let Some((profile_id, field)) = &requirement.profile else {
            continue;
        };
        if !fields.insert((profile_id.clone(), field.clone())) {
            problems.push(format!(
                "standards: `{profile_id}` field `{field}` has two requirements"
            ));
        }
        let path = root.join(format!("conformance/profiles/{profile_id}.json"));
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                problems.push(format!(
                    "standards: `{}` points at {}: {error}",
                    requirement.id,
                    path.display()
                ));
                continue;
            }
        };
        let profile: Value = serde_json::from_str(&text)
            .map_err(|error| format!("standards: {}: {error}", path.display()))?;
        if profile[field.as_str()].is_null() {
            problems.push(format!(
                "standards: `{}` names `{profile_id}.{field}`, which does not exist",
                requirement.id
            ));
            continue;
        }
        problems.extend(compare_limit(&profile, requirement, field));
    }

    for entry in std::fs::read_dir(root.join("conformance/profiles"))
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let profile: Value = serde_json::from_str(&text)
            .map_err(|error| format!("standards: {}: {error}", path.display()))?;
        let Some(id) = profile["id"].as_str() else {
            continue;
        };
        let Some(mapped) = profile.get("requirements").and_then(Value::as_object) else {
            problems.push(format!("standards: `{id}` has no requirements map"));
            continue;
        };
        for (field, name) in mapped {
            let name = name.as_str().unwrap_or_default();
            let Some(found) = requirements.iter().find(|item| item.id == name) else {
                problems.push(format!(
                    "standards: `{id}` maps `{field}` to `{name}`, which does not exist"
                ));
                continue;
            };
            if found.profile.as_ref() != Some(&(id.to_owned(), field.clone())) {
                problems.push(format!(
                    "standards: `{id}.{field}` names `{name}`, but that requirement links elsewhere"
                ));
            }
        }
    }
    Ok(problems)
}

/// Compares a requirement's limit with the profile value it justifies.
fn compare_limit(profile: &Value, requirement: &Requirement, field: &str) -> Vec<String> {
    if requirement.limit_kind == "range" {
        return Vec::new();
    }
    let actual = profile[field].as_f64().unwrap_or(f64::NAN);
    let (expected, tolerance) = if requirement.unit == "mm" {
        (requirement.value * 1_000_000.0, 0.5)
    } else {
        (requirement.value, 1e-9)
    };
    if (actual - expected).abs() > tolerance {
        return vec![format!(
            "standards: `{}` says {expected}, profile `{field}` has {actual}",
            requirement.id
        )];
    }
    Vec::new()
}

/// Every case directory name under `conformance/cases`.
fn case_ids(root: &Path) -> BTreeSet<String> {
    let directory = root.join("conformance/cases");
    let mut ids = BTreeSet::new();
    let Ok(entries) = std::fs::read_dir(directory) else {
        return ids;
    };
    for entry in entries.filter_map(Result::ok) {
        if entry.path().is_dir()
            && let Some(name) = entry.file_name().to_str()
        {
            ids.insert(name.to_owned());
        }
    }
    ids
}

/// Recursively collects JSON files.
fn collect(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    if !directory.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(directory).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files)?;
        } else if path.extension().and_then(|value| value.to_str()) == Some("json") {
            files.push(path);
        }
    }
    Ok(())
}

/// `a.b-c.d` — lowercase, digits, dots and dashes.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.starts_with(|character: char| {
            character.is_ascii_lowercase() || character.is_ascii_digit()
        })
        && id.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '.'
                || character == '-'
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_are_dotted_and_lowercase() {
        assert!(valid_id("jlcpcb.trace-width.1-2.1oz"));
        assert!(valid_id("gerber.x2-file-attributes"));
        assert!(!valid_id("JLC.1"));
        assert!(!valid_id(".leading"));
        assert!(!valid_id("a b"));
        assert!(!valid_id(""));
    }

    #[test]
    fn a_source_needs_a_class_and_an_https_url() {
        let good = serde_json::json!({
            "kind": "public", "name": "spec", "revision": "1",
            "url": "https://example.org", "checked": true
        });
        assert!(is_source(&good));
        let bad = serde_json::json!({
            "kind": "vendor", "name": "spec", "revision": "1",
            "url": "http://example.org", "checked": true
        });
        assert!(!is_source(&bad));
    }

    fn entry(extra: serde_json::Value) -> serde_json::Value {
        let mut value = serde_json::json!({
            "id": "jlc.x", "title": "x", "kind": "fabricator", "status": "open",
            "source": {
                "kind": "fabricator", "name": "capability", "revision": "1",
                "url": "https://example.org", "checked": false
            },
            "limit": {"unit": "mm", "kind": "minimum", "value": 0.1}
        });
        for (key, field) in extra.as_object().expect("object") {
            value[key] = field.clone();
        }
        value
    }

    #[test]
    fn a_profile_link_must_name_an_id_and_a_field() {
        let bad = entry(serde_json::json!({"profile": {"id": "jlcpcb"}}));
        let error = match requirement_of(&bad, "file") {
            Err(error) => error,
            Ok(_) => panic!("bad link was accepted"),
        };
        assert!(error.contains("profile link"));

        let good = entry(serde_json::json!({"profile": {"id": "jlcpcb", "field": "spacing_nm"}}));
        let requirement = requirement_of(&good, "file").expect("good link");
        assert_eq!(
            requirement.profile,
            Some(("jlcpcb".to_owned(), "spacing_nm".to_owned()))
        );
    }

    #[test]
    fn an_open_requirement_cannot_name_a_case() {
        let bad = entry(serde_json::json!({"verified_by": ["a-case"]}));
        let error = match requirement_of(&bad, "file") {
            Err(error) => error,
            Ok(_) => panic!("open requirement with a case was accepted"),
        };
        assert!(error.contains("open but names a case"));
    }

    #[test]
    fn a_millimetre_limit_is_compared_in_nanometres() {
        let requirement = Requirement {
            id: "x.y".to_owned(),
            kind: "fabricator".to_owned(),
            profile: Some(("jlcpcb".to_owned(), "spacing_nm".to_owned())),
            checked: false,
            covered: false,
            cases: Vec::new(),
            unit: "mm".to_owned(),
            limit_kind: "minimum".to_owned(),
            value: 0.09,
            source_name: String::new(),
            source_revision: String::new(),
            clause: None,
        };
        let profile = serde_json::json!({"spacing_nm": 90000});
        assert!(compare_limit(&profile, &requirement, "spacing_nm").is_empty());
        let wrong = serde_json::json!({"spacing_nm": 100000});
        assert_eq!(compare_limit(&wrong, &requirement, "spacing_nm").len(), 1);
    }
}
