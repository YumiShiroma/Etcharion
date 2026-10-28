//! Code shape: function length, file length and nesting depth.
//!
//! A file that grows past a screen and a function that grows past a page are
//! the two ways this repository previously lost its shape: `lib.rs` reached
//! 5 509 lines and `Shell::ui` 544. Both were found by a full review, months of
//! commits later.
//!
//! The limits are enforced by a ratchet. Existing offenders are listed in
//! `xtask/style-baseline.txt` with their current size; the check fails when one
//! of them grows, and it fails when a baseline entry is stale because the code
//! shrank — the baseline may only move down. New code may not be added to it.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// Longest function body, in lines.
pub(crate) const MAX_FUNCTION_LINES: usize = 120;
/// Longest file, in lines.
pub(crate) const MAX_FILE_LINES: usize = 1_000;
/// Deepest block nesting inside a function.
pub(crate) const MAX_DEPTH: usize = 7;

const BASELINE: &str = "xtask/style-baseline.txt";

/// What kind of measurement an entry records.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Function,
    File,
    Depth,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Function => "fn",
            Self::File => "file",
            Self::Depth => "depth",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "fn" => Some(Self::Function),
            "file" => Some(Self::File),
            "depth" => Some(Self::Depth),
            _ => None,
        }
    }
}

/// One measured item.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Measurement {
    path: String,
    kind: Kind,
    name: String,
    value: usize,
}

impl Measurement {
    fn is_over(&self) -> bool {
        match self.kind {
            Kind::Function => self.value > MAX_FUNCTION_LINES,
            Kind::File => self.value > MAX_FILE_LINES,
            Kind::Depth => self.value > MAX_DEPTH,
        }
    }

    fn noun(&self) -> &'static str {
        match self.kind {
            Kind::Depth => "",
            Kind::Function | Kind::File => " lines",
        }
    }

    fn limit(&self) -> usize {
        match self.kind {
            Kind::Function => MAX_FUNCTION_LINES,
            Kind::File => MAX_FILE_LINES,
            Kind::Depth => MAX_DEPTH,
        }
    }

    fn line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}",
            self.path,
            self.kind.as_str(),
            self.name,
            self.value
        )
    }
}

/// Runs `cargo xtask check-style`.
///
/// `update` rewrites the baseline from the current tree. It is the escape hatch
/// for a deliberate, reviewed change; the reviewer sees the baseline diff.
pub(crate) fn check_style(update: bool) -> Result<(), String> {
    let root = super::workspace_root();
    let mut measurements = Vec::new();
    for directory in ["crates", "xtask/src"] {
        collect(&root.join(directory), &root, &mut measurements)?;
    }
    measurements.sort();

    if update {
        let mut text = String::from(
            "# Code-shape baseline. May only move down; see `cargo xtask check-style`.\n\
             # path\tkind\tname\tvalue\n",
        );
        for measurement in measurements.iter().filter(|item| item.is_over()) {
            let _ = writeln!(text, "{}", measurement.line());
        }
        std::fs::write(root.join(BASELINE), text)
            .map_err(|error| format!("check-style: cannot write {BASELINE}: {error}"))?;
        println!(
            "check-style: baseline updated, {} entries",
            measurements.iter().filter(|item| item.is_over()).count()
        );
        return Ok(());
    }

    let baseline = read_baseline(&root.join(BASELINE))?;
    let mut violations = Vec::new();

    for measurement in &measurements {
        let key = (
            measurement.path.clone(),
            measurement.kind,
            measurement.name.clone(),
        );
        match baseline.get(&key) {
            Some(previous) if measurement.is_over() && measurement.value > *previous => {
                violations.push(format!(
                    "check-style: `{}` {} `{}` grew from {previous} to {}{} (limit {})",
                    measurement.path,
                    measurement.kind.as_str(),
                    measurement.name,
                    measurement.value,
                    measurement.noun(),
                    measurement.limit()
                ));
            }
            None if measurement.is_over() => {
                violations.push(format!(
                    "check-style: `{}` {} `{}` is {}{}, over the {} limit and not in the baseline",
                    measurement.path,
                    measurement.kind.as_str(),
                    measurement.name,
                    measurement.value,
                    measurement.noun(),
                    measurement.limit()
                ));
            }
            _ => {}
        }
    }

    for (key, previous) in &baseline {
        let current = measurements
            .iter()
            .find(|item| &(item.path.clone(), item.kind, item.name.clone()) == key)
            .map_or(0, |item| item.value);
        if current < *previous {
            violations.push(format!(
                "check-style: `{}` {} `{}` is {current} now, baseline says {previous}; lower the baseline",
                key.0,
                key.1.as_str(),
                key.2
            ));
        }
    }

    if violations.is_empty() {
        let files = measurements
            .iter()
            .filter(|item| item.kind == Kind::File)
            .count();
        let functions = measurements
            .iter()
            .filter(|item| item.kind == Kind::Function)
            .count();
        println!(
            "check-style: {files} files, {functions} functions, {} baselined offenders; limits {MAX_FUNCTION_LINES}/{MAX_FILE_LINES}/{MAX_DEPTH}",
            baseline.len()
        );
        Ok(())
    } else {
        Err(violations.join("\n"))
    }
}

fn read_baseline(path: &Path) -> Result<BTreeMap<(String, Kind, String), usize>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| {
        format!(
            "check-style: cannot read {}: {error}; run `cargo xtask check-style --update`",
            path.display()
        )
    })?;
    let mut entries = BTreeMap::new();
    for line in text.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split('\t');
        let (Some(path), Some(kind), Some(name), Some(value)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(format!("check-style: malformed baseline line `{line}`"));
        };
        let kind = Kind::parse(kind)
            .ok_or_else(|| format!("check-style: unknown kind `{kind}` in baseline"))?;
        let value: usize = value
            .parse()
            .map_err(|_| format!("check-style: `{value}` is not a number"))?;
        entries.insert((path.to_owned(), kind, name.to_owned()), value);
    }
    Ok(entries)
}

fn collect(dir: &Path, root: &Path, out: &mut Vec<Measurement>) -> Result<(), String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // `crates/*/tests` need not exist.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(format!(
                "check-style: cannot read {}: {error}",
                dir.display()
            ));
        }
    };
    for entry in entries {
        let entry = entry.map_err(|error| format!("check-style: {error}"))?;
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name == "target") {
                continue;
            }
            collect(&path, root, out)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            measure_file(&path, root, out)?;
        }
    }
    Ok(())
}

fn measure_file(path: &Path, root: &Path, out: &mut Vec<Measurement>) -> Result<(), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("check-style: cannot read {}: {error}", path.display()))?;
    let relative = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");

    out.push(Measurement {
        path: relative.clone(),
        kind: Kind::File,
        name: relative.clone(),
        value: text.lines().count(),
    });

    for shape in scan_functions(&text) {
        out.push(Measurement {
            path: relative.clone(),
            kind: Kind::Function,
            name: shape.name.clone(),
            value: shape.lines,
        });
        out.push(Measurement {
            path: relative.clone(),
            kind: Kind::Depth,
            name: shape.name,
            value: shape.depth,
        });
    }
    Ok(())
}

struct Shape {
    name: String,
    lines: usize,
    depth: usize,
}

/// Finds function bodies and measures them.
///
/// This is a brace counter, not a parser. It is deliberately simple: a Rust
/// parser would be a dependency, and the only input is this workspace. Braces
/// inside strings and comments cancel out in practice; nested `fn` items are
/// counted as part of their parent, which errs on the strict side.
fn scan_functions(text: &str) -> Vec<Shape> {
    let lines: Vec<&str> = text.lines().collect();
    let mut shapes = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let Some(name) = function_name(lines[index].trim_start()) else {
            index += 1;
            continue;
        };
        let mut depth = 0i32;
        let mut deepest = 0i32;
        let mut opened = false;
        let mut end = index;
        for (offset, line) in lines[index..].iter().enumerate() {
            for character in line.chars() {
                match character {
                    '{' => {
                        depth += 1;
                        opened = true;
                        deepest = deepest.max(depth);
                    }
                    '}' => depth -= 1,
                    _ => {}
                }
            }
            if opened && depth <= 0 {
                end = index + offset;
                break;
            }
        }
        shapes.push(Shape {
            name,
            lines: end - index + 1,
            depth: usize::try_from(deepest).unwrap_or(0),
        });
        index = end + 1;
    }
    shapes
}

fn function_name(line: &str) -> Option<String> {
    let rest = line
        .strip_prefix("pub(crate) ")
        .or_else(|| line.strip_prefix("pub(super) "))
        .or_else(|| line.strip_prefix("pub "))
        .or_else(|| line.strip_prefix("const "))
        .or_else(|| line.strip_prefix("async "))
        .or_else(|| line.strip_prefix("unsafe "))
        .or_else(|| line.strip_prefix("extern "))
        .unwrap_or(line);
    let rest = rest.strip_prefix("fn ")?;
    let name: String = rest
        .chars()
        .take_while(|character| character.is_alphanumeric() || *character == '_')
        .collect();
    if name.is_empty() { None } else { Some(name) }
}

/// `cargo xtask check-style --report` prints the longest items, for planning.
pub(crate) fn report_style() -> Result<(), String> {
    let root = super::workspace_root();
    let mut measurements = Vec::new();
    for directory in ["crates", "xtask/src"] {
        collect(&root.join(directory), &root, &mut measurements)?;
    }
    let mut functions: Vec<&Measurement> = measurements
        .iter()
        .filter(|item| item.kind == Kind::Function)
        .collect();
    functions.sort_by_key(|item| std::cmp::Reverse(item.value));
    for item in functions.iter().take(15) {
        println!("{:5}  {:<14} {}", item.value, item.name, item.path);
    }
    Ok(())
}
