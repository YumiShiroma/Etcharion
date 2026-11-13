//! Loading, shared argument helpers and the `Loaded` result.

use etcharion_excellon::{is_excellon, parse as parse_drill};
use etcharion_gerber::{is_gerber, parse};
use etcharion_model::Board;
use etcharion_project::SourceFile;
use std::path::{Path, PathBuf};

pub(crate) struct Loaded {
    pub(crate) board: Board,
    pub(crate) board_name: String,
    pub(crate) summary: String,
    pub(crate) sources: Vec<SourceFile>,
    /// Aperture macros the parser could not evaluate.
    pub(crate) unknown_macros: usize,
    /// Commands the parser did not implement.
    pub(crate) unsupported: usize,
    /// Panel specification stored by a project archive.
    pub(crate) panel_spec: Option<etcharion_ops::PanelSpec>,
    /// Film compensation the archive was written with.
    pub(crate) film: Option<etcharion_ops::FilmNote>,
}

pub(crate) fn load_odb(path: &Path) -> Result<Loaded, String> {
    let parsed = etcharion_odbpp::read(path).map_err(|error| format!("ODB++: {error}"))?;
    for layer in &parsed.board.layers {
        eprintln!(
            "  {:<48} {:>9} objects  {:?} {:?}",
            layer.name,
            layer.len(),
            layer.kind(),
            layer.side
        );
    }
    Ok(Loaded {
        board_name: path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("job")
            .to_owned(),
        summary: format!(
            "\n{} layers, {} objects ({} pads, {} lines, {} skipped, {} unknown symbols)\n{} components, {} pins",
            parsed.stats.layers,
            parsed.board.object_count(),
            parsed.stats.pads,
            parsed.stats.lines,
            parsed.stats.skipped_features,
            parsed.stats.unknown_symbols,
            parsed.stats.components,
            parsed.stats.component_pins
        ),
        board: parsed.board,
        sources: Vec::new(),
        panel_spec: None,
        film: None,
        unknown_macros: 0,
        unsupported: 0,
    })
}

/// Whether the file is a P-CAD ASCII board.
///
/// The banner is the only reliable marker: the export uses `.pcb` and so does
/// every other CAD package's binary format.
/// The colours a second layer of a kind takes, so two exports tell apart.
///
/// A hue rotation keeps a copper layer recognisable; a near-grey, which is what
/// a silkscreen is, has no hue to rotate and takes a colour of its own instead.
const TINTS: [[u8; 3]; 3] = [[236, 72, 214], [64, 214, 120], [96, 160, 255]];

/// Rotates a colour's hue, keeping its lightness and alpha.
fn tint(colour: [u8; 4], step: usize) -> [u8; 4] {
    let (r, g, b) = (
        f32::from(colour[0]) / 255.0,
        f32::from(colour[1]) / 255.0,
        f32::from(colour[2]) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max - min < 0.12 {
        let tint = TINTS[(step - 1) % TINTS.len()];
        return [tint[0], tint[1], tint[2], colour[3]];
    }
    let degrees = 120.0 * step as f32;
    tint_hue(colour, degrees)
}

fn tint_hue(colour: [u8; 4], degrees: f32) -> [u8; 4] {
    let (r, g, b) = (
        f32::from(colour[0]) / 255.0,
        f32::from(colour[1]) / 255.0,
        f32::from(colour[2]) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    if delta <= f32::EPSILON {
        // A grey has no hue to rotate: lift it towards a tint instead.
        return [
            colour[0],
            colour[1].saturating_add(40),
            colour[2].saturating_add(110),
            colour[3],
        ];
    }
    let saturation = if lightness > 0.5 {
        delta / (2.0 - max - min)
    } else {
        delta / (max + min)
    };
    let hue = if (max - r).abs() < f32::EPSILON {
        ((g - b) / delta).rem_euclid(6.0)
    } else if (max - g).abs() < f32::EPSILON {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    } * 60.0;
    let hue = (hue + degrees).rem_euclid(360.0);
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let x = chroma * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = lightness - chroma / 2.0;
    let (r, g, b) = match hue as u32 / 60 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    [
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        colour[3],
    ]
}

/// What a P-CAD read could not model, as one line for the status bar.
fn report_of(stats: &etcharion_pcad::PcadStats) -> String {
    let mut parts = Vec::new();
    for (count, what) in [
        (stats.pads_without_style, "pads without a style"),
        (stats.pads_without_shape, "pads without a shape"),
        (stats.texts_without_style, "texts without a style"),
        (stats.pours_unfilled, "pours unfilled"),
    ] {
        if count > 0 {
            parts.push(format!("{count} {what}"));
        }
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("\nnot modelled: {}", parts.join(", "))
    }
}

fn is_pcad(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    bytes.starts_with(b"ACCEL_ASCII")
}

/// Reads a P-CAD ASCII board.
pub(crate) fn load_pcad(path: &Path) -> Result<Loaded, String> {
    let bytes =
        std::fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    // P-CAD writes 8-bit text, so the bytes are decoded lossily.
    let text = String::from_utf8_lossy(&bytes);
    let tree = etcharion_pcad::parse_board(&text).map_err(|error| format!("P-CAD: {error}"))?;
    let (mut board, stats) = etcharion_pcad::to_board_reported(&tree);
    for layer in &board.layers {
        eprintln!(
            "  {:<48} {:>9} objects  {:?} {:?}",
            layer.name,
            layer.len(),
            layer.kind(),
            layer.side
        );
    }
    prepare_board(&mut board);
    Ok(Loaded {
        board_name: path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("board")
            .to_owned(),
        summary: format!(
            "\n{} layers, {} objects{}",
            board.layers.len(),
            board.object_count(),
            report_of(&stats)
        ),
        board,
        sources: Vec::new(),
        panel_spec: None,
        film: None,
        unknown_macros: 0,
        unsupported: 0,
    })
}

pub(crate) fn load_ipc2581(path: &Path) -> Result<Loaded, String> {
    let parsed = etcharion_ipc2581::read(path).map_err(|error| format!("IPC-2581: {error}"))?;
    for layer in &parsed.board.layers {
        eprintln!(
            "  {:<48} {:>9} objects  {:?} {:?}",
            layer.name,
            layer.len(),
            layer.kind(),
            layer.side
        );
    }
    Ok(Loaded {
        board_name: path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("document")
            .to_owned(),
        summary: format!(
            "\n{} layers, {} objects ({} pads, {} traces, {} regions, {} stackup entries, {} skipped)\n{} components, {} pins",
            parsed.stats.layers,
            parsed.board.object_count(),
            parsed.stats.pads,
            parsed.stats.traces,
            parsed.stats.regions,
            parsed.stats.stackup_entries,
            parsed.stats.skipped,
            parsed.stats.components,
            parsed.stats.component_pins
        ),
        board: parsed.board,
        sources: Vec::new(),
        panel_spec: None,
        film: None,
        unknown_macros: 0,
        unsupported: 0,
    })
}

/// Reads a 2D DXF drawing.
fn load_dxf(path: &Path) -> Result<Loaded, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let board = crate::dxf::read_dxf(&text)?;
    Ok(Loaded {
        summary: format!(
            "\n{} layers, {} objects",
            board.layers.len(),
            board.object_count()
        ),
        board_name: path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("drawing")
            .to_owned(),
        board,
        sources: Vec::new(),
        panel_spec: None,
        film: None,
        unknown_macros: 0,
        unsupported: 0,
    })
}

/// Reads an `.etchio` archive through the project loader.
/// Gives a freshly parsed board its stackup and render order.
fn prepare_board(board: &mut Board) {
    board.stackup = etcharion_model::Stackup::auto_build(board);
    etcharion_model::order_for_render(board);
}

fn load_project(path: &Path) -> Result<Loaded, String> {
    let project = etcharion_project::read(path).map_err(|error| format!("project: {error}"))?;

    let summary = format!(
        "\n{} layers, {} objects, {} components",
        project.board.layers.len(),
        project.board.object_count(),
        project.board.components.len()
    );
    Ok(Loaded {
        board: project.board,
        board_name: project.title,
        summary,
        sources: project.sources,
        panel_spec: project.panel_spec,
        film: project.film,
        unknown_macros: 0,
        unsupported: 0,
    })
}

/// Lets an X2 `.FileFunction` attribute decide what a layer is.
///
/// The attribute is authoritative: a file named `board.gbr` with
/// `%TF.FileFunction,Soldermask,Top*%` is a mask layer, and the name-based
/// classification cannot know that.
fn apply_file_function(layer: &mut etcharion_model::Layer) {
    let Some(value) = layer.attributes.get(".FileFunction").cloned() else {
        return;
    };
    if let Some((ty, side)) = etcharion_model::LayerType::from_file_function(&value) {
        layer.ty = ty;
        if side != etcharion_model::LayerSide::None {
            layer.side = side;
        }
    }
}

/// Collects the Gerber and Excellon files of a source path.
fn inputs(path: &Path) -> Result<Vec<PathBuf>, String> {
    if !path.is_dir() {
        return Ok(vec![path.to_path_buf()]);
    }
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            if entry.path().is_file() && etcharion_ipc2581::is_ipc2581(&entry.path()) {
                return Err(format!(
                    "{} is an IPC-2581 document; pass it as a file",
                    entry.path().display()
                ));
            }
        }
    }
    let entries = std::fs::read_dir(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read directory: {error}"))?;
        let file = entry.path();
        if file.is_file()
            && let Some(name) = file.file_name().and_then(|name| name.to_str())
            && (is_gerber(name) || is_excellon(name) || is_text_name(name))
        {
            files.push(file);
        }
    }
    files.sort();
    Ok(files)
}

/// Loads one path, or merges several files into one board.
///
/// A directory already means "all sources in it". Several paths are the
/// multi-select case: layers are appended in the order given, duplicate names
/// get a numeric suffix, components and library items are concatenated, and the
/// first non-empty stackup wins.
/// Runs `run` over every path, spreading the work over the machine's threads.
///
/// Paths are dealt round robin rather than in blocks: one fabrication folder has
/// a few files of three hundred thousand objects among thirty small ones, and
/// blocked chunks put them all on one worker. Results come back in path order,
/// so a failure names the same file and the layers keep their order.
fn side_by_side<T: Send>(paths: &[PathBuf], run: impl Fn(&std::path::Path) -> T + Sync) -> Vec<T> {
    let workers = std::thread::available_parallelism()
        .map_or(1, std::num::NonZeroUsize::get)
        .min(paths.len());
    if workers < 2 {
        return paths.iter().map(|path| run(path)).collect();
    }
    let mut slots: Vec<Option<T>> = (0..paths.len()).map(|_| None).collect();
    let run = &run;
    std::thread::scope(|scope| {
        let handles = (0..workers)
            .map(|lane| {
                scope.spawn(move || {
                    paths
                        .iter()
                        .enumerate()
                        .skip(lane)
                        .step_by(workers)
                        .map(|(index, path)| (index, run(path)))
                        .collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        for handle in handles {
            match handle.join() {
                Ok(values) => {
                    for (index, value) in values {
                        slots[index] = Some(value);
                    }
                }
                Err(payload) => std::panic::resume_unwind(payload),
            }
        }
    });
    slots
        .into_iter()
        .map(|slot| slot.unwrap_or_else(|| unreachable!("every path has a slot")))
        .collect()
}

/// What one source file contributes, parsed on its own thread.
struct ParsedFile {
    /// Line to print, in the order the files are listed.
    note: String,
    /// The layer it became, if any.
    layer: Option<etcharion_model::Layer>,
    /// The source record kept for saving and reports.
    source: Option<SourceFile>,
    /// Unknown macro count.
    unknown_macros: usize,
    /// Unsupported command count.
    unsupported: usize,
}

/// Parses one file of a fabrication set.
fn parse_one(file: &std::path::Path, as_file: bool) -> Result<ParsedFile, String> {
    let empty = |note: String| ParsedFile {
        note,
        layer: None,
        source: None,
        unknown_macros: 0,
        unsupported: 0,
    };
    let bytes =
        std::fs::read(file).map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("layer");

    // Altium writes its drill file as `.TXT`; only the header says so.
    let text_drill = is_text_name(name) && etcharion_excellon::looks_like_excellon(&bytes);
    if as_file && !is_gerber(name) && !is_excellon(name) && !text_drill && !is_text_name(name) {
        // A single report or rule file is not a board; say so instead of
        // drawing an empty layer.
        return Err(no_layers_message(file));
    }
    if is_text_name(name) && !text_drill && !is_gerber(name) {
        return Ok(empty(String::new()));
    }
    if is_excellon(name) || text_drill {
        return Ok(match parse_drill(name, &bytes) {
            Ok(parsed) => ParsedFile {
                note: format!(
                    "  {:<48} {:>9} objects  {:>4} tools  {} hits, {} slots",
                    parsed.layer.name,
                    parsed.layer.len(),
                    parsed.stats.tools,
                    parsed.stats.hits,
                    parsed.stats.slots,
                ),
                source: Some(SourceFile {
                    member: format!("drills/{}", parsed.layer.name),
                    name: parsed.layer.name.clone(),
                    kind: etcharion_model::LayerKind::Drill,
                    side: etcharion_model::LayerSide::None,
                    bytes,
                }),
                layer: Some(parsed.layer),
                unknown_macros: 0,
                unsupported: 0,
            },
            Err(error) => empty(format!("  {}: {error}", file.display())),
        });
    }
    Ok(match parse(name, &bytes) {
        Ok(mut parsed) => {
            apply_file_function(&mut parsed.layer);
            ParsedFile {
                note: format!(
                    "  {:<48} {:>9} objects  {:>4} apertures{}",
                    parsed.layer.name,
                    parsed.layer.len(),
                    parsed.stats.apertures,
                    if parsed.stats.clear_objects > 0 {
                        format!("  {} clear", parsed.stats.clear_objects)
                    } else {
                        String::new()
                    }
                ),
                source: Some(SourceFile {
                    member: format!("gerbers/{}", parsed.layer.name),
                    name: parsed.layer.name.clone(),
                    kind: parsed.layer.kind(),
                    side: parsed.layer.side,
                    bytes,
                }),
                layer: Some(parsed.layer),
                unknown_macros: parsed.stats.unknown_macros,
                unsupported: parsed.stats.unsupported_commands,
            }
        }
        Err(error) => empty(format!("  {}: {error}", file.display())),
    })
}

/// Adds an imported board to the open one.
///
/// Two exports of one design can then be compared layer against layer: the
/// added layers keep their own names and colours, and a name that is already
/// taken gets a suffix.
pub(crate) fn merge_into(open: Board, name: String, extra: Loaded) -> Loaded {
    let mut board = open;
    for mut layer in extra.board.layers {
        // A second silkscreen of the same side would be drawn in the same
        // colour, which defeats the comparison the merge is for; the newcomer
        // takes a tint of its own.
        let same = board
            .layers
            .iter()
            .filter(|existing| existing.kind() == layer.kind() && existing.side == layer.side)
            .count();
        if same > 0 {
            layer.colors.flash = tint(layer.colors.flash, same);
            layer.colors.draw = tint(layer.colors.draw, same);
        }
        let base = layer.name.clone();
        let mut candidate = base.clone();
        let mut suffix = 2;
        while board.layers.iter().any(|layer| layer.name == candidate) {
            candidate = format!("{base} ({suffix})");
            suffix += 1;
        }
        layer.name = candidate;
        board.push(layer);
    }
    board.components.extend(extra.board.components);
    board.library.items.extend(extra.board.library.items);
    if board.stackup.layers.is_empty() {
        board.stackup = extra.board.stackup;
    }
    Loaded {
        summary: format!(
            "\n{} layers, {} objects",
            board.layers.len(),
            board.object_count()
        ),
        board,
        board_name: name,
        sources: extra.sources,
        unknown_macros: extra.unknown_macros,
        unsupported: extra.unsupported,
        panel_spec: extra.panel_spec,
        film: extra.film,
    }
}

pub(crate) fn load_many(paths: &[PathBuf]) -> Result<Loaded, String> {
    if paths.len() == 1 {
        return load(&paths[0]);
    }
    let mut board = Board::new();
    let mut sources = Vec::new();
    let mut name = String::new();
    let mut unknown_macros = 0usize;
    let mut unsupported = 0usize;
    let mut stackup = None;
    // The files are independent, so they parse side by side and merge in path
    // order: the layer order must not depend on which one finished first.
    for loaded in side_by_side(paths, load) {
        let loaded = loaded?;
        if name.is_empty() {
            name = loaded.board_name;
        }
        for mut layer in loaded.board.layers {
            let base = layer.name.clone();
            let mut candidate = base.clone();
            let mut suffix = 2;
            while board
                .layers
                .iter()
                .any(|existing| existing.name == candidate)
            {
                candidate = format!("{base} ({suffix})");
                suffix += 1;
            }
            layer.name = candidate;
            board.push(layer);
        }
        board.components.extend(loaded.board.components);
        board.library.items.extend(loaded.board.library.items);
        if stackup.is_none() && !loaded.board.stackup.layers.is_empty() {
            stackup = Some(loaded.board.stackup);
        }
        sources.extend(loaded.sources);
        unknown_macros += loaded.unknown_macros;
        unsupported += loaded.unsupported;
    }
    if let Some(stackup) = stackup {
        board.stackup = stackup;
    }
    etcharion_model::order_for_render(&mut board);
    let summary = format!(
        "\n{} paths, {} layers, {} objects, {} components",
        paths.len(),
        board.layers.len(),
        board.object_count(),
        board.components.len()
    );
    Ok(Loaded {
        board,
        board_name: if name.is_empty() {
            "Imported".to_owned()
        } else {
            name
        },
        summary,
        sources,
        panel_spec: None,
        film: None,
        unknown_macros,
        unsupported,
    })
}

pub(crate) fn load(path: &Path) -> Result<Loaded, String> {
    if let Some(loaded) = load_special(path) {
        return loaded;
    }

    let files = inputs(path)?;

    let mut board = Board::new();
    let mut sources = Vec::new();
    let mut unknown_macros = 0usize;
    let mut unsupported = 0usize;

    let as_file = path.is_file();
    for entry in side_by_side(&files, |file| parse_one(file, as_file)) {
        let entry = entry?;
        if !entry.note.is_empty() {
            eprintln!("{}", entry.note);
        }
        if let Some(source) = entry.source {
            sources.push(source);
        }
        if let Some(layer) = entry.layer {
            board.push(layer);
        }
        unknown_macros += entry.unknown_macros;
        unsupported += entry.unsupported;
    }

    if board.layers.is_empty() {
        return Err(no_layers_message(path));
    }

    let summary = format!(
        "\n{} layers, {} objects, {} unknown macros, {} unsupported commands",
        board.layers.len(),
        board.object_count(),
        unknown_macros,
        unsupported,
    );

    let board_name = document_name(path);

    prepare_board(&mut board);

    Ok(Loaded {
        board,
        board_name,
        summary,
        sources,
        panel_spec: None,
        film: None,
        unknown_macros,
        unsupported,
    })
}

/// The document name of a path: its file name, or a fallback for a directory.
fn document_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("board")
        .to_owned()
}

/// Whether a file name is a text file, which may hold an Altium drill file.
fn is_text_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".txt")
}

/// Why a path produced no layers, with a hint for known Altium reports.
fn no_layers_message(path: &std::path::Path) -> String {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let hint = match extension.as_str() {
        "apr" | "apr_lib" | "rul" | "drr" | "rep" | "extrep" | "ldp" => {
            " — this is an Altium report or rule file, not artwork"
        }
        _ => "",
    };
    format!(
        "{}: no Gerber or Excellon layers were found{hint}",
        path.display()
    )
}

/// The non-Gerber board formats, when the path is one of them.
fn load_special(path: &Path) -> Option<Result<Loaded, String>> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    if extension.as_deref() == Some("etchio") {
        return Some(load_project(path));
    }
    if etcharion_odbpp::is_job(path) {
        return Some(load_odb(path));
    }
    if etcharion_ipc2581::is_ipc2581(path) {
        return Some(load_ipc2581(path));
    }
    if path.is_file() && is_pcad(path) {
        return Some(load_pcad(path));
    }
    if extension.as_deref() == Some("dxf") {
        return Some(load_dxf(path));
    }
    None
}

pub(crate) fn source_files(path: &std::path::Path) -> Result<Vec<PathBuf>, String> {
    if path.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    let mut files = std::fs::read_dir(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|file| {
            file.is_file()
                && file
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        etcharion_gerber::is_gerber(name)
                            || etcharion_excellon::is_excellon(name)
                            || is_text_name(name)
                    })
        })
        .collect::<Vec<_>>();
    files.sort();
    if files.is_empty() {
        return Err(format!("no Gerber or Excellon files in {}", path.display()));
    }
    Ok(files)
}

pub(crate) fn read_waivers(path: &std::path::Path) -> Result<Vec<etcharion_dfm::Waiver>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("invalid waivers: {error}"))?;
    let array = value
        .as_array()
        .cloned()
        .or_else(|| {
            value
                .get("waivers")
                .and_then(serde_json::Value::as_array)
                .cloned()
        })
        .ok_or_else(|| "waivers must be a list or an object with `waivers`".to_owned())?;
    serde_json::from_value(serde_json::Value::Array(array))
        .map_err(|error| format!("invalid waiver: {error}"))
}

pub(crate) fn layer_extension(
    kind: etcharion_model::LayerKind,
    side: etcharion_model::LayerSide,
) -> &'static str {
    use etcharion_model::{LayerKind, LayerSide};
    match (kind, side) {
        (LayerKind::Copper, LayerSide::Top) => "gtl",
        (LayerKind::Copper, LayerSide::Bottom) => "gbl",
        (LayerKind::SolderMask, LayerSide::Top) => "gts",
        (LayerKind::SolderMask, LayerSide::Bottom) => "gbs",
        (LayerKind::Silkscreen, LayerSide::Top) => "gto",
        (LayerKind::Silkscreen, LayerSide::Bottom) => "gbo",
        (LayerKind::Paste, LayerSide::Top) => "gtp",
        (LayerKind::Paste, LayerSide::Bottom) => "gbp",
        (LayerKind::Outline, _) => "gm1",
        _ => "gbr",
    }
}

pub(crate) fn reference_key(reference: &str) -> (String, u64, String) {
    let split = reference
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(reference.len());
    let (prefix, rest) = reference.split_at(split);
    let digits = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    (
        prefix.to_ascii_lowercase(),
        rest[..digits].parse().unwrap_or(0),
        rest[digits..].to_ascii_lowercase(),
    )
}

pub(crate) fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

pub(crate) fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod report_tests {
    use super::*;

    #[test]
    fn a_partly_read_board_says_what_was_not_modelled() {
        let stats = etcharion_pcad::PcadStats {
            pads_without_style: 2,
            pads_without_shape: 1,
            texts_without_style: 0,
            pours_unfilled: 3,
        };
        let line = report_of(&stats);
        assert!(line.contains("2 pads without a style"), "{line}");
        assert!(line.contains("3 pours unfilled"), "{line}");
        assert!(!line.contains("texts"));
    }
}
