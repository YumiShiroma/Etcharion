//! The `texts` command: every string a P-CAD design carries.

use std::path::PathBuf;

/// Lists every string a P-CAD design carries, with the rule that places it.
///
/// The tool exists to calibrate a reader against an export: the same string in
/// the Gerber export has a box, and the boxes have to agree.
pub(crate) fn texts(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    let mut filter: Option<String> = None;
    let mut limit = 40usize;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--string" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--string needs a value");
                    return 2;
                };
                filter = Some(value.clone());
                index += 2;
            }
            "--limit" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--limit needs a number");
                    return 2;
                };
                limit = value;
                index += 2;
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("texts needs a P-CAD file");
        return 2;
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("cannot read {}: {error}", path.display());
            return 1;
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    let tree = match etcharion_pcad::parse_board(&text) {
        Ok(tree) => tree,
        Err(error) => {
            eprintln!("P-CAD: {error}");
            return 1;
        }
    };
    let mut shown = 0;
    for record in etcharion_pcad::read_texts(&tree) {
        if let Some(filter) = filter.as_deref()
            && !record.text.contains(filter)
        {
            continue;
        }
        let source = match &record.source {
            etcharion_pcad::Source::Design => "design".to_owned(),
            etcharion_pcad::Source::Footprint { refdes, layer } => {
                format!("{refdes} layer {layer}")
            }
            etcharion_pcad::Source::RefDes { refdes } => format!("{refdes} refdes"),
        };
        let box_ = etcharion_pcad::extent(&record)
            .map(|box_| {
                format!(
                    "[{:.2} {:.2} {:.2} {:.2}]",
                    box_[0], box_[1], box_[2], box_[3]
                )
            })
            .unwrap_or_else(|| "-".to_owned());
        println!(
            "{source:22} {:>14} local [{:.3} {:.3}] at [{:.3} {:.3}] part {:>6.1} rot {:>6.1} justify {:12} mirror {:5} drawn {:>6.1} face {:7} box {box_}",
            format!("\"{}\"", record.text),
            record.at[0],
            record.at[1],
            record.anchor[0],
            record.anchor[1],
            record.part_rotation,
            record.rotation,
            if record.justify.is_empty() {
                "-"
            } else {
                record.justify.as_str()
            },
            record.mirror,
            record.drawn_angle,
            match record.face {
                etcharion_model::stroke_font::Face::Sharp => "QUALITY",
                etcharion_model::stroke_font::Face::Round => "Quality",
            }
        );
        shown += 1;
        if shown >= limit {
            break;
        }
    }
    println!("{shown} strings");
    0
}
