//! The `glyphs` command: measure the glyphs an export draws.
//!
//! Some formats carry text as strokes and some name a font. A reader that has
//! only a name must draw the glyphs itself, and to draw them the way an
//! exporter does, the table has to be measured from an export rather than
//! invented.
//!
//! The command runs in two steps. The first measures: it takes a silkscreen
//! layer and a list of strings with the box each occupies, groups the strokes
//! of a string into characters and writes every character into one normalized
//! cell. The second merges those files, one per source, and prints the table in
//! the order the sources are given, so a measured character beats a borrowed
//! one.

mod measure;
mod table;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use etcharion_model::Layer;
use table::{Glyph, read_json, write_json, write_rust};

use measure::{measure, read_strokes};

/// One string of the design and the box it occupies, in millimetres.
#[derive(Clone)]
struct Wanted {
    text: String,
    area: [f64; 4],
    /// Whether the export draws the string as a mirror image, which a bottom
    /// silkscreen of a board seen from the top always does.
    mirror: bool,
}

/// What the command was asked to do.
enum Job {
    /// Measure a layer against a list of strings.
    Measure {
        path: PathBuf,
        strings: PathBuf,
        out: Option<PathBuf>,
        only: Option<String>,
        borrow: Option<PathBuf>,
        face: Option<String>,
    },
    /// Measure every line on its own, writing one file per line.
    Each {
        path: PathBuf,
        strings: PathBuf,
        out: PathBuf,
        only: Option<String>,
    },
    /// Merge measured files and print the table.
    Merge { files: Vec<PathBuf> },
}

/// Runs the command; the return value is the process exit code.
pub(crate) fn glyphs(args: &[String]) -> i32 {
    let Some(job) = parse(args) else {
        return 2;
    };
    match job {
        Job::Measure {
            path,
            strings,
            out,
            only,
            borrow,
            face,
        } => measure_job(
            &path,
            &strings,
            out.as_deref(),
            only.as_deref(),
            borrow.as_deref(),
            face.as_deref(),
        ),
        Job::Each {
            path,
            strings,
            out,
            only,
        } => each_job(&path, &strings, &out, only.as_deref()),
        Job::Merge { files } => merge_job(&files),
    }
}

/// Reads the arguments.
fn parse(args: &[String]) -> Option<Job> {
    let mut path: Option<PathBuf> = None;
    let mut strings: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut only: Option<String> = None;
    let mut borrow: Option<PathBuf> = None;
    let mut face: Option<String> = None;
    let mut each: Option<PathBuf> = None;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        let takes_value = match args[index].as_str() {
            "--merge" => {
                for file in value.as_deref()?.split(',') {
                    files.push(PathBuf::from(file));
                }
                true
            }
            "--strings" => {
                strings = Some(PathBuf::from(value?));
                true
            }
            "--out" => {
                out = Some(PathBuf::from(value?));
                true
            }
            "--only" => {
                only = Some(value?);
                true
            }
            "--borrow" => {
                borrow = Some(PathBuf::from(value?));
                true
            }
            "--face" => {
                face = Some(value?);
                true
            }
            "--each" => {
                each = Some(PathBuf::from(value?));
                true
            }
            other => {
                path = Some(PathBuf::from(other));
                false
            }
        };
        index += if takes_value { 2 } else { 1 };
    }
    if !files.is_empty() {
        return Some(Job::Merge { files });
    }
    if let Some(out) = each {
        return Some(Job::Each {
            path: path?,
            strings: strings?,
            out,
            only,
        });
    }
    Some(Job::Measure {
        path: path?,
        strings: strings?,
        out,
        only,
        borrow,
        face,
    })
}

/// Measures one layer and writes what it saw.
fn measure_job(
    path: &Path,
    strings: &Path,
    out: Option<&std::path::Path>,
    only: Option<&str>,
    borrow: Option<&std::path::Path>,
    face: Option<&str>,
) -> i32 {
    let wanted = match read_wanted(strings, face) {
        Ok(wanted) => wanted,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let loaded = match crate::cli::load::load(path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let Some(layer) = pick_layer(&loaded.board.layers, only) else {
        eprintln!("no layer matches {only:?}");
        return 1;
    };
    let strokes = read_strokes(layer);
    let names = match known_names(borrow) {
        Ok(names) => names,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let table = measure(&strokes, &wanted, &names);
    eprintln!(
        "{} strings, {} characters, {} of them from a borrowed table",
        wanted.len(),
        table.len(),
        table.values().filter(|glyph| glyph.borrowed).count()
    );
    let json = write_json(&table);
    match out {
        Some(path) => {
            if let Err(error) = std::fs::write(path, json) {
                eprintln!("cannot write {}: {error}", path.display());
                return 1;
            }
        }
        None => println!("{json}"),
    }
    0
}

/// Measures every line on its own, so a line that cannot be cut cleanly is not
/// mixed into the others.
fn each_job(path: &Path, strings: &Path, out: &Path, only: Option<&str>) -> i32 {
    let wanted = match read_wanted(strings, None) {
        Ok(wanted) => wanted,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    if let Err(error) = std::fs::create_dir_all(out) {
        eprintln!("cannot make {}: {error}", out.display());
        return 1;
    }
    let loaded = match crate::cli::load::load(path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let Some(layer) = pick_layer(&loaded.board.layers, only) else {
        eprintln!("no layer matches {only:?}");
        return 1;
    };
    let strokes = read_strokes(layer);
    let mut written = 0;
    for (index, want) in wanted.iter().enumerate() {
        let table = measure(&strokes, std::slice::from_ref(want), &[]);
        if table.is_empty() {
            continue;
        }
        let file = out.join(format!("{index:03}.json"));
        if std::fs::write(&file, write_json(&table)).is_err() {
            eprintln!("cannot write {}", file.display());
            return 1;
        }
        written += 1;
    }
    eprintln!("{written} lines of {} measured", wanted.len());
    0
}

/// Merges measured files, preferring the first file that has a character.
fn merge_job(files: &[PathBuf]) -> i32 {
    let mut merged: BTreeMap<char, Glyph> = BTreeMap::new();
    for file in files {
        let Ok(text) = etcharion_model::json::read_text(file) else {
            eprintln!("cannot read {}", file.display());
            return 1;
        };
        let glyphs = match read_json(&text) {
            Ok(glyphs) => glyphs,
            Err(message) => {
                eprintln!("{}: {message}", file.display());
                return 1;
            }
        };
        for (character, glyph) in glyphs {
            merged.entry(character).or_insert(glyph);
        }
    }
    println!("{}", write_rust(&merged));
    0
}

/// The layer the export should be measured on.
fn pick_layer<'a>(layers: &'a [Layer], only: Option<&str>) -> Option<&'a Layer> {
    match only {
        Some(only) => layers.iter().find(|layer| layer.name.contains(only)),
        None => (layers.len() == 1).then(|| &layers[0]),
    }
}

/// The characters a borrowed table already knows.
fn known_names(path: Option<&std::path::Path>) -> Result<Vec<char>, String> {
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    let text = etcharion_model::json::read_text(path).map_err(|error| error.to_string())?;
    Ok(read_json(&text)?.into_keys().collect())
}

/// Reads the strings and boxes to look for, as JSON.
fn read_wanted(path: &Path, face: Option<&str>) -> Result<Vec<Wanted>, String> {
    let text = etcharion_model::json::read_text(path).map_err(|error| error.to_string())?;
    let value: serde_json::Value =
        etcharion_model::json::from_str(&text).map_err(|error| format!("strings: {error}"))?;
    let items = value
        .as_array()
        .ok_or_else(|| "strings: expected a list".to_owned())?;
    let mut out = Vec::new();
    for item in items {
        let (Some(text), Some(area)) = (
            item.get("text").and_then(|text| text.as_str()),
            item.get("box").and_then(|box_| box_.as_array()),
        ) else {
            continue;
        };
        let numbers: Option<Vec<f64>> = area.iter().map(|value| value.as_f64()).collect();
        let Some(numbers) = numbers.filter(|numbers| numbers.len() == 4) else {
            continue;
        };
        let named = item
            .get("face")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if let Some(wanted) = face
            && named != wanted
        {
            continue;
        }
        out.push(Wanted {
            text: text.to_owned(),
            area: [numbers[0], numbers[1], numbers[2], numbers[3]],
            mirror: item
                .get("mirror")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
        });
    }
    Ok(out)
}
