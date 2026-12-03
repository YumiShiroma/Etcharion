//! The `release` command: one fabrication package.
//!
//! A shop needs the artwork, the drill file, the report and the assembly data
//! together, with something that says which board and which gate they came
//! from. Assembling that by hand is where the wrong revision gets shipped.

use super::*;
use crate::cli::export::write_layers;
use etcharion_model::Board;
use serde_json::json;
use std::path::{Path, PathBuf};

/// The manifest name inside the package.
const MANIFEST: &str = "manifest.json";

pub(crate) fn release(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut profile_id = String::new();
    let mut waivers: Option<PathBuf> = None;
    let mut force = false;
    // `None` writes the artwork as drawn; `Some` compensates before the gate.
    let mut film: Option<etcharion_ops::FilmSpec> = None;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a directory or a .zip path");
                    return 2;
                };
                output = Some(PathBuf::from(value));
                index += 2;
            }
            "--profile" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--profile needs a value");
                    return 2;
                };
                profile_id = value.clone();
                index += 2;
            }
            "--waivers" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--waivers needs a path");
                    return 2;
                };
                waivers = Some(PathBuf::from(value));
                index += 2;
            }
            "--force" => {
                force = true;
                index += 1;
            }
            // Film compensation is a release decision: the plot the fabricator
            // receives is wider than the board, so the flags come as a group.
            // `--film` alone turns the pass on with the stackup defaults.
            "--film" => {
                film = Some(film.unwrap_or_default());
                index += 1;
            }
            other if other.starts_with("--film-") => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("{other} expects a value");
                    return 2;
                };
                let mut spec = film.unwrap_or_default();
                if !super::film_release_flag(other, value, &mut spec) {
                    eprintln!("{other} does not accept `{value}`");
                    return 2;
                }
                film = Some(spec);
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }

    let Some(path) = path else {
        eprintln!("release needs a file or directory");
        return 2;
    };
    let Some(output) = output else {
        eprintln!("release needs -o <directory|file.zip>");
        return 2;
    };

    let loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let options = ReleaseOptions {
        profile_id: &profile_id,
        waivers: waivers.as_deref(),
        panel: loaded.panel_spec.as_ref(),
        film: film.as_ref(),
        force,
    };
    match package(&loaded.board, &loaded.board_name, &options, &output) {
        Ok(manifest) => {
            let files = manifest["files"].as_array().map_or(0, Vec::len);
            println!(
                "release: {files} files, gate {}, -> {}",
                manifest["gate"].as_str().unwrap_or("?"),
                output.display()
            );
            0
        }
        Err(message) => {
            eprintln!("release: {message}");
            1
        }
    }
}

/// What a package is made with.
///
/// Grouped rather than passed one by one: a release reads the same five
/// decisions every time, and the list had grown past what a signature should
/// carry.
struct ReleaseOptions<'a> {
    /// DFM profile id.
    profile_id: &'a str,
    /// Waivers accepted for this release.
    waivers: Option<&'a Path>,
    /// Panel specification, when the job is an array.
    panel: Option<&'a etcharion_ops::PanelSpec>,
    /// Film compensation, applied before the gate.
    film: Option<&'a etcharion_ops::FilmSpec>,
    /// Write the package even when the gate holds.
    force: bool,
}

/// The board the package writes: the built panel when a spec is present.
///
/// The package is what the gate approved, so an array specification means the
/// artwork is the panel, not the source board a manifest would then describe as
/// an array it never contained.
fn board_to_write<'a>(
    board: &'a Board,
    panel: Option<&etcharion_ops::PanelSpec>,
) -> Result<
    (
        std::borrow::Cow<'a, Board>,
        Option<etcharion_ops::PanelSummary>,
    ),
    String,
> {
    match panel {
        Some(spec) => {
            let (panel, summary) =
                etcharion_ops::panelize(board, spec).map_err(|error| format!("panel: {error}"))?;
            Ok((std::borrow::Cow::Owned(panel), Some(summary)))
        }
        None => Ok((std::borrow::Cow::Borrowed(board), None)),
    }
}

/// Writes the package and returns its manifest.
///
/// `output` is a directory, or a path ending in `.zip`; the archive is built in
/// a temporary directory beside it and removed afterwards.
fn package(
    board: &Board,
    board_name: &str,
    options: &ReleaseOptions<'_>,
    output: &Path,
) -> Result<serde_json::Value, String> {
    let ReleaseOptions {
        profile_id,
        waivers,
        panel,
        film,
        force,
    } = *options;
    if profile_id.is_empty() {
        return Err(
            "a profile comes from the app's profile store or from a JSON file passed with --profile"
                .to_owned(),
        );
    }
    let profile = super::load_profile(profile_id)?;
    // The compensation happens before the gate, so the checks run against the
    // plot that will be etched, not against the artwork it came from.
    let mut compensated = board.clone();
    let film_summary = match film {
        Some(spec) => Some(
            etcharion_ops::compensate(&mut compensated, spec)
                .map_err(|error| format!("film: {error}"))?,
        ),
        None => None,
    };
    let board = &compensated;
    let mut report = run_dfm(board, &profile);
    if let Some(path) = waivers {
        let accepted = read_waivers(path)?;
        report.apply_waivers(&accepted);
    }

    // A panel is released as an array, so its handling rules are part of the
    // same gate: a rail the fabricator will not hold blocks the package as
    // surely as copper closer than the profile allows.
    let panel_report = match panel {
        Some(spec) => Some(crate::cli::panel::handling_report(board, spec)?),
        None => None,
    };

    let (errors, warnings, gate) = release_gate(&report, panel_report.as_ref(), force)?;

    let (written, panel_summary) = board_to_write(board, panel)?;
    let written = written.as_ref();

    let archive = output
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
        .then(|| output.to_path_buf());
    let directory = archive
        .as_ref()
        .map_or_else(|| output.to_path_buf(), |zip| zip.with_extension("tmp"));
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("cannot create {}: {error}", directory.display()))?;

    let files = write_contents(
        written,
        board_name,
        &directory,
        &report,
        panel_report.as_ref(),
    )?;

    let manifest = json!({
        "tool": format!("Etcharion {}", env!("CARGO_PKG_VERSION")),
        "board": board_name,
        "profile": profile_id,
        "gate": gate,
        "findings": {
            "total": report.findings.len(),
            "errors": errors,
            "warnings": warnings,
        },
        "panel": panel_report.as_ref().map_or(serde_json::Value::Null, |panel| {
            json!({
                "findings": panel.findings.len(),
                "errors": panel.count(etcharion_dfm::Severity::Error),
                "instances": panel_summary.map_or(0, |summary| summary.instances),
                "layers": written.layers.len(),
            })
        }),
        "geometry": {
            "layers": written.layers.len(),
            "objects": written.object_count(),
            "components": written.components.len(),
        },
        "film": match (film, &film_summary) {
            (Some(spec), Some(summary)) => json!({
                "spec": spec,
                "per_side": summary.per_side,
                "objects": summary.objects,
                "apertures": summary.apertures,
                "regions_grown": summary.regions_grown,
                "regions_not_grown": summary.regions_not_grown,
                "clear_shrunk": summary.clear_shrunk,
                "clear_removed": summary.clear_removed,
                "clear_kept": summary.clear_kept,
                "skipped": summary.skipped,
            }),
            _ => serde_json::Value::Null,
        },
        "files": files,
    });
    let text =
        serde_json::to_string_pretty(&manifest).map_err(|error| format!("manifest: {error}"))?;
    write_file(&directory.join(MANIFEST), text.as_bytes())?;

    if let Some(zip_path) = archive {
        zip_directory(&directory, &zip_path)?;
        std::fs::remove_dir_all(&directory)
            .map_err(|error| format!("cannot remove {}: {error}", directory.display()))?;
    }
    Ok(manifest)
}

/// The gate, from the board report and the array's.
///
/// A panel is released as an array, so its handling rules are part of the same
/// gate: a rail the fabricator will not hold blocks the package as surely as
/// copper closer than the profile allows.
fn release_gate(
    report: &etcharion_dfm::Report,
    panel: Option<&etcharion_dfm::Report>,
    force: bool,
) -> Result<(usize, usize, &'static str), String> {
    let errors = report.count(etcharion_dfm::Severity::Error)
        + panel.map_or(0, |panel| panel.count(etcharion_dfm::Severity::Error));
    let warnings = report.count(etcharion_dfm::Severity::Warning);
    if errors == 0 {
        return Ok((errors, warnings, "pass"));
    }
    if force {
        return Ok((errors, warnings, "forced"));
    }
    let panel_rules = panel.map_or_else(Vec::new, |panel| {
        panel
            .findings
            .iter()
            .filter(|finding| finding.severity == etcharion_dfm::Severity::Error)
            .map(|finding| finding.rule.as_str())
            .collect::<Vec<_>>()
    });
    let rules = report
        .findings
        .iter()
        .filter(|finding| finding.severity == etcharion_dfm::Severity::Error)
        .map(|finding| finding.rule.as_str())
        .chain(panel_rules)
        .take(3)
        .collect::<Vec<_>>()
        .join(", ");
    let findings = report.findings.len() + panel.map_or(0, |panel| panel.findings.len());
    Err(format!(
        "gate HOLD: {errors} errors ({rules}), {findings} findings; fix them or pass --force"
    ))
}

/// Writes the artwork and the reports, and lists what went in.
fn write_contents(
    board: &Board,
    board_name: &str,
    directory: &Path,
    report: &etcharion_dfm::Report,
    panel: Option<&etcharion_dfm::Report>,
) -> Result<Vec<serde_json::Value>, String> {
    let software = format!("Etcharion,{}", env!("CARGO_PKG_VERSION"));
    write_layers(board, directory, &software).map_err(|error| format!("layers: {error}"))?;

    let dfm_json = report
        .to_json()
        .map_err(|error| format!("report: {error}"))?;
    write_file(&directory.join("dfm.json"), dfm_json.as_bytes())?;
    write_file(&directory.join("dfm.md"), report.to_markdown().as_bytes())?;
    if let Some(panel) = panel {
        let text = panel
            .to_json()
            .map_err(|error| format!("panel report: {error}"))?;
        write_file(&directory.join("panel.json"), text.as_bytes())?;
    }
    let drawing = crate::drawing::drawing_path(directory, board_name);
    let options =
        crate::drawing::DrawingOptions::new(board, board_name.to_owned(), drawing.clone());
    // A drawing the technician cannot open is worse than no drawing, so a board
    // with no geometry fails here rather than producing a blank sheet.
    crate::drawing::write_assembly_drawing(board, &options)
        .map_err(|error| format!("assembly drawing: {error}"))?;
    write_file(
        &directory.join("bom.csv"),
        crate::cli::bom_csv(board).as_bytes(),
    )?;
    if let Some(positions) = crate::cli::positions_csv(board) {
        write_file(&directory.join("positions.csv"), positions.as_bytes())?;
    }
    file_entries(directory)
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn file_entries(directory: &Path) -> Result<Vec<serde_json::Value>, String> {
    let mut names = std::fs::read_dir(directory)
        .map_err(|error| format!("cannot list {}: {error}", directory.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    names.sort();
    let mut files = Vec::with_capacity(names.len());
    for path in names {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let bytes = std::fs::read(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        files.push(json!({
            "name": name,
            "bytes": bytes.len(),
            "hash": format!("{:016x}", fnv1a(&bytes)),
        }));
    }
    Ok(files)
}

fn zip_directory(directory: &Path, zip_path: &Path) -> Result<(), String> {
    let file = std::fs::File::create(zip_path)
        .map_err(|error| format!("cannot create {}: {error}", zip_path.display()))?;
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut names = std::fs::read_dir(directory)
        .map_err(|error| format!("cannot list {}: {error}", directory.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    names.sort();
    for path in names {
        let Some(name) = path.file_name() else {
            continue;
        };
        let bytes = std::fs::read(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        writer
            .start_file(name.to_string_lossy(), options)
            .map_err(|error| format!("zip: {error}"))?;
        std::io::Write::write_all(&mut writer, &bytes).map_err(|error| format!("zip: {error}"))?;
    }
    writer.finish().map_err(|error| format!("zip: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Aperture, ApertureShape, Board, Layer, LayerKind, LayerSide, Nm, ObjectKind, Point,
    };

    fn workdir(_name: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("the test owns this folder");
        let path = dir.path().to_path_buf();
        (dir, path)
    }

    /// One copper pad with a drill: enough for artwork, a drill file and a
    /// passing annular check.
    /// A 20 x 20 mm outline, so the board-size and edge rules have something to
    /// measure.
    fn with_outline(mut board: Board) -> Board {
        let mut outline = Layer::new("board.gm1", LayerKind::Outline, LayerSide::None);
        let corner = Nm::new(20_000_000);
        outline.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[
                Point::new(Nm::ZERO, Nm::ZERO),
                Point::new(corner, Nm::ZERO),
                Point::new(corner, corner),
                Point::new(Nm::ZERO, corner),
                Point::new(Nm::ZERO, Nm::ZERO),
            ],
            &[],
        );
        board.push(outline);
        board
    }

    /// The release options of a test: the profile, no waivers, and whatever
    /// panel and film the case is about.
    fn options<'a>(
        panel: Option<&'a etcharion_ops::PanelSpec>,
        film: Option<&'a etcharion_ops::FilmSpec>,
        force: bool,
    ) -> ReleaseOptions<'a> {
        ReleaseOptions {
            profile_id: concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../conformance/profiles/jlcpcb.json"
            ),
            waivers: None,
            panel,
            film,
            force,
        }
    }

    fn good_board() -> Board {
        let at = Point::new(Nm::new(5_000_000), Nm::new(5_000_000));
        let mut board = Board::new();
        let mut copper = Layer::new("board.gtl", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_600_000),
                },
            },
        );
        copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[at], &[]);
        board.push(copper);
        let mut drill = Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(800_000),
                },
            },
        );
        drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[at], &[]);
        board.push(drill);
        with_outline(board)
    }

    /// The hole is as wide as the pad, so the annular rule fails.
    fn failing_board() -> Board {
        let at = Point::new(Nm::new(0), Nm::new(0));
        let mut board = Board::new();
        let mut copper = Layer::new("board.gtl", LayerKind::Copper, LayerSide::Top);
        copper.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(800_000),
                },
            },
        );
        copper.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[at], &[]);
        board.push(copper);
        let mut drill = Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(800_000),
                },
            },
        );
        drill.add_object(ObjectKind::Flash, 1, Nm::ZERO, &[at], &[]);
        board.push(drill);
        with_outline(board)
    }

    #[test]
    fn a_package_has_the_artwork_reports_and_a_manifest() {
        let (_full_dir, dir) = workdir("full");
        let manifest = package(&good_board(), "board", &options(None, None, false), &dir).unwrap();
        assert_eq!(manifest["gate"], "pass");
        assert!(dir.join("manifest.json").exists());
        assert!(dir.join("dfm.json").exists());
        assert!(dir.join("dfm.md").exists());
        assert!(dir.join("bom.csv").exists());
        // The pad and the outline share the `board` stem, so the export falls
        // back to keeping the whole layer name.
        assert!(dir.join("board.gtl.gbr").exists());
        assert!(dir.join("board.gm1.gbr").exists());
        assert!(dir.join("board.drl").exists());
        assert!(!dir.join("positions.csv").exists(), "no components");
        // The drawing is a deliverable, not a preview: a technician assembles
        // from it.
        let drawing = dir.join("board-assembly.pdf");
        assert!(drawing.exists(), "the assembly drawing is in the package");
        let bytes = std::fs::read(&drawing).unwrap();
        assert!(bytes.starts_with(b"%PDF-1.4"), "the drawing opens as a PDF");
        assert!(
            String::from_utf8_lossy(&bytes).contains("(board) Tj"),
            "the title block names the board"
        );
        let files = manifest["files"].as_array().unwrap();
        let names = files
            .iter()
            .map(|file| file["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        assert!(names.contains(&"board.gtl.gbr".to_owned()));
        assert!(names.contains(&"board.gm1.gbr".to_owned()));
        assert!(names.contains(&"bom.csv".to_owned()));
    }

    #[test]
    fn a_failing_gate_blocks_unless_forced() {
        let (_gate_dir, dir) = workdir("gate");
        let error =
            package(&failing_board(), "board", &options(None, None, false), &dir).unwrap_err();
        assert!(error.contains("gate HOLD"), "{error}");
        assert!(!dir.join("manifest.json").exists());

        let manifest =
            package(&failing_board(), "board", &options(None, None, true), &dir).unwrap();
        assert_eq!(manifest["gate"], "forced");
        assert!(manifest["findings"]["errors"].as_u64().unwrap() > 0);
    }

    #[test]
    fn a_release_records_the_film_compensation() {
        let (_film_dir, dir) = workdir("film");
        // Ten micrometres per side is small enough not to trip the copper
        // spacing rule on this board, and large enough to be visible.
        let spec = etcharion_ops::FilmSpec {
            per_side_nm: Some(10_000),
            scale_x_ppm: 25,
            ..etcharion_ops::FilmSpec::default()
        };
        let manifest = package(
            &good_board(),
            "board",
            &options(None, Some(&spec), false),
            &dir,
        )
        .unwrap();
        let film = &manifest["film"];
        assert_eq!(film["spec"]["per_side_nm"], 10_000);
        assert_eq!(film["spec"]["scale_x_ppm"], 25);
        let per_side = film["per_side"].as_array().expect("per layer growth");
        assert_eq!(per_side[0][1], 10_000);
        assert!(film["objects"].as_u64().unwrap() > 0);

        // A release without the pass says so, rather than leaving a zero block.
        let plain = package(&good_board(), "board", &options(None, None, false), &dir).unwrap();
        assert!(plain["film"].is_null());
    }

    #[test]
    fn a_panel_without_rails_holds_the_package() {
        let (_panel_dir, dir) = workdir("panel-gate");
        let spec = etcharion_ops::PanelSpec {
            rails: etcharion_ops::RailSides::None,
            ..etcharion_ops::PanelSpec::default()
        };
        let error = package(
            &good_board(),
            "board",
            &options(Some(&spec), None, false),
            &dir,
        )
        .unwrap_err();
        assert!(error.contains("panel.rail_clearance"), "{error}");
        assert!(error.contains("gate HOLD"), "{error}");

        // Forced, the package still says what the gate saw.
        let manifest = package(
            &good_board(),
            "board",
            &options(Some(&spec), None, true),
            &dir,
        )
        .unwrap();
        assert_eq!(manifest["gate"], "forced");
        assert!(dir.join("panel.json").exists());
        assert!(manifest["panel"]["errors"].as_u64().unwrap() >= 1);
    }

    #[test]
    fn a_panel_spec_releases_the_built_panel() {
        let (_count_dir, dir) = workdir("panel-layers");
        let spec = etcharion_ops::PanelSpec {
            columns: 2,
            rows: 2,
            ..etcharion_ops::PanelSpec::default()
        };
        let source = good_board();
        let (panel, _) = etcharion_ops::panelize(&source, &spec).unwrap();
        assert_ne!(
            panel.layers.len(),
            source.layers.len(),
            "the fixture's panel must differ from the source"
        );

        let manifest = package(&source, "board", &options(Some(&spec), None, true), &dir).unwrap();

        assert_eq!(manifest["geometry"]["layers"], panel.layers.len());
        assert_eq!(manifest["panel"]["layers"], panel.layers.len());
        assert_eq!(manifest["panel"]["instances"], 4);
        assert!(dir.join("Panel_Outline.gbr").exists());
        assert!(dir.join("panel.json").exists());
    }

    #[test]
    fn a_zip_output_contains_the_same_files() {
        let (_zip_dir, dir) = workdir("zip");
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("package.zip");
        let manifest = package(
            &good_board(),
            "board",
            &options(None, None, false),
            &zip_path,
        )
        .unwrap();
        assert!(zip_path.exists());
        assert!(!zip_path.with_extension("tmp").exists(), "temp dir removed");
        let file = std::fs::File::open(&zip_path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        assert!(archive.by_name("manifest.json").is_ok());
        assert!(archive.by_name("board.gtl.gbr").is_ok());
        assert!(archive.by_name("board.drl").is_ok());
        assert!(manifest["files"].as_array().unwrap().len() >= 4);
    }
}
