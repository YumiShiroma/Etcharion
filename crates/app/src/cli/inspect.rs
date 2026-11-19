//! Inspection commands: info, debris, parts, positions, BOM, nets, points.

use super::source::{self, Artwork};
use super::*;
use etcharion_excellon::parse as parse_drill;
use etcharion_model::{Board, Nm};
use etcharion_ui::{PartFrame, part_frame};
use std::path::PathBuf;

mod report;
mod testpoints;

pub(crate) use report::{bom_csv, positions_csv};
use report::{border_note, drill_metrics, geometry_bounds, info_json};
use testpoints::{
    parse_testpoint_args, print_testpoint_json, print_testpoint_table, write_testpoint_csv,
    write_testpoint_netlist,
};

pub(crate) fn info(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut json = false;
    let mut nets = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--nets" => nets = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => path = Some(other),
        }
    }
    let Some(path) = path else {
        eprintln!("info needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let drill_count: usize = loaded
        .board
        .layers
        .iter()
        .filter(|layer| layer.kind() == etcharion_model::LayerKind::Drill)
        .map(|layer| layer.objects.len())
        .sum();
    // Drills are reported separately, as the reference implementation does:
    // `layer_count` and `object_count` describe the artwork.
    let artwork_layers = loaded
        .board
        .layers
        .iter()
        .filter(|layer| layer.kind() != etcharion_model::LayerKind::Drill)
        .count();
    let artwork_objects: usize = loaded
        .board
        .layers
        .iter()
        .filter(|layer| layer.kind() != etcharion_model::LayerKind::Drill)
        .map(|layer| layer.objects.len())
        .sum();
    let bbox = geometry_bounds(&loaded.board);
    let bbox_mm = bbox.map(|bbox| {
        [
            bbox.min().x.to_mm(),
            bbox.min().y.to_mm(),
            bbox.max().x.to_mm(),
            bbox.max().y.to_mm(),
        ]
    });
    let (drill_tools, slots) = drill_metrics(&loaded.board);

    let net_count = if nets {
        Some(etcharion_netlist::extract(&loaded.board).nets.len())
    } else {
        None
    };

    if json {
        let value = info_json(
            &loaded.board,
            &loaded.board_name,
            artwork_layers,
            artwork_objects,
            drill_count,
            net_count,
        );
        let mut value = value;
        value["unknown_macros"] = serde_json::json!(loaded.unknown_macros);
        value["unsupported_commands"] = serde_json::json!(loaded.unsupported);
        value["drill_tools"] = serde_json::json!(drill_tools);
        value["drill_slots"] = serde_json::json!(slots);
        match serde_json::to_string_pretty(&value) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("info: {error}");
                return 1;
            }
        }
        return 0;
    }

    println!("{}", loaded.board_name);
    println!("  layers: {artwork_layers}");
    println!("  objects: {artwork_objects}");
    println!("  drills: {drill_count}");
    println!("  components: {}", loaded.board.component_count());
    if let Some(nets) = net_count {
        println!("  nets: {nets}");
    }
    if let Some([min_x, min_y, max_x, max_y]) = bbox_mm {
        println!("  bounds: {:.3} x {:.3} mm", max_x - min_x, max_y - min_y);
    }
    if let Some(note) = border_note(&loaded.board) {
        println!("{note}");
    }
    println!(
        "  stackup: {:.3} mm",
        loaded.board.stackup.total_thickness().to_mm()
    );
    for layer in &loaded.board.layers {
        println!(
            "  {:<32} {:>8}  {:?} {:?}",
            layer.name,
            layer.objects.len(),
            layer.kind(),
            layer.side
        );
    }
    0
}

pub(crate) fn debris(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut json = false;
    let mut outside = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--outside-border" => outside = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => path = Some(other),
        }
    }
    let Some(path) = path else {
        eprintln!("debris needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let report = etcharion_diff::debris::scan(&loaded.board);
    let outside_groups = if outside {
        etcharion_diff::debris::outside_border(&loaded.board)
    } else {
        Vec::new()
    };

    if json {
        let mut value = match serde_json::to_value(&report) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("debris: {error}");
                return 1;
            }
        };
        if outside {
            value["outside"] = serde_json::json!(outside_groups);
        }
        match serde_json::to_string_pretty(&value) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("debris: {error}");
                return 1;
            }
        }
        return 0;
    }

    println!(
        "debris: {} zero-length, {} duplicate groups, {} missing apertures",
        report.zero_length.len(),
        report.duplicates.len(),
        report.missing_aperture.len()
    );
    for item in report.zero_length.iter().take(20) {
        println!(
            "  zero-length  {:<24} {}  {:.3}, {:.3} mm",
            item.layer,
            item.kind,
            Nm::new(item.position[0]).to_mm(),
            Nm::new(item.position[1]).to_mm()
        );
    }
    for group in report.duplicates.iter().take(20) {
        println!(
            "  duplicate    {:<24} {} x{}  {:.3}, {:.3} mm",
            group.layer,
            group.kind,
            group.count,
            Nm::new(group.position[0]).to_mm(),
            Nm::new(group.position[1]).to_mm()
        );
    }
    for item in report.missing_aperture.iter().take(20) {
        println!(
            "  no aperture  {:<24} {}  {:.3}, {:.3} mm",
            item.layer,
            item.kind,
            Nm::new(item.position[0]).to_mm(),
            Nm::new(item.position[1]).to_mm()
        );
    }
    if report.total() > 60 {
        println!("  ... {} more", report.total() - 60);
    }
    if outside {
        let objects: usize = outside_groups.iter().map(|group| group.count).sum();
        println!(
            "outside: {} groups, {objects} objects past the border",
            outside_groups.len()
        );
        for group in outside_groups.iter().take(20) {
            println!(
                "  outside      {:<24} {} x{}  {:.3} mm  {:.3}, {:.3} mm",
                group.layer,
                group.kind,
                group.count,
                group.overshoot as f64 / 1e6,
                Nm::new(group.position[0]).to_mm(),
                Nm::new(group.position[1]).to_mm()
            );
        }
    }
    0
}

/// The parts table as text, in the datum frame the window shows.
pub(crate) fn parts(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut json = false;
    let mut frames = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--frames" => frames = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => path = Some(other),
        }
    }
    let Some(path) = path else {
        eprintln!("parts needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    if frames {
        return part_frames(&loaded.board, json);
    }

    if json {
        match serde_json::to_string_pretty(&loaded.board.components) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("parts: {error}");
                return 1;
            }
        }
        return 0;
    }

    if loaded.board.components.is_empty() {
        println!("no placed components");
        return 0;
    }
    println!(
        "{} components on the {}",
        loaded.board.components.len(),
        loaded.board_name
    );
    for component in &loaded.board.components {
        let position = loaded.board.origins.read(component.centroid());
        println!(
            "  {:<10} {:<18} {:<28} {:?}  {:.3}, {:.3} mm  {}/{} pins",
            component.reference,
            component.value,
            component.footprint,
            component.side,
            position.x.to_mm(),
            position.y.to_mm(),
            component.connected_pins(),
            component.pins.len()
        );
    }
    0
}

/// The frame the viewer draws for every part, as numbers.
///
/// The corners come from [`part_frame`], the function the shell draws with, so
/// `--frames` checks the drawing instead of repeating its arithmetic. A part
/// with no frame at all is skipped, exactly as the viewer skips it.
fn part_frames(board: &Board, json: bool) -> i32 {
    if json {
        let value = part_frames_json(board);
        match serde_json::to_string_pretty(&value) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("parts: {error}");
                return 1;
            }
        }
        return 0;
    }
    for (reference, frame) in part_frame_rows(board) {
        println!("{}", frame_line(reference, &frame));
    }
    0
}

/// The reference and frame of every part that has one.
///
/// The frame comes back absolute from [`part_frame`], because the viewer draws
/// in world millimetres; a report is a readout, so it is shifted into the
/// operator's datum here. Both the text and the JSON go through this list, so a
/// corner and the centroid beside it are always measured from the same point.
fn part_frame_rows(board: &Board) -> Vec<(&str, PartFrame)> {
    let datum = board.origins.space();
    let origin = [datum.x.to_mm(), datum.y.to_mm()];
    board
        .components
        .iter()
        .enumerate()
        .filter_map(|(index, component)| {
            let mut frame = part_frame(board, index, None)?;
            frame.centroid[0] -= origin[0];
            frame.centroid[1] -= origin[1];
            for corner in &mut frame.corners {
                corner[0] -= origin[0] as f32;
                corner[1] -= origin[1] as f32;
            }
            Some((component.reference.as_str(), frame))
        })
        .collect()
}

/// One `parts --frames` line: reference, centroid and the four corners.
fn frame_line(reference: &str, frame: &PartFrame) -> String {
    let corners = frame
        .corners
        .iter()
        .map(|corner| format!("{:.2},{:.2}", corner[0], corner[1]))
        .collect::<Vec<_>>()
        .join("  ");
    format!(
        "{reference}  centre {:.3}, {:.3}  frame {corners}",
        frame.centroid[0], frame.centroid[1]
    )
}

/// The same frames as a JSON report, rounded to a thousandth of a millimetre.
fn part_frames_json(board: &Board) -> Vec<serde_json::Value> {
    part_frame_rows(board)
        .into_iter()
        .map(|(reference, frame)| {
            serde_json::json!({
                "reference": reference,
                "centroid_mm": [
                    rounded(frame.centroid[0]),
                    rounded(frame.centroid[1]),
                ],
                "corners_mm": frame.corners.map(|corner| [
                    rounded(f64::from(corner[0])),
                    rounded(f64::from(corner[1])),
                ]),
            })
        })
        .collect()
}

/// Rounds millimetres to a thousandth.
fn rounded(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

pub(crate) fn positions(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut output: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a path");
                    return 2;
                };
                output = Some(PathBuf::from(value));
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => {
                path = Some(other);
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("positions needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let Some(csv) = positions_csv(&loaded.board) else {
        eprintln!("positions: the board has no components");
        return 1;
    };
    let components = &loaded.board.components;

    if let Some(path) = output {
        if let Err(error) = std::fs::write(&path, &csv) {
            eprintln!("positions: cannot write {}: {error}", path.display());
            return 1;
        }
        println!("wrote {} positions to {}", components.len(), path.display());
        return 0;
    }

    let space = loaded.board.origins.space();
    println!(
        "datum: space origin absolute X {:.4} Y {:.4} mm",
        space.x.to_mm(),
        space.y.to_mm()
    );
    println!(
        "{:<10} {:<18} {:<7} {:>10} {:>10} {:>7}",
        "REF", "VALUE", "SIDE", "X MM", "Y MM", "ROT"
    );
    for component in components {
        let position = loaded.board.origins.read(component.centroid());
        println!(
            "{:<10} {:<18} {:<7} {:>10.3} {:>10.3} {:>7.1}",
            component.reference,
            component.value,
            format!("{:?}", component.side),
            position.x.to_mm(),
            position.y.to_mm(),
            component.rotation.get()
        );
    }
    println!("{} positions", components.len());
    0
}

pub(crate) fn bom(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut output: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a path");
                    return 2;
                };
                output = Some(PathBuf::from(value));
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => {
                path = Some(other);
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("bom needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let csv = bom_csv(&loaded.board);
    let mut components = loaded.board.components.clone();
    components.sort_by(|left, right| {
        reference_key(&left.reference).cmp(&reference_key(&right.reference))
    });

    if let Some(path) = output {
        if let Err(error) = std::fs::write(&path, &csv) {
            eprintln!("bom: cannot write {}: {error}", path.display());
            return 1;
        }
        println!(
            "wrote {} components to {}",
            components.len(),
            path.display()
        );
        return 0;
    }

    println!(
        "{:<10} {:<18} {:<30} {:<7} {:>5} {:>5}  LCSC",
        "REF", "VALUE", "FOOTPRINT", "SIDE", "PINS", "NETS"
    );
    for component in &components {
        println!(
            "{:<10} {:<18} {:<30} {:<7} {:>5} {:>5}  {}",
            component.reference,
            component.value,
            component.footprint,
            format!("{:?}", component.side),
            component.pins.len(),
            component.connected_pins(),
            component
                .properties
                .get("LCSC_Part")
                .map_or("—", String::as_str)
        );
    }
    println!("{} components", components.len());
    0
}

pub(crate) fn check_nets(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut json = false;
    let mut strict = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--strict" => strict = true,
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => path = Some(other),
        }
    }
    let Some(path) = path else {
        eprintln!("check-nets needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let netlist = etcharion_netlist::extract(&loaded.board);
    let nets = netlist.net_map();
    let mut unconnected = Vec::new();
    let mut copper_objects = 0;
    for (layer_index, layer) in loaded.board.layers.iter().enumerate() {
        if layer.kind() != etcharion_model::LayerKind::Copper {
            continue;
        }
        for (object_index, _) in layer.objects.iter().enumerate() {
            copper_objects += 1;
            if !nets.contains_key(&(layer_index, object_index)) {
                let point = layer
                    .objects
                    .get(object_index)
                    .and_then(|object| layer.object_points(object).first())
                    .copied();
                unconnected.push(serde_json::json!({
                    "layer": layer.name,
                    "object": object_index,
                    "position_mm": point.map(|point| [
                        point.x.to_mm(),
                        point.y.to_mm()
                    ])
                }));
            }
        }
    }
    let single = netlist
        .nets
        .iter()
        .filter(|net| net.objects.len() == 1)
        .count();
    let drills = loaded
        .board
        .layers
        .iter()
        .filter(|layer| layer.kind() == etcharion_model::LayerKind::Drill)
        .map(|layer| layer.objects.len())
        .sum::<usize>();

    if json {
        let value = serde_json::json!({
            "nets": netlist.nets.len(),
            "connected_objects": netlist.connected_objects(),
            "copper_objects": copper_objects,
            "unconnected": unconnected.len(),
            "single_object_nets": single,
            "drills": drills,
            "examples": unconnected.iter().take(50).collect::<Vec<_>>(),
        });
        match serde_json::to_string_pretty(&value) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("check-nets: {error}");
                return 1;
            }
        }
    } else {
        println!(
            "nets: {}, connected objects: {}/{}, single-object nets: {}",
            netlist.nets.len(),
            netlist.connected_objects(),
            copper_objects,
            single
        );
        println!(
            "unconnected copper: {}, drills: {}",
            unconnected.len(),
            drills
        );
        for example in unconnected.iter().take(10) {
            println!("  {example}");
        }
    }
    if strict && !unconnected.is_empty() {
        1
    } else {
        0
    }
}

pub(crate) fn testpoints(args: &[String]) -> i32 {
    let args = match parse_testpoint_args(args) {
        Ok(args) => args,
        Err(code) => return code,
    };
    let loaded = match load(std::path::Path::new(args.path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let mut points =
        etcharion_netlist::testpoints::select(&loaded.board, (args.minimum_mm * 1e6) as i64);
    let netlist = etcharion_netlist::extract(&loaded.board);
    let nets = netlist.net_map();
    for point in &mut points {
        point.net = nets.get(&(point.layer_index, point.object)).copied();
    }

    if let Some(path) = &args.ipc356 {
        return write_testpoint_netlist(path, &loaded.board, &points);
    }
    if let Some(path) = &args.csv {
        return write_testpoint_csv(path, &points);
    }
    if args.json {
        return print_testpoint_json(&points);
    }
    print_testpoint_table(&points, args.minimum_mm);
    0
}

pub(crate) fn parse_files(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("parse needs a file or directory");
        return 2;
    };
    let files = match source_files(std::path::Path::new(path)) {
        Ok(files) => files,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    for file in files {
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("layer");
        let bytes = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("{name}: {error}");
                continue;
            }
        };
        let head = &bytes[..bytes.len().min(source::PROBE)];
        match source::classify(name, head) {
            Some(Artwork::Drill) => match parse_drill(name, &bytes) {
                Ok(parsed) => println!(
                    "{name}: drill, {} objects, {} tools, {} hits, {} slots",
                    parsed.layer.len(),
                    parsed.stats.tools,
                    parsed.stats.hits,
                    parsed.stats.slots
                ),
                Err(error) => println!("{name}: {error}"),
            },
            Some(Artwork::Gerber) => match etcharion_gerber::parse(name, &bytes) {
                Ok(parsed) => {
                    let bounds = parsed.layer.bounds().map_or_else(
                        || "—".to_owned(),
                        |bounds| {
                            format!(
                                "{:.3} × {:.3} mm",
                                bounds.width().to_mm(),
                                bounds.height().to_mm()
                            )
                        },
                    );
                    println!(
                        "{name}: {} objects ({} flash, {} draw, {} arc, {} region), {} apertures, {bounds}, {} unknown macros, {} unsupported, {} macros folded, {} clear over artwork",
                        parsed.stats.objects,
                        parsed.stats.flashes,
                        parsed.stats.draws,
                        parsed.stats.arcs,
                        parsed.stats.regions,
                        parsed.stats.apertures,
                        parsed.stats.unknown_macros,
                        parsed.stats.unsupported_commands,
                        parsed.stats.macro_outlines,
                        parsed.stats.clear_over_artwork
                    );
                }
                Err(error) => println!("{name}: {error}"),
            },
            None => println!("{name}: not artwork"),
        }
    }
    0
}

pub(crate) fn native(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("native needs a file or directory");
        return 2;
    };
    let files = match source_files(std::path::Path::new(path)) {
        Ok(files) => files,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    for file in files {
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file");
        let bytes = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("{name}: {error}");
                continue;
            }
        };
        let mut counts = [0usize; 4];
        for line in bytes.split(|byte| *byte == b'\n') {
            let first = line.iter().find(|byte| !byte.is_ascii_whitespace());
            match first {
                Some(b'G') | Some(b'g') => counts[0] += 1,
                Some(b'D') | Some(b'd') => counts[1] += 1,
                Some(b'M') | Some(b'm') => counts[2] += 1,
                Some(b'X') | Some(b'x') => counts[3] += 1,
                _ => {}
            }
        }
        println!(
            "{name}: {} bytes, G {}, D {}, M {}, X {}, hash {:016x}",
            bytes.len(),
            counts[0],
            counts[1],
            counts[2],
            counts[3],
            fnv1a(&bytes)
        );
    }
    0
}

#[cfg(test)]
mod tests {
    use etcharion_model::{
        Aperture, ApertureShape, Component, ComponentPin, CornerStyle, Deg, Layer, LayerKind,
        LayerSide, Mirror, Nm, ObjectKind, OriginKind, Point,
    };

    use super::*;

    /// Two 1 mm square pads 2 mm apart with the component on their middle.
    fn padded_pair() -> Board {
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Rectangle {
                    width: Nm::new(1_000_000),
                    height: Nm::new(1_000_000),
                    rotation: Deg::ZERO,
                    corner: CornerStyle::Square,
                    mirror: Mirror::None,
                    corner_size: Nm::ZERO,
                },
            },
        );
        let mut component = Component::new("C1", "", "", LayerSide::Top, Point::ORIGIN, Deg::ZERO);
        for (number, x) in [0, 2_000_000].into_iter().enumerate() {
            let point = Point::new(Nm::new(x), Nm::ZERO);
            layer.add_object(ObjectKind::Flash, 10, Nm::ZERO, &[point], &[]);
            component
                .pins
                .push(ComponentPin::new(format!("{}", number + 1), point));
        }
        component.position = component.centroid();
        let mut board = Board::new();
        board.layers.push(layer);
        board.components.push(component);
        board
    }

    #[test]
    fn a_frame_line_names_the_centroid_and_the_four_corners() {
        let board = padded_pair();
        let frame = part_frame(&board, 0, None).unwrap();
        assert_eq!(
            frame_line("C1", &frame),
            "C1  centre 1.000, 0.000  frame -0.50,-0.50  2.50,-0.50  2.50,0.50  -0.50,0.50"
        );
    }

    #[test]
    fn a_frame_report_rounds_to_a_thousandth() {
        let board = padded_pair();
        let report = part_frames_json(&board);
        assert_eq!(report[0]["reference"], "C1");
        assert_eq!(report[0]["centroid_mm"], serde_json::json!([1.0, 0.0]));
        assert_eq!(
            report[0]["corners_mm"],
            serde_json::json!([[-0.5, -0.5], [2.5, -0.5], [2.5, 0.5], [-0.5, 0.5]])
        );
    }

    /// A datum the operator set: the board corner sits 87.73 mm above file zero.
    fn datumed(mut board: Board) -> Board {
        board.origins.set(
            OriginKind::Space,
            Some(Point::new(Nm::new(31_610_000), Nm::new(87_730_000))),
        );
        board
    }

    #[test]
    fn a_position_row_is_read_from_the_space_origin() {
        // The pads sit below the datum, so the centroid reads negative.
        let board = datumed(padded_pair());
        let csv = positions_csv(&board).expect("positions");
        let mut lines = csv.lines();
        let header = lines.next().unwrap();
        assert!(
            header.starts_with("# datum:"),
            "the header names the datum: {header}"
        );
        assert!(header.contains("X 31.6100 Y 87.7300 mm"), "{header}");
        assert!(
            header.contains("mm from it"),
            "the header names the unit: {header}"
        );
        assert_eq!(
            lines.next().unwrap(),
            "Ref,Value,Footprint,Side,X_mm,Y_mm,Rotation,Pins,Connected"
        );
        let row = lines.next().unwrap();
        assert!(
            row.contains(",-30.6100,-87.7300,"),
            "a part below the datum reads negative: {row}"
        );
    }

    #[test]
    fn a_rail_is_subtracted_once_and_the_second_row_keeps_its_offset() {
        // A 2 × 2 panel with a 10 mm rail: the space origin is the rail's inner
        // edge, and this part sits in the second row, 10 mm into its own cell.
        let mut board = padded_pair();
        board.origins.set(
            OriginKind::Space,
            Some(Point::new(Nm::ZERO, Nm::new(10_000_000))),
        );
        let dx = 30_000_000;
        let dy = 96_000_000;
        board.components[0].position = Point::new(Nm::new(dx), Nm::new(dy));
        for pin in &mut board.components[0].pins {
            pin.position = Point::new(
                Nm::new(pin.position.x.get() + dx),
                Nm::new(pin.position.y.get() + dy),
            );
        }
        let csv = positions_csv(&board).expect("positions");
        assert!(csv.lines().next().unwrap().contains("Y 10.0000 mm"));
        let row = csv.lines().nth(2).unwrap();
        assert!(
            row.contains(",31.0000,86.0000,"),
            "the rail is the datum, not a second shift: {row}"
        );
    }

    #[test]
    fn the_frames_report_the_datum_the_parts_report_does() {
        let board = datumed(padded_pair());
        let line = frame_line("C1", &part_frame_rows(&board)[0].1);
        assert!(line.starts_with("C1  centre -30.610, -87.730"), "{line}");
        let report = part_frames_json(&board);
        assert_eq!(
            report[0]["centroid_mm"],
            serde_json::json!([-30.61, -87.73])
        );
    }

    #[test]
    fn a_datum_moves_the_report_and_not_the_artwork() {
        let mut board = padded_pair();
        let mut drill = Layer::new("board.drl", LayerKind::Drill, LayerSide::None);
        drill.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(500_000),
                },
            },
        );
        drill.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(1_000_000), Nm::ZERO)],
            &[],
        );
        board.push(drill);
        let copper = etcharion_gerber::gerber_text(&board.layers[0], "test");
        let holes = etcharion_excellon::excellon_text(&board.layers[1]);
        board.origins.set(
            OriginKind::Space,
            Some(Point::new(Nm::new(31_610_000), Nm::new(87_730_000))),
        );
        assert_eq!(
            etcharion_gerber::gerber_text(&board.layers[0], "test"),
            copper
        );
        assert_eq!(etcharion_excellon::excellon_text(&board.layers[1]), holes);
        assert!(
            copper.contains("X0Y0"),
            "the pad stays where the file put it"
        );
        assert!(
            holes.contains("X1.000Y0.000"),
            "the hole stays where the file put it"
        );
    }
}
