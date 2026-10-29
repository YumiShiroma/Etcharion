//! `conformance/`: cases that check the program against a source of truth.
//!
//! A case is a directory with a `case.json`: an input, an operation, and what
//! the operation must produce. Two links keep it honest: a requirement with no
//! case is reported as open, and a case that names a requirement must name one
//! that exists.
//!
//! Nothing downloaded from a standards body is committed. An external artifact
//! is declared in `conformance/external/manifest.json` with its URL and hash,
//! fetched into `target/conformance/`, and used from there.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::workspace_root;

/// Where downloaded artifacts live, relative to the repository root.
const EXTERNAL_ROOT: &str = "target/conformance";

/// One case, as read from `conformance/cases/<id>/case.json`.
pub(crate) struct Case {
    /// Directory name and `id` must agree.
    pub(crate) id: String,
    /// `info` or `dfm`.
    pub(crate) operation: String,
    /// Input path, relative to the repository root.
    pub(crate) input: String,
    /// What the run must produce: `facts` or `parse`.
    pub(crate) expect: String,
    /// Expected projection for `facts`.
    pub(crate) expected_file: Option<String>,
    /// Expected object count for `parse`.
    pub(crate) objects: Option<u64>,
    /// Expected unsupported-command count for `parse`.
    pub(crate) unsupported: Option<u64>,
    /// Expected unknown-macro count for `parse`.
    pub(crate) unknown_macros: Option<u64>,
    /// Expected layer kinds for `parse`, in file order.
    pub(crate) layers: Vec<String>,
    /// Expected layer sides for `parse`, in file order.
    pub(crate) sides: Vec<String>,
    /// Expected drill count for `parse`.
    pub(crate) drills: Option<u64>,
    /// Expected number of distinct drill tools for `parse`.
    pub(crate) drill_tools: Option<u64>,
    /// Expected number of routed slots for `parse`.
    pub(crate) drill_slots: Option<u64>,
    /// Why the case is known to be incomplete, if it is.
    pub(crate) known_gap: Option<String>,
    /// Board file for a `kicad-drc` case.
    pub(crate) board: Option<String>,
    /// KiCad violation type the case expects to see, or not see.
    pub(crate) kicad: Option<(String, bool)>,
    /// Our rule the case expects to see, or not see.
    pub(crate) etcharion: Option<(String, bool)>,
    /// `rule` expectation: id, whether it must appear, measured and limit.
    pub(crate) rule: Option<(String, bool, Option<i64>, Option<i64>)>,
    /// Requirements this case exercises.
    pub(crate) requires: Vec<String>,
}

/// Every case, without validating the tree.
pub(crate) fn cases() -> Result<Vec<Case>, String> {
    load_cases(&workspace_root())
}

/// Validates every case and the tree's licences. No binary needed.
pub(crate) fn check_cases() -> Result<(), String> {
    let root = workspace_root();
    let cases = load_cases(&root)?;
    let requirements = requirement_ids(&root)?;
    let external = external_roots(&root)?;
    let mut problems = Vec::new();
    let mut ids = BTreeSet::new();

    for case in &cases {
        if !ids.insert(case.id.clone()) {
            problems.push(format!("conformance: duplicate case `{}`", case.id));
        }
        let source = case.board.as_deref().unwrap_or(case.input.as_str());
        if !input_ok(&root, source, &external) {
            problems.push(format!(
                "conformance: `{}` source {source} is neither a file nor a declared artifact",
                case.id
            ));
        }
        if case.expect == "facts"
            && !case
                .expected_file
                .as_deref()
                .is_some_and(|file| root.join(file).is_file())
        {
            problems.push(format!(
                "conformance: `{}` expected file is missing",
                case.id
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
    }

    problems.extend(check_tree(&root)?);
    if !problems.is_empty() {
        for problem in &problems {
            eprintln!("{problem}");
        }
        return Err(format!("conformance: {} problem(s)", problems.len()));
    }
    let gaps = cases.iter().filter(|case| case.known_gap.is_some()).count();
    println!(
        "conformance: {} cases ({} known gaps), {} requirement links",
        cases.len(),
        gaps,
        cases.iter().map(|case| case.requires.len()).sum::<usize>()
    );
    Ok(())
}

/// Downloads and unpacks every artifact in the manifest, checking its hash.
pub(crate) fn fetch(force: bool) -> Result<(), String> {
    let root = workspace_root();
    for artifact in artifacts(&root)? {
        let target = root.join(&artifact.unpack);
        if target.exists() && !force {
            println!("{}: present", artifact.id);
            continue;
        }
        let downloads = root.join(EXTERNAL_ROOT).join("downloads");
        std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
        let archive = downloads.join(format!("{}.{}", artifact.id, artifact.archive));
        println!("{}: downloading", artifact.id);
        let status = Command::new("curl")
            .args(["-fsSL", "--max-time", "180", "-o"])
            .arg(&archive)
            .arg(&artifact.url)
            .status()
            .map_err(|error| format!("conformance: curl: {error}"))?;
        if !status.success() {
            return Err(format!("conformance: cannot download {}", artifact.url));
        }
        let digest = sha256(&archive)?;
        if digest != artifact.sha256 {
            return Err(format!(
                "conformance: {} has hash {digest}, manifest says {}",
                artifact.id, artifact.sha256
            ));
        }
        std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;
        let status = Command::new("unzip")
            .args(["-q", "-o"])
            .arg(&archive)
            .arg("-d")
            .arg(&target)
            .status()
            .map_err(|error| format!("conformance: unzip: {error}"))?;
        if !status.success() {
            return Err(format!("conformance: cannot unpack {}", archive.display()));
        }
        let _ = std::fs::remove_file(&archive);
        println!("{}: ready at {}", artifact.id, target.display());
    }
    Ok(())
}

/// Runs every case against the built binary and compares the outcome.
pub(crate) fn run_cases(only: Option<&str>) -> Result<(), String> {
    let root = workspace_root();
    let app = root.join("target/debug/etcharion-app");
    if !app.is_file() {
        return Err("conformance: build the app first: cargo build -p etcharion-app".to_owned());
    }
    let cases = load_cases(&root)?;
    let selected = cases
        .iter()
        // External cases need KiCad and run under `--external`.
        .filter(|case| case.operation != "kicad-drc")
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
        if !root.join(&case.input).exists() {
            println!(
                "{}: skipped, run `cargo xtask conformance --fetch`",
                case.id
            );
            continue;
        }
        let output = Command::new(&app)
            .arg(&case.operation)
            .arg(root.join(&case.input))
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
        let differences = match case.expect.as_str() {
            "parse" => compare_parse(case, &actual),
            "rule" => compare_rule(case, &actual),
            _ => compare_facts(&root, case, &actual),
        };
        let gap = case
            .known_gap
            .as_deref()
            .map(|reason| format!(" (known gap: {reason})"))
            .unwrap_or_default();
        if differences.is_empty() {
            println!("{}: matches{gap}", case.id);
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

/// Runs the external cases: KiCad's DRC and this port's DFM on the same board.
///
/// KiCad reads `.kicad_pcb`, this port reads Gerber, so the case is built as
/// "one board, two views": KiCad runs DRC on the board and exports the
/// fabrication set from it, and this port checks that set. Both engines then
/// describe the same copper.
pub(crate) fn run_external(only: Option<&str>) -> Result<(), String> {
    let root = workspace_root();
    let app = root.join("target/debug/etcharion-app");
    if !app.is_file() {
        return Err("conformance: build the app first: cargo build -p etcharion-app".to_owned());
    }
    if Command::new("kicad-cli").arg("version").output().is_err() {
        return Err(
            "conformance: kicad-cli is not installed; the external cases need KiCad 8 or newer"
                .to_owned(),
        );
    }
    let cases = load_cases(&root)?;
    let selected = cases
        .iter()
        .filter(|case| case.operation == "kicad-drc")
        .filter(|case| only.is_none_or(|id| case.id == id))
        .collect::<Vec<_>>();
    if selected.is_empty() {
        return Err("conformance: no external case to run".to_owned());
    }

    let mut failures = 0;
    for case in &selected {
        let board = root.join(case.board.as_deref().unwrap_or_default());
        let run = root.join("target/conformance/run").join(&case.id);
        let _ = std::fs::remove_dir_all(&run);
        std::fs::create_dir_all(&run).map_err(|error| error.to_string())?;

        let drc = Command::new("kicad-cli")
            .args(["pcb", "drc", "--format", "json", "-o"])
            .arg(run.join("drc.json"))
            .arg(&board)
            .output()
            .map_err(|error| format!("conformance: kicad-cli: {error}"))?;
        if !drc.status.success() {
            println!("{}: kicad-cli failed", case.id);
            failures += 1;
            continue;
        }
        let report: Value = std::fs::read_to_string(run.join("drc.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null);
        let violations = report["violations"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|violation| violation["type"].as_str().map(str::to_owned))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let fabrication = run.join("fab");
        std::fs::create_dir_all(&fabrication).map_err(|error| error.to_string())?;
        for export in [vec!["gerbers"], vec!["drill"]] {
            let status = Command::new("kicad-cli")
                .args(["pcb", "export"])
                .args(&export)
                .arg("-o")
                .arg(&fabrication)
                .arg(&board)
                .output()
                .map_err(|error| format!("conformance: kicad-cli: {error}"))?;
            if !status.status.success() {
                println!("{}: kicad-cli export {} failed", case.id, export[0]);
                failures += 1;
            }
        }
        let dfm = Command::new(&app)
            .arg("dfm")
            .arg(&fabrication)
            .arg("--json")
            .output()
            .map_err(|error| format!("conformance: cannot run the app: {error}"))?;
        let report: Value = serde_json::from_slice(&dfm.stdout).unwrap_or(Value::Null);
        let rules = report["findings"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|finding| finding["rule"].as_str().map(str::to_owned))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let mut differences = Vec::new();
        if let Some((kind, present)) = &case.kicad {
            let found = violations.iter().any(|violation| violation == kind);
            if found != *present {
                differences.push(format!(
                    "KiCad reported `{kind}`: {found}, expected {present}"
                ));
            }
        }
        if let Some((rule, present)) = &case.etcharion {
            let found = rules.iter().any(|found| found == rule);
            if found != *present {
                differences.push(format!(
                    "this port reported `{rule}`: {found}, expected {present}"
                ));
            }
        }
        if differences.is_empty() {
            println!("{}: both engines agree", case.id);
        } else {
            failures += 1;
            for difference in &differences {
                println!("{}: {difference}", case.id);
            }
        }
    }

    if failures > 0 {
        Err(format!("conformance: {failures} external case(s) differ"))
    } else {
        println!("conformance: {} external case(s) agree", selected.len());
        Ok(())
    }
}

/// Compares the reporter's own JSON with the expectations of a `parse` case.
fn compare_parse(case: &Case, actual: &Value) -> Vec<String> {
    let mut differences = Vec::new();
    let mut expect = |key: &str, wanted: Option<u64>| {
        let Some(wanted) = wanted else {
            return;
        };
        let found = actual[key].as_u64().unwrap_or(u64::MAX);
        if found != wanted {
            differences.push(format!("{key}: expected {wanted}, got {found}"));
        }
    };
    expect("object_count", case.objects);
    expect("unsupported_commands", case.unsupported);
    expect("unknown_macros", case.unknown_macros);
    expect("drill_count", case.drills);
    expect("drill_tools", case.drill_tools);
    expect("drill_slots", case.drill_slots);
    let layers = actual["layers"].as_array().cloned().unwrap_or_default();
    if !case.layers.is_empty() {
        let found = layers
            .iter()
            .filter_map(|layer| layer["kind"].as_str())
            .collect::<Vec<_>>();
        let wanted = case.layers.iter().map(String::as_str).collect::<Vec<_>>();
        if found != wanted {
            differences.push(format!("layers: expected {wanted:?}, got {found:?}"));
        }
    }
    if !case.sides.is_empty() {
        let found = layers
            .iter()
            .filter_map(|layer| layer["side"].as_str())
            .collect::<Vec<_>>();
        let wanted = case.sides.iter().map(String::as_str).collect::<Vec<_>>();
        if found != wanted {
            differences.push(format!("sides: expected {wanted:?}, got {found:?}"));
        }
    }
    differences
}

/// Checks that a rule fires, or stays quiet, with the numbers the profile has.
fn compare_rule(case: &Case, actual: &Value) -> Vec<String> {
    let Some((rule, present, measured, limit)) = &case.rule else {
        return vec!["rule case without a rule".to_owned()];
    };
    let findings = actual["findings"].as_array().cloned().unwrap_or_default();
    let found = findings
        .iter()
        .find(|finding| finding["rule"].as_str() == Some(rule.as_str()));
    match (found, present) {
        (Some(finding), true) => {
            let mut differences = Vec::new();
            if let Some(wanted) = measured {
                let got = finding["measured_nm"].as_i64().unwrap_or(-1);
                if got != *wanted {
                    differences.push(format!("{rule} measured {got}, expected {wanted}"));
                }
            }
            if let Some(wanted) = limit {
                let got = finding["limit_nm"].as_i64().unwrap_or(-1);
                if got != *wanted {
                    differences.push(format!("{rule} limit {got}, expected {wanted}"));
                }
            }
            differences
        }
        (Some(_), false) => vec![format!("{rule} fires, expected silence")],
        (None, true) => vec![format!("{rule} is silent, expected a finding")],
        (None, false) => Vec::new(),
    }
}

/// Compares a projected report with the committed expectation.
fn compare_facts(root: &Path, case: &Case, actual: &Value) -> Vec<String> {
    let Some(file) = &case.expected_file else {
        return vec!["facts case without an expected file".to_owned()];
    };
    let path = root.join(file);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return vec![format!("cannot read {}", path.display())];
    };
    let expected: Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(error) => return vec![format!("{}: {error}", path.display())],
    };
    let mut projected = match case.operation.as_str() {
        "dfm" => crate::legacy::project_dfm(actual),
        _ => crate::legacy::project_info(actual),
    };
    crate::legacy::drop_unmeasured(&expected, &mut projected);
    crate::legacy::compare_facts(&expected, &projected)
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
        if let Some(case) = case_of(&value, &name, &mut problems) {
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

/// A JSON array of strings, empty when the field is absent.
fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Builds one case, recording every problem with it.
fn case_of(value: &Value, name: &str, problems: &mut Vec<String>) -> Option<Case> {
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
    let (Some(operation), Some(expect)) =
        (string(&["operation", "kind"]), string(&["expect", "kind"]))
    else {
        problems.push(format!(
            "conformance: `{name}` needs operation.kind and expect.kind"
        ));
        return None;
    };
    if !matches!(operation.as_str(), "info" | "dfm" | "kicad-drc") {
        problems.push(format!("conformance: `{name}` has operation `{operation}`"));
    }
    if !matches!(expect.as_str(), "facts" | "parse" | "verdict" | "rule") {
        problems.push(format!("conformance: `{name}` has expectation `{expect}`"));
    }
    if expect == "facts" && string(&["expect", "file"]).is_none() {
        problems.push(format!("conformance: `{name}` has no expected file"));
    }
    let board = string(&["operation", "board"]);
    if operation == "kicad-drc" && board.is_none() {
        problems.push(format!("conformance: `{name}` has no board"));
    }
    let side = |key: &str, name: &str| {
        let node = &value["expect"][key];
        node.as_object().map(|_| {
            let reported = node["present"].as_bool().unwrap_or(true);
            (name.to_owned(), reported)
        })
    };
    let kicad = side(
        "kicad",
        value["expect"]["kicad"]["type"]
            .as_str()
            .unwrap_or_default(),
    );
    let etcharion = side(
        "etcharion",
        value["expect"]["etcharion"]["rule"]
            .as_str()
            .unwrap_or_default(),
    );
    if expect == "verdict" && (kicad.is_none() || etcharion.is_none()) {
        problems.push(format!(
            "conformance: `{name}` needs expect.kicad and expect.etcharion"
        ));
    }
    let rule = value["expect"]["rule"].as_str().map(|rule| {
        (
            rule.to_owned(),
            value["expect"]["present"].as_bool().unwrap_or(true),
            value["expect"]["measured_nm"].as_i64(),
            value["expect"]["limit_nm"].as_i64(),
        )
    });
    if expect == "rule" && rule.is_none() {
        problems.push(format!("conformance: `{name}` has no rule id"));
    }
    let input = string(&["operation", "input"]).unwrap_or_default();
    let requires = value["requires"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    Some(Case {
        id,
        operation,
        input,
        expect,
        expected_file: string(&["expect", "file"]),
        objects: value["expect"]["objects"].as_u64(),
        unsupported: value["expect"]["unsupported_commands"].as_u64(),
        unknown_macros: value["expect"]["unknown_macros"].as_u64(),
        layers: strings(&value["expect"]["layers"]),
        sides: strings(&value["expect"]["sides"]),
        drills: value["expect"]["drills"].as_u64(),
        drill_tools: value["expect"]["drill_tools"].as_u64(),
        drill_slots: value["expect"]["drill_slots"].as_u64(),
        known_gap: value["known_gap"].as_str().map(str::to_owned),
        board,
        kicad,
        etcharion,
        rule,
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

/// One artifact the manifest declares.
struct Artifact {
    id: String,
    url: String,
    sha256: String,
    archive: String,
    unpack: String,
}

/// Reads the external manifest.
fn artifacts(root: &Path) -> Result<Vec<Artifact>, String> {
    let path = root.join("conformance/external/manifest.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("conformance: cannot read {}: {error}", path.display()))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| format!("conformance: {}: {error}", path.display()))?;
    let mut artifacts = Vec::new();
    for entry in value["artifacts"].as_array().into_iter().flatten() {
        let Some(id) = entry["id"].as_str() else {
            continue;
        };
        let (Some(url), Some(sha256), Some(unpack)) = (
            entry["url"].as_str(),
            entry["sha256"].as_str(),
            entry["unpack"].as_str(),
        ) else {
            return Err(format!("conformance: artifact `{id}` is incomplete"));
        };
        if !sha256
            .chars()
            .all(|character| character.is_ascii_hexdigit())
            || sha256.len() != 64
        {
            return Err(format!("conformance: artifact `{id}` has a bad hash"));
        }
        artifacts.push(Artifact {
            id: id.to_owned(),
            url: url.to_owned(),
            sha256: sha256.to_owned(),
            archive: entry["archive"].as_str().unwrap_or("zip").to_owned(),
            unpack: unpack.to_owned(),
        });
    }
    Ok(artifacts)
}

/// Directories the manifest unpacks into.
fn external_roots(root: &Path) -> Result<Vec<String>, String> {
    Ok(artifacts(root)?
        .into_iter()
        .map(|artifact| artifact.unpack)
        .collect())
}

/// An input is either in the tree or inside a declared artifact directory.
fn input_ok(root: &Path, input: &str, external: &[String]) -> bool {
    if external
        .iter()
        .any(|prefix| input.starts_with(prefix.as_str()))
    {
        return true;
    }
    root.join(input).exists()
}

/// The SHA-256 of a file, through `sha256sum`.
fn sha256(path: &Path) -> Result<String, String> {
    let output = Command::new("sha256sum")
        .arg(path)
        .output()
        .map_err(|error| format!("conformance: sha256sum: {error}"))?;
    if !output.status.success() {
        return Err(format!("conformance: cannot hash {}", path.display()));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.split_whitespace()
        .next()
        .map(str::to_owned)
        .ok_or_else(|| "conformance: sha256sum printed nothing".to_owned())
}

/// Refuses documents and archives in the tracked data directories.
///
/// A specification or a test corpus may be downloaded, but not redistributed:
/// the tree holds links and hashes, not files.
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
        let case = case_of(&value, "named", &mut problems);
        assert!(case.is_some());
        assert!(problems.iter().any(|line| line.contains("disagrees")));
    }

    #[test]
    fn a_parse_expectation_needs_no_expected_file() {
        let value = serde_json::json!({
            "id": "named",
            "operation": {"kind": "info", "input": "target/conformance/x/a.gbr"},
            "expect": {"kind": "parse", "unsupported_commands": 6}
        });
        let mut problems = Vec::new();
        let case = case_of(&value, "named", &mut problems).expect("case");
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(case.unsupported, Some(6));
        assert!(case.expected_file.is_none());
    }

    #[test]
    fn an_input_outside_the_tree_needs_a_declared_artifact() {
        let external = vec!["target/conformance/ucamco-gerber".to_owned()];
        assert!(input_ok(
            Path::new("/nonexistent"),
            "target/conformance/ucamco-gerber/a.gbr",
            &external
        ));
        assert!(!input_ok(
            Path::new("/nonexistent"),
            "target/conformance/other/a.gbr",
            &external
        ));
    }

    #[test]
    fn a_verdict_case_reads_both_sides() {
        let value = serde_json::json!({
            "id": "kicad-clearance-clean",
            "operation": {"kind": "kicad-drc", "board": "conformance/cases/kicad-clearance-clean/board.kicad_pcb"},
            "expect": {
                "kind": "verdict",
                "kicad": {"type": "clearance", "present": false},
                "etcharion": {"rule": "copper.spacing", "present": false}
            }
        });
        let mut problems = Vec::new();
        let case = case_of(&value, "kicad-clearance-clean", &mut problems).expect("case");
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(case.kicad, Some(("clearance".to_owned(), false)));
        assert_eq!(case.etcharion, Some(("copper.spacing".to_owned(), false)));
        assert!(case.board.is_some());
    }

    #[test]
    fn a_rule_expectation_checks_presence_and_numbers() {
        let mut case = Case {
            id: "c".to_owned(),
            operation: "dfm".to_owned(),
            input: String::new(),
            expect: "rule".to_owned(),
            expected_file: None,
            objects: None,
            unsupported: None,
            unknown_macros: None,
            layers: Vec::new(),
            sides: Vec::new(),
            drills: None,
            drill_tools: None,
            drill_slots: None,
            known_gap: None,
            board: None,
            kicad: None,
            etcharion: None,
            rule: Some((
                "copper.trace_width".to_owned(),
                true,
                Some(80_000),
                Some(100_000),
            )),
            requires: Vec::new(),
        };
        let report = serde_json::json!({"findings": [
            {"rule": "copper.trace_width", "measured_nm": 80000, "limit_nm": 100000}
        ]});
        assert!(compare_rule(&case, &report).is_empty());
        case.rule = Some(("copper.trace_width".to_owned(), false, None, None));
        assert_eq!(compare_rule(&case, &report).len(), 1);
    }

    #[test]
    fn a_parse_comparison_reports_each_mismatch() {
        let case = Case {
            id: "c".to_owned(),
            operation: "info".to_owned(),
            input: String::new(),
            expect: "parse".to_owned(),
            expected_file: None,
            objects: Some(8),
            unsupported: Some(0),
            unknown_macros: Some(0),
            layers: Vec::new(),
            sides: Vec::new(),
            drills: None,
            drill_tools: None,
            drill_slots: None,
            known_gap: None,
            board: None,
            kicad: None,
            etcharion: None,
            rule: None,
            requires: Vec::new(),
        };
        let actual = serde_json::json!({
            "object_count": 8, "unsupported_commands": 3, "unknown_macros": 0
        });
        let differences = compare_parse(&case, &actual);
        assert_eq!(differences.len(), 1);
        assert!(differences[0].contains("unsupported_commands"));
    }
}
