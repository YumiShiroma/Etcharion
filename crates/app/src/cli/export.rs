//! Layer output naming and writing.
//!
//! `Path::with_extension` replaces everything after the last dot, which quietly
//! collapsed panel instances onto one file. Keeping the naming here means the
//! export and panel commands share one rule and one collision check.

use std::path::PathBuf;

use etcharion_project::naming::{sanitize, unique};

/// Names an output file after the layer.
///
/// `Path::with_extension` replaces everything after the last dot, and a layer
/// name can carry more dots than a file extension. Replace the extension only
/// when the name really ends with a Gerber or Excellon one; otherwise append
/// the target extension.
///
/// The name is taken from the file itself, so it is sanitised first: it is one
/// path component, never a traversal and never absolute.
fn output_name(layer: &str, extension: &str) -> PathBuf {
    let layer = sanitize(layer);
    let stem = if etcharion_gerber::is_gerber(&layer) || etcharion_excellon::is_excellon(&layer) {
        std::path::Path::new(&layer)
            .file_stem()
            .map_or_else(|| layer.clone(), |stem| stem.to_string_lossy().into_owned())
    } else {
        layer
    };
    PathBuf::from(format!("{stem}.{extension}"))
}

/// Names a file by keeping the whole layer name and adding the extension.
///
/// Used when the tidy rule above would make two layers collide: `board.gtl`
/// and `board.gm1` both want `board.gbr`, and losing one of them is worse than
/// an extra suffix.
fn appended_name(layer: &str, extension: &str) -> PathBuf {
    let layer = sanitize(layer);
    let suffix = format!(".{extension}");
    if layer.ends_with(&suffix) {
        PathBuf::from(layer)
    } else {
        PathBuf::from(format!("{layer}{suffix}"))
    }
}

/// Writes every layer as Gerber or Excellon and reports how many were written.
///
/// Names are tidy (source extension replaced) when that is unambiguous, and
/// fall back to keeping the whole layer name when the tidy names collide. A
/// final collision gains a numeric suffix: a silent overwrite is a missing
/// layer in a fabrication package.
pub(crate) fn write_layers(
    board: &etcharion_model::Board,
    output: &std::path::Path,
    software: &str,
) -> Result<usize, String> {
    let all = (0..board.layers.len()).collect::<Vec<_>>();
    write_selected(board, output, software, &all)
}

/// Writes the selected layers as Gerber or Excellon from the Space origin.
///
/// The naming rules are the ones `write_layers` uses; the subset is resolved
/// first, so a collision is only reported among the files actually written.
pub(crate) fn write_selected(
    board: &etcharion_model::Board,
    output: &std::path::Path,
    software: &str,
    selected: &[usize],
) -> Result<usize, String> {
    write_selected_at(
        board,
        output,
        software,
        selected,
        None,
        Some(board.origins.space()),
    )
}

/// Writes Gerber and Excellon coordinates read from `datum`, when one is given.
///
/// The datum is the operator's zero: every object is copied and moved by
/// `-datum` before it is written, so the file's origin is the chosen point.
/// `None` keeps the historical absolute output. The stencil export passes its
/// own datum; every board export passes the Space origin.
pub(crate) fn write_selected_at(
    board: &etcharion_model::Board,
    output: &std::path::Path,
    software: &str,
    selected: &[usize],
    progress: Option<&etcharion_ui::Progress>,
    datum: Option<etcharion_model::Point>,
) -> Result<usize, String> {
    write_selected_with_options(
        board,
        output,
        software,
        selected,
        progress,
        datum,
        None,
        None,
        &etcharion_ui::ExportOptions::default(),
    )
}

/// Writes the selected layers with the options the dialog or the CLI chose.
///
/// The defaults are the bytes the writers produced before the options existed;
/// a package written without touching the dialog is unchanged. `Protel` names
/// only the file; clearing the X2 attributes leaves the polarity and the
/// generator, which the writer adds itself.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_selected_with_options(
    board: &etcharion_model::Board,
    output: &std::path::Path,
    software: &str,
    selected: &[usize],
    progress: Option<&etcharion_ui::Progress>,
    datum: Option<etcharion_model::Point>,
    frame: Option<&etcharion_model::Layer>,
    fiducials: Option<&etcharion_model::Layer>,
    options: &etcharion_ui::ExportOptions,
) -> Result<usize, String> {
    let mut layers = selected
        .iter()
        .filter_map(|index| board.layers.get(*index))
        .collect::<Vec<_>>();
    if let Some(frame) = frame {
        layers.push(frame);
    }
    if let Some(fiducials) = fiducials {
        layers.push(fiducials);
    }
    let extensions = layers
        .iter()
        .map(|layer| {
            if layer.kind() == etcharion_model::LayerKind::Drill {
                "drl"
            } else if options.gerber_names == etcharion_ui::GerberNames::Protel {
                crate::cli::layer_extension(layer.kind(), layer.side)
            } else {
                "gbr"
            }
        })
        .collect::<Vec<_>>();
    let names = output_names(board, &layers, &extensions, options);

    // One drill document for the whole board: its plated and non-plated tools
    // share a table and a `;TYPE` section, so the folder gets one file named
    // after its own folder rather than one per layer.
    if options.drill_files == etcharion_ui::DrillFiles::Single {
        let drills = layers
            .iter()
            .copied()
            .filter(|layer| layer.kind() == etcharion_model::LayerKind::Drill)
            .collect::<Vec<_>>();
        if !drills.is_empty() {
            let stem = output.file_name().map_or_else(
                || "drill".to_owned(),
                |stem| stem.to_string_lossy().into_owned(),
            );
            let target = free_target(output, &output_name(&stem, "drl"));
            let text = etcharion_excellon::excellon_text_merged(&drills, drill_format(options));
            std::fs::write(&target, text)
                .map_err(|error| format!("cannot write {}: {error}", target.display()))?;
            if let Some(progress) = progress {
                progress.advance();
            }
            return Ok(1);
        }
    }

    let mut written = 0;
    for ((layer, extension), name) in layers.iter().zip(&extensions).zip(names) {
        if progress.is_some_and(etcharion_ui::Progress::cancelled) {
            return Err("cancelled".to_owned());
        }
        let moved;
        let source = if let Some(datum) = datum {
            moved = etcharion_ops::read_from(layer, datum);
            &moved
        } else {
            *layer
        };
        let text = if *extension == "drl" {
            etcharion_excellon::excellon_text_with(source, drill_format(options))
        } else if options.x2_attributes {
            etcharion_gerber::gerber_text_with(source, software, gerber_format(options))
        } else {
            // `FilePolarity` and `GenerationSoftware` are written by the
            // writer itself; everything else in the map is information a
            // consumer may or may not want.
            let mut bare = source.clone();
            bare.attributes.clear();
            etcharion_gerber::gerber_text_with(&bare, software, gerber_format(options))
        };
        // A customer folder may already hold a file with this name: a job's
        // own Frame.gbr, an earlier export, a release package. Replacing it
        // would destroy data the operator never handed us, so the new file
        // steps aside instead.
        let target = free_target(output, &name);
        std::fs::write(&target, text)
            .map_err(|error| format!("cannot write {}: {error}", target.display()))?;
        written += 1;
        if let Some(progress) = progress {
            progress.advance();
        }
    }
    Ok(written)
}

/// The file name of every layer in the package.
fn output_names(
    board: &etcharion_model::Board,
    layers: &[&etcharion_model::Layer],
    extensions: &[&str],
    options: &etcharion_ui::ExportOptions,
) -> Vec<std::path::PathBuf> {
    let kicad = options.gerber_names == etcharion_ui::GerberNames::Kicad;
    let inner = if kicad {
        inner_copper_numbers(board)
    } else {
        std::collections::BTreeMap::new()
    };
    let mut names = layers
        .iter()
        .zip(extensions)
        .map(|(layer, extension)| {
            if kicad {
                kicad_name(layer, extension, inner.get(&layer.name).copied())
            } else {
                output_name(&layer.name, extension)
            }
        })
        .collect::<Vec<_>>();
    // A KiCad name is already unique by kind and side; a second layer of the
    // same kind gains a number below, so the fallback is only for the
    // as-the-layer and Protel naming.
    if !kicad {
        let distinct = names.iter().collect::<std::collections::BTreeSet<_>>();
        if distinct.len() != names.len() {
            names = layers
                .iter()
                .zip(extensions)
                .map(|(layer, extension)| appended_name(&layer.name, extension))
                .collect();
        }
    }
    // Two names that differ only in a character the sanitiser replaces still
    // land on one file; the second gains a number rather than replacing the
    // first. A silent overwrite is a missing layer in a fabrication package.
    let mut seen = std::collections::BTreeSet::new();
    names
        .into_iter()
        .map(|name| PathBuf::from(unique(name.to_string_lossy().into_owned(), &mut seen)))
        .collect::<Vec<_>>()
}

/// The number of each inner copper layer, in board order.
fn inner_copper_numbers(
    board: &etcharion_model::Board,
) -> std::collections::BTreeMap<String, usize> {
    let mut numbers = std::collections::BTreeMap::new();
    let mut next = 1;
    for layer in &board.layers {
        if layer.kind() == etcharion_model::LayerKind::Copper
            && layer.side == etcharion_model::LayerSide::Inner
        {
            numbers.insert(layer.name.clone(), next);
            next += 1;
        }
    }
    numbers
}

/// The layer name without a trailing Gerber function token.
fn kicad_stem(name: &str) -> &str {
    let Some((stem, token)) = name.rsplit_once(['-', '.']) else {
        return name;
    };
    if etcharion_gerber::is_gerber(&format!("layer.{token}")) {
        stem
    } else {
        name
    }
}

/// A KiCad-style name, the way its plots are called.
fn kicad_name(
    layer: &etcharion_model::Layer,
    extension: &str,
    inner: Option<usize>,
) -> std::path::PathBuf {
    let stem = sanitize(kicad_stem(&layer.name));
    if layer.kind() == etcharion_model::LayerKind::Drill {
        let lower = stem.to_ascii_lowercase();
        let stem = if lower.ends_with("-npth") {
            &stem[..stem.len() - 5]
        } else if lower.ends_with("-pth") {
            &stem[..stem.len() - 4]
        } else {
            stem.as_str()
        };
        let plating = if layer
            .drill_tools
            .values()
            .any(|tool| tool.plating == etcharion_model::Plating::Plated)
        {
            "PTH"
        } else if layer
            .drill_tools
            .values()
            .any(|tool| tool.plating == etcharion_model::Plating::NonPlated)
        {
            "NPTH"
        } else {
            "Drill"
        };
        return std::path::PathBuf::from(format!("{stem}-{plating}.{extension}"));
    }
    use etcharion_model::{LayerKind, LayerSide};
    let function = match (layer.kind(), layer.side) {
        (LayerKind::Copper, LayerSide::Top) => "F_Cu".to_owned(),
        (LayerKind::Copper, LayerSide::Bottom) => "B_Cu".to_owned(),
        (LayerKind::Copper, LayerSide::Inner) => format!("In{}_Cu", inner.unwrap_or(1)),
        (LayerKind::Paste, LayerSide::Top) => "F_Paste".to_owned(),
        (LayerKind::Paste, LayerSide::Bottom) => "B_Paste".to_owned(),
        (LayerKind::SolderMask, LayerSide::Top) => "F_Mask".to_owned(),
        (LayerKind::SolderMask, LayerSide::Bottom) => "B_Mask".to_owned(),
        (LayerKind::Silkscreen, LayerSide::Top) => "F_Silkscreen".to_owned(),
        (LayerKind::Silkscreen, LayerSide::Bottom) => "B_Silkscreen".to_owned(),
        (LayerKind::Outline, _) => "Edge_Cuts".to_owned(),
        _ => "User".to_owned(),
    };
    std::path::PathBuf::from(format!("{stem}-{function}.{extension}"))
}

/// The Gerber units and coordinate precision the dialog or the CLI chose.
fn gerber_format(options: &etcharion_ui::ExportOptions) -> etcharion_gerber::Format {
    etcharion_gerber::Format {
        units: match options.gerber_units {
            etcharion_ui::ExportUnits::Mm => etcharion_gerber::Units::Millimetres,
            etcharion_ui::ExportUnits::Mil => etcharion_gerber::Units::Inches,
        },
        precision: match options.gerber_precision {
            etcharion_ui::GerberPrecision::Four => etcharion_gerber::Precision::Four,
            etcharion_ui::GerberPrecision::Five => etcharion_gerber::Precision::Five,
            etcharion_ui::GerberPrecision::Six => etcharion_gerber::Precision::Six,
        },
    }
}

/// The Excellon units and zero suppression the dialog or the CLI chose.
fn drill_format(options: &etcharion_ui::ExportOptions) -> etcharion_excellon::Format {
    etcharion_excellon::Format {
        units: match options.drill_units {
            etcharion_ui::ExportUnits::Mm => etcharion_excellon::Units::Millimetres,
            etcharion_ui::ExportUnits::Mil => etcharion_excellon::Units::Mils,
        },
        zeros: match options.drill_zeros {
            etcharion_ui::DrillZeros::Decimal => etcharion_excellon::Zeros::Decimal,
            etcharion_ui::DrillZeros::Leading => etcharion_excellon::Zeros::Leading,
            etcharion_ui::DrillZeros::Trailing => etcharion_excellon::Zeros::Trailing,
        },
        slots: match options.drill_slots {
            etcharion_ui::DrillSlots::Routed => etcharion_excellon::Slots::Routed,
            etcharion_ui::DrillSlots::G85 => etcharion_excellon::Slots::G85,
        },
        field: match options.drill_format {
            etcharion_ui::DrillFormat::Auto => etcharion_excellon::Field::Auto,
            etcharion_ui::DrillFormat::TwoFour => etcharion_excellon::Field::TwoFour,
            etcharion_ui::DrillFormat::ThreeThree => etcharion_excellon::Field::ThreeThree,
        },
    }
}

/// The path a new file may take, stepping aside for what is already there.
///
/// `Frame.gbr` becomes `Frame-1.gbr`, then `Frame-2.gbr`, and so on. The export
/// never replaces a file it did not write in this run.
fn free_target(directory: &std::path::Path, name: &std::path::Path) -> std::path::PathBuf {
    let target = directory.join(name);
    if !target.exists() {
        return target;
    }
    let stem = name.file_stem().map_or_else(
        || "export".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let extension = name
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned());
    for number in 1.. {
        let candidate = match &extension {
            Some(extension) => format!("{stem}-{number}.{extension}"),
            None => format!("{stem}-{number}"),
        };
        let path = directory.join(candidate);
        if !path.exists() {
            return path;
        }
    }
    unreachable!("a counter that never ran out")
}

/// A copy of the whole board read from `datum`.
///
/// ODB++ and IPC-2581 have no datum parameter because they write the board,
/// components included, as one document. The copy moves every layer through
/// the same [`etcharion_ops::read_from`] the Gerber writer uses and shifts each
/// component and pin by the same amount, so every writer agrees.
#[must_use]
pub(crate) fn board_at(
    board: &etcharion_model::Board,
    datum: etcharion_model::Point,
) -> etcharion_model::Board {
    let shift = |point: etcharion_model::Point| {
        etcharion_model::Point::new(point.x - datum.x, point.y - datum.y)
    };
    let mut out = board.clone();
    out.layers = board
        .layers
        .iter()
        .map(|layer| etcharion_ops::read_from(layer, datum))
        .collect();
    for component in &mut out.components {
        component.position = shift(component.position);
        for pin in &mut component.pins {
            pin.position = shift(pin.position);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{drill_format, free_target, gerber_format, output_name, unique};

    use etcharion_model::{
        Aperture, ApertureShape, Board, DrillTool, Layer, LayerKind, LayerSide, Nm, ObjectKind,
        OriginKind, Plating, Point,
    };

    #[test]
    fn the_gerber_units_and_precision_reach_the_writer() {
        let mut options = etcharion_ui::ExportOptions::default();
        assert_eq!(
            gerber_format(&options),
            etcharion_gerber::Format::default(),
            "the default stays the bytes of before"
        );
        options.gerber_units = etcharion_ui::ExportUnits::Mil;
        options.gerber_precision = etcharion_ui::GerberPrecision::Four;
        let format = gerber_format(&options);
        assert_eq!(format.units, etcharion_gerber::Units::Inches);
        assert_eq!(format.precision, etcharion_gerber::Precision::Four);
    }

    #[test]
    fn the_drill_options_reach_the_writer() {
        let mut options = etcharion_ui::ExportOptions::default();
        assert_eq!(
            drill_format(&options).units,
            etcharion_excellon::Units::Millimetres,
            "the default stays the bytes of before"
        );
        options.drill_units = etcharion_ui::ExportUnits::Mil;
        options.drill_zeros = etcharion_ui::DrillZeros::Leading;
        let format = drill_format(&options);
        assert_eq!(format.units, etcharion_excellon::Units::Mils);
        assert_eq!(format.zeros, etcharion_excellon::Zeros::Leading);
    }

    #[test]
    fn kicad_names_follow_the_layer_function() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("board");
        std::fs::create_dir(&folder).unwrap();
        let mut board = Board::new();
        for (name, kind, side) in [
            ("sample-GTL", LayerKind::Copper, LayerSide::Top),
            ("sample-GTP", LayerKind::Paste, LayerSide::Top),
            ("sample-GM1", LayerKind::Outline, LayerSide::None),
        ] {
            board.push(Layer::new(name, kind, side));
        }
        let mut drill = Layer::new("sample-PTH", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        drill.drill_tools.insert(
            1,
            DrillTool {
                plating: Plating::Plated,
                ..DrillTool::default()
            },
        );
        drill.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(1_000_000), Nm::new(1_000_000))],
            &[],
        );
        board.push(drill);
        let options = etcharion_ui::ExportOptions {
            gerber_names: etcharion_ui::GerberNames::Kicad,
            ..etcharion_ui::ExportOptions::default()
        };
        super::write_selected_with_options(
            &board,
            &folder,
            "etcharion",
            &[0, 1, 2, 3],
            None,
            None,
            None,
            None,
            &options,
        )
        .expect("the package is written");
        for name in [
            "sample-F_Cu.gbr",
            "sample-F_Paste.gbr",
            "sample-Edge_Cuts.gbr",
            "sample-PTH.drl",
        ] {
            assert!(folder.join(name).exists(), "{name} missing");
        }
    }

    #[test]
    fn a_single_drill_file_merges_the_board_layers() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("board");
        std::fs::create_dir(&folder).unwrap();
        let mut board = Board::new();
        for (name, plating, x) in [
            ("PTH", Plating::Plated, 1_000_000i64),
            ("NPTH", Plating::NonPlated, 5_000_000),
        ] {
            let mut layer = Layer::new(name, LayerKind::Drill, LayerSide::None);
            layer.apertures.insert(
                1,
                Aperture {
                    code: 1,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(1_000_000),
                    },
                },
            );
            layer.drill_tools.insert(
                1,
                DrillTool {
                    plating,
                    ..DrillTool::default()
                },
            );
            layer.add_object(
                ObjectKind::Flash,
                1,
                Nm::ZERO,
                &[Point::new(Nm::new(x), Nm::ZERO)],
                &[],
            );
            board.push(layer);
        }
        let options = etcharion_ui::ExportOptions {
            drill_files: etcharion_ui::DrillFiles::Single,
            ..etcharion_ui::ExportOptions::default()
        };
        let written = super::write_selected_with_options(
            &board,
            &folder,
            "etcharion",
            &[0, 1],
            None,
            None,
            None,
            None,
            &options,
        )
        .expect("the drill file is written");
        assert_eq!(written, 1);
        let text = std::fs::read_to_string(folder.join("board.drl")).expect("one file");
        assert!(text.contains(";TYPE=PLATED"), "{text}");
        assert!(text.contains(";TYPE=NON_PLATED"), "{text}");
    }

    #[test]
    fn an_existing_file_is_not_replaced_by_a_new_export() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Frame.gbr"), b"the job's own frame").unwrap();
        let chosen = free_target(dir.path(), std::path::Path::new("Frame.gbr"));
        assert_eq!(chosen.file_name().unwrap(), "Frame-1.gbr");
        assert_eq!(
            std::fs::read(dir.path().join("Frame.gbr")).unwrap(),
            b"the job's own frame",
            "the file that was there stays untouched"
        );
        // A second export steps again rather than joining the first.
        std::fs::write(&chosen, b"the first export").unwrap();
        let next = free_target(dir.path(), std::path::Path::new("Frame.gbr"));
        assert_eq!(next.file_name().unwrap(), "Frame-2.gbr");
        // A free name is used as it is.
        let free = free_target(dir.path(), std::path::Path::new("Paste.gbr"));
        assert_eq!(free.file_name().unwrap(), "Paste.gbr");
    }

    #[test]
    fn a_written_layer_reads_from_the_datum_it_was_given() {
        let mut layer = Layer::new("F_Paste", LayerKind::Paste, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(30_000_000), Nm::new(40_000_000)),
                Point::new(Nm::new(35_000_000), Nm::new(45_000_000)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        let datum = Point::new(Nm::new(30_000_000), Nm::new(40_000_000));
        let dir = tempfile::tempdir().unwrap();

        super::write_selected_at(&board, dir.path(), "etcharion", &[0], None, Some(datum))
            .expect("the layer is written");
        let bytes = std::fs::read(dir.path().join("F_Paste.gbr")).expect("the file exists");
        let parsed = etcharion_gerber::parse("F_Paste.gbr", &bytes).expect("a valid Gerber");
        let points = parsed.layer.object_points(&parsed.layer.objects[0]);
        assert_eq!(
            points[0],
            Point::new(Nm::new(0), Nm::new(0)),
            "the datum became the origin"
        );
        assert_eq!(
            points[1],
            Point::new(Nm::new(5_000_000), Nm::new(5_000_000))
        );

        let absolute = tempfile::tempdir().unwrap();
        super::write_selected_at(&board, absolute.path(), "etcharion", &[0], None, None)
            .expect("the layer is written");
        let bytes = std::fs::read(absolute.path().join("F_Paste.gbr")).expect("the file exists");
        let parsed = etcharion_gerber::parse("F_Paste.gbr", &bytes).expect("a valid Gerber");
        assert_eq!(
            parsed.layer.object_points(&parsed.layer.objects[0])[0],
            Point::new(Nm::new(30_000_000), Nm::new(40_000_000)),
            "no datum keeps absolute coordinates"
        );
    }

    #[test]
    fn a_board_export_subtracts_the_space_origin() {
        let mut layer = Layer::new("F_Cu", LayerKind::Copper, LayerSide::Top);
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(30_000_000), Nm::new(40_000_000)),
                Point::new(Nm::new(35_000_000), Nm::new(45_000_000)),
            ],
            &[],
        );
        let mut board = Board::new();
        board.push(layer);
        board.origins.set(
            OriginKind::Space,
            Some(Point::new(Nm::new(10_000_000), Nm::new(20_000_000))),
        );

        let moved = tempfile::tempdir().unwrap();
        super::write_layers(&board, moved.path(), "etcharion").expect("the layer is written");
        let bytes = std::fs::read(moved.path().join("F_Cu.gbr")).expect("the file exists");
        let parsed = etcharion_gerber::parse("F_Cu.gbr", &bytes).expect("a valid Gerber");
        assert_eq!(
            parsed.layer.object_points(&parsed.layer.objects[0])[0],
            Point::new(Nm::new(20_000_000), Nm::new(20_000_000)),
            "the Space origin became the origin"
        );

        board.origins.set(OriginKind::Space, Some(Point::ORIGIN));
        let raw = tempfile::tempdir().unwrap();
        super::write_layers(&board, raw.path(), "etcharion").expect("the layer is written");
        let bytes = std::fs::read(raw.path().join("F_Cu.gbr")).expect("the file exists");
        let parsed = etcharion_gerber::parse("F_Cu.gbr", &bytes).expect("a valid Gerber");
        assert_eq!(
            parsed.layer.object_points(&parsed.layer.objects[0])[0],
            Point::new(Nm::new(30_000_000), Nm::new(40_000_000)),
            "a zero origin leaves the raw coordinate"
        );
    }

    #[test]
    fn a_stencil_frame_is_written_from_the_paste_datum() {
        let mut board = Board::new();
        board.push(Layer::new("F_Paste", LayerKind::Paste, LayerSide::Top));
        // The window places the frame's centre on the stencil datum; the writer
        // subtracts the same datum, so the file carries the frame's own numbers
        // around zero, exactly as the paste does.
        let datum = Point::new(Nm::new(30_000_000), Nm::new(40_000_000));
        let mut frame = Layer::new("Frame", LayerKind::Outline, LayerSide::None);
        frame.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(datum.x.get() - 5_000_000), datum.y),
                Point::new(Nm::new(datum.x.get() + 5_000_000), datum.y),
            ],
            &[],
        );
        let dir = tempfile::tempdir().unwrap();
        let written = super::write_selected_with_options(
            &board,
            dir.path(),
            "etcharion",
            &[0],
            None,
            Some(datum),
            Some(&frame),
            None,
            &etcharion_ui::ExportOptions::default(),
        )
        .expect("the paste and the frame are written");
        assert_eq!(written, 2);
        let bytes = std::fs::read(dir.path().join("Frame.gbr")).expect("the frame file exists");
        let parsed = etcharion_gerber::parse("Frame.gbr", &bytes).expect("a valid Gerber");
        assert_eq!(
            parsed.layer.object_points(&parsed.layer.objects[0]),
            &[
                Point::new(Nm::new(-5_000_000), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(0)),
            ]
        );
    }

    #[test]
    fn a_protel_package_names_its_files_by_extension() {
        let mut board = Board::new();
        board.push(Layer::new("board-F_Cu", LayerKind::Copper, LayerSide::Top));
        board.push(Layer::new(
            "board-B_Cu",
            LayerKind::Copper,
            LayerSide::Bottom,
        ));
        board.push(Layer::new(
            "board-F_Paste",
            LayerKind::Paste,
            LayerSide::Top,
        ));
        let dir = tempfile::tempdir().unwrap();
        let options = etcharion_ui::ExportOptions {
            gerber_names: etcharion_ui::GerberNames::Protel,
            ..etcharion_ui::ExportOptions::default()
        };
        let written = super::write_selected_with_options(
            &board,
            dir.path(),
            "etcharion",
            &[0, 1, 2],
            None,
            None,
            None,
            None,
            &options,
        )
        .expect("the layers are written");
        assert_eq!(written, 3);
        for name in ["board-F_Cu.gtl", "board-B_Cu.gbl", "board-F_Paste.gtp"] {
            assert!(dir.path().join(name).exists(), "{name} is missing");
        }
    }

    #[test]
    fn clearing_the_x2_attributes_keeps_polarity_and_the_generator() {
        let mut layer = Layer::new("F_Cu", LayerKind::Copper, LayerSide::Top);
        layer
            .attributes
            .insert(".FileFunction".to_owned(), "Copper,L1,Top".to_owned());
        layer.attributes.insert(".N".to_owned(), "GND".to_owned());
        let mut board = Board::new();
        board.push(layer);
        let dir = tempfile::tempdir().unwrap();
        let options = etcharion_ui::ExportOptions {
            x2_attributes: false,
            ..etcharion_ui::ExportOptions::default()
        };
        super::write_selected_with_options(
            &board,
            dir.path(),
            "etcharion",
            &[0],
            None,
            None,
            None,
            None,
            &options,
        )
        .expect("the layer is written");
        let text = std::fs::read_to_string(dir.path().join("F_Cu.gbr")).expect("the file exists");
        assert!(!text.contains(".FileFunction"), "{text}");
        assert!(!text.contains(".N,"), "{text}");
        assert!(text.contains("%TF.FilePolarity,Positive*%"), "{text}");
        assert!(text.contains("%TF.GenerationSoftware,"), "{text}");
    }

    #[test]
    fn a_stencil_fiducial_layer_is_written_from_the_paste_datum() {
        let mut board = Board::new();
        board.push(Layer::new("F_Paste", LayerKind::Paste, LayerSide::Top));
        let datum = Point::new(Nm::new(30_000_000), Nm::new(40_000_000));
        let mut fiducials = Layer::with_type(
            "Fiducials",
            etcharion_model::LayerType::Fiducial,
            LayerSide::None,
        );
        fiducials.apertures.insert(
            1,
            etcharion_model::Aperture {
                code: 1,
                shape: etcharion_model::ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        fiducials.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(
                Nm::new(datum.x.get() + 2_000_000),
                Nm::new(datum.y.get() + 3_000_000),
            )],
            &[],
        );
        let dir = tempfile::tempdir().unwrap();
        let written = super::write_selected_with_options(
            &board,
            dir.path(),
            "etcharion",
            &[0],
            None,
            Some(datum),
            None,
            Some(&fiducials),
            &etcharion_ui::ExportOptions::default(),
        )
        .expect("the paste and the fiducials are written");
        assert_eq!(written, 2);
        let bytes =
            std::fs::read(dir.path().join("Fiducials.gbr")).expect("the fiducial file exists");
        let parsed = etcharion_gerber::parse("Fiducials.gbr", &bytes).expect("a valid Gerber");
        assert_eq!(
            parsed.layer.object_points(&parsed.layer.objects[0]),
            &[Point::new(Nm::new(2_000_000), Nm::new(3_000_000))]
        );
    }

    #[test]
    fn a_source_extension_is_replaced() {
        assert_eq!(
            output_name("board.gbl", "gbr"),
            std::path::Path::new("board.gbr")
        );
        assert_eq!(
            output_name("board.drl", "drl"),
            std::path::Path::new("board.drl")
        );
        assert_eq!(
            output_name("board.gtl", "gbr"),
            std::path::Path::new("board.gbr")
        );
    }

    #[test]
    fn a_dotted_layer_name_keeps_its_suffix() {
        // The bug: all four names collapsed to `board.gbl.gbr`.
        let names: Vec<_> = ["c0r0", "c0r1", "c1r0", "c1r1"]
            .iter()
            .map(|instance| output_name(&format!("board.gbl.{instance}"), "gbr"))
            .collect();
        let unique: std::collections::BTreeSet<_> = names.iter().collect();
        assert_eq!(unique.len(), 4, "instances must not share a file name");
        assert_eq!(
            names[0],
            std::path::Path::new("board.gbl.c0r0.gbr"),
            "the instance suffix must survive"
        );
    }

    #[test]
    fn a_name_without_an_extension_gains_one() {
        assert_eq!(
            output_name("Panel_Outline", "gbr"),
            std::path::Path::new("Panel_Outline.gbr")
        );
        assert_eq!(
            output_name("Fiducials", "gbr"),
            std::path::Path::new("Fiducials.gbr")
        );
    }

    #[test]
    fn a_name_from_the_file_never_leaves_the_output_directory() {
        // `%LN` and a manifest both set a layer name; none of these may become
        // a path, an absolute name or a hidden file.
        for name in [
            "../../../etc/passwd",
            "..\\..\\x",
            "/abs/path",
            "C:\\x",
            "...",
        ] {
            let named = output_name(name, "gbr");
            assert!(!named.is_absolute(), "{name:?} became {named:?}");
            assert_eq!(named.components().count(), 1, "{name:?} became {named:?}");
            assert!(
                !named.to_string_lossy().contains('/') && !named.to_string_lossy().contains('\\'),
                "{name:?} became {named:?}"
            );
            assert!(
                !named.to_string_lossy().starts_with('.'),
                "{name:?} became {named:?}"
            );
        }
        assert_eq!(
            output_name("Плата-1.gtl", "gbr"),
            std::path::Path::new("Плата-1.gbr")
        );
    }

    #[test]
    fn two_layers_whose_names_sanitise_alike_get_distinct_files() {
        let mut used = std::collections::BTreeSet::new();
        let first = unique(
            output_name("a/b", "gbr").to_string_lossy().into_owned(),
            &mut used,
        );
        let second = unique(
            output_name("a\\b", "gbr").to_string_lossy().into_owned(),
            &mut used,
        );
        assert_eq!(first, "a_b.gbr");
        assert_eq!(second, "a_b-2.gbr");
    }
}
