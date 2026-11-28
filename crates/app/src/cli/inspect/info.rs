//! `info`: the board summary.

use super::*;

struct InfoArgs {
    path: String,
    json: bool,
    nets: bool,
    netlist: Option<String>,
}

fn parse_args(args: &[String]) -> Result<InfoArgs, i32> {
    let mut parsed = InfoArgs {
        path: String::new(),
        json: false,
        nets: false,
        netlist: None,
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => parsed.json = true,
            "--nets" => parsed.nets = true,
            "--netlist" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--netlist needs a path");
                    return Err(2);
                };
                parsed.netlist = Some(value.clone());
                index += 1;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return Err(2);
            }
            other => parsed.path = other.to_owned(),
        }
        index += 1;
    }
    if parsed.path.is_empty() {
        eprintln!("info needs a file or directory");
        return Err(2);
    }
    Ok(parsed)
}

pub(crate) fn info(args: &[String]) -> i32 {
    let args = match parse_args(args) {
        Ok(args) => args,
        Err(code) => return code,
    };
    let path = std::path::Path::new(&args.path);
    let mut loaded = match load(path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let note = match super::netlist_file::load_for(
        &mut loaded.board,
        path,
        args.netlist.as_deref().map(std::path::Path::new),
    ) {
        Ok(note) => note,
        Err(message) => {
            eprintln!("info: {message}");
            return 1;
        }
    };
    print_info(&loaded, note.as_ref(), args.json, args.nets)
}

fn print_info(
    loaded: &Loaded,
    netlist_note: Option<&etcharion_dfm::NetlistReport>,
    json: bool,
    nets: bool,
) -> i32 {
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

    let from_netlist = netlist_note.is_some_and(|note| note.matched > 0);
    let net_count = if nets {
        if from_netlist {
            etcharion_dfm::imported_nets(&loaded.board).map(|imported| imported.len())
        } else {
            Some(etcharion_netlist::extract(&loaded.board).nets.len())
        }
    } else {
        None
    };

    if json {
        let mut value = info_json(
            &loaded.board,
            &loaded.board_name,
            artwork_layers,
            artwork_objects,
            drill_count,
            net_count,
        );
        value["unknown_macros"] = serde_json::json!(loaded.unknown_macros);
        value["unsupported_commands"] = serde_json::json!(loaded.unsupported);
        value["drill_tools"] = serde_json::json!(drill_tools);
        value["drill_slots"] = serde_json::json!(slots);
        if let Some(note) = netlist_note {
            value["netlist"] = serde_json::to_value(note).unwrap_or(serde_json::Value::Null);
        }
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
    if let Some(note) = netlist_note {
        println!("  netlist: {}", note.label);
        println!(
            "  netlist pads: {} matched, {} unmatched",
            note.matched, note.unmatched
        );
    }
    if let Some(nets) = net_count {
        let word = if from_netlist {
            " imported (netlist)"
        } else {
            ""
        };
        println!("  nets: {nets}{word}");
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
