//! Inspection commands: info, debris, parts, positions, BOM, nets, points.

use super::*;
use etcharion_excellon::parse as parse_drill;
use etcharion_model::{Board, Layer};
use std::path::PathBuf;

/// Drill bookkeeping a conformance case can assert: how many tools are used and
/// how many objects are routed slots rather than single hits.
fn drill_metrics(board: &Board) -> (usize, usize) {
    use etcharion_model::{LayerKind, ObjectKind};
    let mut tools = std::collections::BTreeSet::new();
    let mut slots = 0;
    for layer in board
        .layers
        .iter()
        .filter(|layer| layer.kind == LayerKind::Drill)
    {
        for object in &layer.objects {
            tools.insert(object.aperture);
            if object.kind != ObjectKind::Flash {
                slots += 1;
            }
        }
    }
    (tools.len(), slots)
}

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
        .filter(|layer| layer.kind == etcharion_model::LayerKind::Drill)
        .map(|layer| layer.objects.len())
        .sum();
    // Drills are reported separately, as the reference implementation does:
    // `layer_count` and `object_count` describe the artwork.
    let artwork_layers = loaded
        .board
        .layers
        .iter()
        .filter(|layer| layer.kind != etcharion_model::LayerKind::Drill)
        .count();
    let artwork_objects: usize = loaded
        .board
        .layers
        .iter()
        .filter(|layer| layer.kind != etcharion_model::LayerKind::Drill)
        .map(|layer| layer.objects.len())
        .sum();
    let bbox = geometry_bounds(&loaded.board);
    let bbox_mm = bbox.map(|bbox| {
        [
            bbox.min().x.get() as f64 / 1e6,
            bbox.min().y.get() as f64 / 1e6,
            bbox.max().x.get() as f64 / 1e6,
            bbox.max().y.get() as f64 / 1e6,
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
    println!(
        "  stackup: {:.3} mm",
        loaded.board.stackup.total_thickness().get() as f64 / 1e6
    );
    for layer in &loaded.board.layers {
        println!(
            "  {:<32} {:>8}  {:?} {:?}",
            layer.name,
            layer.objects.len(),
            layer.kind,
            layer.side
        );
    }
    0
}

pub(crate) fn debris(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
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

    if json {
        match serde_json::to_string_pretty(&report) {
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
            item.position[0] as f64 / 1e6,
            item.position[1] as f64 / 1e6
        );
    }
    for group in report.duplicates.iter().take(20) {
        println!(
            "  duplicate    {:<24} {} x{}  {:.3}, {:.3} mm",
            group.layer,
            group.kind,
            group.count,
            group.position[0] as f64 / 1e6,
            group.position[1] as f64 / 1e6
        );
    }
    for item in report.missing_aperture.iter().take(20) {
        println!(
            "  no aperture  {:<24} {}  {:.3}, {:.3} mm",
            item.layer,
            item.kind,
            item.position[0] as f64 / 1e6,
            item.position[1] as f64 / 1e6
        );
    }
    if report.total() > 60 {
        println!("  ... {} more", report.total() - 60);
    }
    0
}

pub(crate) fn parts(args: &[String]) -> i32 {
    let mut path: Option<&str> = None;
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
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
        println!(
            "  {:<10} {:<18} {:<28} {:?}  {:.3}, {:.3} mm  {}/{} pins",
            component.reference,
            component.value,
            component.footprint,
            component.side,
            component.position.x.get() as f64 / 1e6,
            component.position.y.get() as f64 / 1e6,
            component.connected_pins(),
            component.pins.len()
        );
    }
    0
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

    println!(
        "{:<10} {:<18} {:<7} {:>10} {:>10} {:>7}",
        "REF", "VALUE", "SIDE", "X MM", "Y MM", "ROT"
    );
    for component in components {
        println!(
            "{:<10} {:<18} {:<7} {:>10.3} {:>10.3} {:>7.1}",
            component.reference,
            component.value,
            format!("{:?}", component.side),
            component.position.x.get() as f64 / 1e6,
            component.position.y.get() as f64 / 1e6,
            component.rotation.get()
        );
    }
    println!("{} positions", components.len());
    0
}

/// The machine-readable `info` document.
fn info_json(
    board: &Board,
    board_name: &str,
    artwork_layers: usize,
    artwork_objects: usize,
    drill_count: usize,
    net_count: Option<usize>,
) -> serde_json::Value {
    let bbox_mm = geometry_bounds(board).map(|bbox| {
        [
            bbox.min().x.get() as f64 / 1e6,
            bbox.min().y.get() as f64 / 1e6,
            bbox.max().x.get() as f64 / 1e6,
            bbox.max().y.get() as f64 / 1e6,
        ]
    });
    let layers = board
        .layers
        .iter()
        .map(|layer| {
            let bounds = layer_geometry_bounds(layer).map(|bbox| {
                [
                    bbox.min().x.get() as f64 / 1e6,
                    bbox.min().y.get() as f64 / 1e6,
                    bbox.max().x.get() as f64 / 1e6,
                    bbox.max().y.get() as f64 / 1e6,
                ]
            });
            serde_json::json!({
                "name": layer.name,
                "kind": format!("{:?}", layer.kind).to_lowercase(),
                "side": format!("{:?}", layer.side).to_lowercase(),
                "objects": layer.objects.len(),
                "bbox_mm": bounds,
            })
        })
        .collect::<Vec<_>>();
    serde_json::json!({
        "title": board_name,
        "layer_count": artwork_layers,
        "object_count": artwork_objects,
        "drill_count": drill_count,
        "component_count": board.component_count(),
        "net_count": net_count,
        "bbox_mm": bbox_mm,
        "stackup_thickness_mm": board.stackup.total_thickness().get() as f64 / 1e6,
        "layers": layers,
    })
}

/// Bounds of one layer including stroke widths and aperture extents.
fn layer_geometry_bounds(layer: &Layer) -> Option<etcharion_model::BBox> {
    layer
        .objects
        .iter()
        .filter_map(|object| layer.object_bounds_geometry(object))
        .reduce(|left, right| left.union(&right))
}

/// Bounds of the whole board including apertures, matching the reference report.
fn geometry_bounds(board: &Board) -> Option<etcharion_model::BBox> {
    board
        .layers
        .iter()
        .filter_map(layer_geometry_bounds)
        .reduce(|left, right| left.union(&right))
}

/// The bill of materials as CSV, sorted by reference.
pub(crate) fn bom_csv(board: &Board) -> String {
    let mut components = board.components.clone();
    components.sort_by(|left, right| {
        reference_key(&left.reference).cmp(&reference_key(&right.reference))
    });
    let mut csv = String::from("Reference,Value,Footprint,Side,LCSC,MPN,Pins,Connected\n");
    for component in components {
        let lcsc = component
            .properties
            .get("LCSC_Part")
            .map_or("", String::as_str);
        let mpn = component.properties.get("MPN").map_or("", String::as_str);
        csv.push_str(&format!(
            "{},{},{},{:?},{},{},{},{}\n",
            csv_field(&component.reference),
            csv_field(&component.value),
            csv_field(&component.footprint),
            component.side,
            csv_field(lcsc),
            csv_field(mpn),
            component.pins.len(),
            component.connected_pins()
        ));
    }
    csv
}

/// Pick-and-place positions as CSV, or `None` when the board has no components.
pub(crate) fn positions_csv(board: &Board) -> Option<String> {
    if board.components.is_empty() {
        return None;
    }
    let mut components = board.components.clone();
    components.sort_by(|left, right| {
        reference_key(&left.reference).cmp(&reference_key(&right.reference))
    });
    let mut csv = String::from("Ref,Value,Footprint,Side,X_mm,Y_mm,Rotation,Pins,Connected\n");
    for component in components {
        csv.push_str(&format!(
            "{},{},{},{:?},{:.4},{:.4},{:.1},{},{}\n",
            csv_field(&component.reference),
            csv_field(&component.value),
            csv_field(&component.footprint),
            component.side,
            component.position.x.get() as f64 / 1e6,
            component.position.y.get() as f64 / 1e6,
            component.rotation.get(),
            component.pins.len(),
            component.connected_pins()
        ));
    }
    Some(csv)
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
        if layer.kind != etcharion_model::LayerKind::Copper {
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
                        point.x.get() as f64 / 1e6,
                        point.y.get() as f64 / 1e6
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
        .filter(|layer| layer.kind == etcharion_model::LayerKind::Drill)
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
    let mut path: Option<&str> = None;
    let mut minimum_mm = etcharion_netlist::testpoints::DEFAULT_MINIMUM_MM;
    let mut csv: Option<PathBuf> = None;
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--min" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--min expects millimetres");
                    return 2;
                };
                minimum_mm = value;
                index += 2;
            }
            "--csv" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--csv needs a path");
                    return 2;
                };
                csv = Some(PathBuf::from(value));
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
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
        eprintln!("testpoints needs a file or directory");
        return 2;
    };
    let loaded = match load(std::path::Path::new(path)) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let mut points =
        etcharion_netlist::testpoints::select(&loaded.board, (minimum_mm * 1e6) as i64);
    let netlist = etcharion_netlist::extract(&loaded.board);
    let nets = netlist.net_map();
    for point in &mut points {
        point.net = nets.get(&(point.layer_index, point.object)).copied();
    }

    if let Some(path) = csv {
        let mut text = String::from("x_mm,y_mm,diameter_mm,layer,net\n");
        for point in &points {
            text.push_str(&format!(
                "{:.4},{:.4},{:.4},{},{}\n",
                point.position[0] as f64 / 1e6,
                point.position[1] as f64 / 1e6,
                point.diameter_nm as f64 / 1e6,
                point.layer,
                point.net.map_or_else(String::new, |net| net.to_string())
            ));
        }
        if let Err(error) = std::fs::write(&path, text) {
            eprintln!("testpoints: cannot write {}: {error}", path.display());
            return 1;
        }
        println!("wrote {} points to {}", points.len(), path.display());
        return 0;
    }

    if json {
        let values = points
            .iter()
            .map(|point| {
                serde_json::json!({
                    "x_mm": point.position[0] as f64 / 1e6,
                    "y_mm": point.position[1] as f64 / 1e6,
                    "diameter_mm": point.diameter_nm as f64 / 1e6,
                    "layer": point.layer,
                    "net": point.net,
                })
            })
            .collect::<Vec<_>>();
        match serde_json::to_string_pretty(&values) {
            Ok(text) => println!("{text}"),
            Err(error) => {
                eprintln!("testpoints: {error}");
                return 1;
            }
        }
        return 0;
    }

    println!(
        "{} probe candidates at {:.2} mm or larger",
        points.len(),
        minimum_mm
    );
    for point in points.iter().take(20) {
        println!(
            "  {:.3}, {:.3} mm  {:.3} mm  {:<16} net {}",
            point.position[0] as f64 / 1e6,
            point.position[1] as f64 / 1e6,
            point.diameter_nm as f64 / 1e6,
            point.layer,
            point
                .net
                .map_or_else(|| "—".to_owned(), |net| net.to_string())
        );
    }
    if points.len() > 20 {
        println!("  ... {} more", points.len() - 20);
    }
    0
}

pub(crate) fn schema(args: &[String]) -> i32 {
    let kind = args.first().map_or("dfm", String::as_str);
    let value = match kind {
        "dfm" => serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$id": "https://etcharion.dev/schema/dfm.schema.json",
            "title": "DFM report",
            "type": "object",
            "required": ["profile", "findings"],
            "properties": {
                "profile": {"type": "string"},
                "findings": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["rule", "severity", "layer", "count", "measured_nm", "limit_nm", "position_nm", "message"],
                        "properties": {
                            "rule": {"type": "string"},
                            "severity": {"enum": ["info", "warning", "error"]},
                            "layer": {"type": "string"},
                            "count": {"type": "integer"},
                            "measured_nm": {"type": "integer"},
                            "limit_nm": {"type": "integer"},
                            "position_nm": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2},
                            "message": {"type": "string"}
                        }
                    }
                },
                "waived": {"type": "array", "items": {"type": "object"}}
            }
        }),
        "info" => serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$id": "https://etcharion.dev/schema/info.schema.json",
            "title": "Board summary",
            "type": "object",
            "required": ["title", "layer_count", "object_count"],
            "properties": {
                "title": {"type": "string"},
                "layer_count": {"type": "integer"},
                "object_count": {"type": "integer"},
                "component_count": {"type": "integer"},
                "drill_count": {"type": "integer"},
                "drill_tools": {"type": "integer"},
                "drill_slots": {"type": "integer"},
                "unknown_macros": {"type": "integer"},
                "unsupported_commands": {"type": "integer"},
                "net_count": {"type": ["integer", "null"]},
                "stackup_thickness_mm": {"type": "number"},
                "bbox_mm": {
                    "type": ["array", "null"],
                    "items": {"type": "number"},
                    "minItems": 4,
                    "maxItems": 4
                },
                "layers": {"type": "array", "items": {"type": "object"}}
            }
        }),
        "diff" => serde_json::json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$id": "https://etcharion.dev/schema/diff.schema.json",
            "title": "Board revision diff",
            "type": "object",
            "required": ["summary", "layers"],
            "properties": {
                "summary": {"type": "object"},
                "layers": {"type": "array", "items": {"type": "object"}},
                "components": {"type": "array", "items": {"type": "object"}},
                "nets": {"type": "array", "items": {"type": "object"}}
            }
        }),
        // There is no `job` schema: `build` prints a human report and has no
        // `--json`, so a schema for it would describe output nobody can get.
        other => {
            eprintln!("schema: unknown report `{other}`; use dfm, info or diff");
            return 2;
        }
    };
    match serde_json::to_string_pretty(&value) {
        Ok(text) => println!("{text}"),
        Err(error) => {
            eprintln!("schema: {error}");
            return 1;
        }
    }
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
        if etcharion_excellon::is_excellon(name) {
            match parse_drill(name, &bytes) {
                Ok(parsed) => println!(
                    "{name}: drill, {} objects, {} tools, {} hits, {} slots",
                    parsed.layer.len(),
                    parsed.stats.tools,
                    parsed.stats.hits,
                    parsed.stats.slots
                ),
                Err(error) => println!("{name}: {error}"),
            }
        } else {
            match etcharion_gerber::parse(name, &bytes) {
                Ok(parsed) => {
                    let bounds = parsed.layer.bounds().map_or_else(
                        || "—".to_owned(),
                        |bounds| {
                            format!(
                                "{:.3} × {:.3} mm",
                                bounds.width().get() as f64 / 1e6,
                                bounds.height().get() as f64 / 1e6
                            )
                        },
                    );
                    println!(
                        "{name}: {} objects, {} apertures, {bounds}, {} unknown macros, {} unsupported",
                        parsed.stats.objects,
                        parsed.stats.apertures,
                        parsed.stats.unknown_macros,
                        parsed.stats.unsupported_commands
                    );
                }
                Err(error) => println!("{name}: {error}"),
            }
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
