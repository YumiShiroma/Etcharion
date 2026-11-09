//! `compare-artwork`: two Gerber files, one shape.
//!
//! The parity corpus compares bytes, because the reference writer and this one
//! emit the same ones — except for arcs. An arc is written here as `G02`/`G03`
//! and by the reference as a chain of chords (ADR 0011), so the bytes differ
//! while the shape does not.
//!
//! This command answers the question the bytes cannot: do two files draw the
//! same thing? It parses both, rebuilds the paths a `D02` move starts, and
//! compares each path by three points — its start, its middle sample and its
//! end — plus the flashes. Three points pin a line and an arc alike, and a
//! micrometre of tolerance covers the sampler's rounding on either side.

use etcharion_gerber::parse;
use etcharion_model::ObjectKind;
use serde_json::json;

/// A path or a flash, reduced to what both writers must agree on.
fn projection(text: &[u8], name: &str) -> Result<serde_json::Value, String> {
    let parsed = parse(name, text).map_err(|error| error.to_string())?;
    let mut layers = Vec::new();
    for layer in std::iter::once(&parsed.layer) {
        let mut paths = Vec::new();
        let mut flashes = Vec::new();
        let mut current: Vec<[i64; 2]> = Vec::new();
        let flush = |points: &mut Vec<[i64; 2]>, paths: &mut Vec<serde_json::Value>| {
            if points.len() < 2 {
                points.clear();
                return;
            }
            let first = points[0];
            let middle = points[points.len() / 2];
            let last = points[points.len() - 1];
            paths.push(json!({
                "start": first,
                "middle": middle,
                "end": last,
            }));
            points.clear();
        };
        for object in &layer.objects {
            let points = layer.object_points(object);
            match object.kind {
                ObjectKind::Flash => {
                    if let Some(point) = points.first() {
                        flashes.push(json!({
                            "at": [point.x.get(), point.y.get()],
                            "aperture": object.aperture,
                        }));
                    }
                }
                ObjectKind::Region | ObjectKind::Polygon => {
                    // A closed ring is its own shape; the ring's corners are
                    // what both writers must reproduce.
                    if let Some(point) = points.first() {
                        flashes.push(json!({
                            "ring": points
                                .iter()
                                .map(|point| [point.x.get(), point.y.get()])
                                .collect::<Vec<_>>(),
                            "at": [point.x.get(), point.y.get()],
                            "aperture": 0,
                        }));
                    }
                }
                ObjectKind::Trace | ObjectKind::Arc => {
                    // A draw continues the path it started; a gap in the points
                    // (a new `D02` in either writer) starts a new one.
                    let Some(first) = points.first() else {
                        continue;
                    };
                    if current
                        .last()
                        .is_some_and(|last| *last != [first.x.get(), first.y.get()])
                    {
                        flush(&mut current, &mut paths);
                    }
                    for point in points {
                        let at = [point.x.get(), point.y.get()];
                        if current.last() != Some(&at) {
                            current.push(at);
                        }
                    }
                }
            }
        }
        flush(&mut current, &mut paths);
        layers.push(json!({
            "name": layer.name,
            "kind": format!("{:?}", layer.kind()).to_lowercase(),
            "paths": paths,
            "flashes": flashes,
        }));
    }
    Ok(json!({ "layers": layers }))
}

/// Compares the two projections, allowing a micrometre on every coordinate.
fn differences(left: &serde_json::Value, right: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    let (Some(left), Some(right)) = (left["layers"].as_array(), right["layers"].as_array()) else {
        return vec!["one of the files has no layers".to_owned()];
    };
    if left.len() != right.len() {
        return vec![format!(
            "layer count: {} against {}",
            left.len(),
            right.len()
        )];
    }
    for (index, (left, right)) in left.iter().zip(right).enumerate() {
        for key in ["paths", "flashes"] {
            let (Some(left), Some(right)) = (left[key].as_array(), right[key].as_array()) else {
                out.push(format!("layer {index}: no {key}"));
                continue;
            };
            if left.len() != right.len() {
                out.push(format!(
                    "layer {index} {key}: {} against {}",
                    left.len(),
                    right.len()
                ));
                continue;
            }
            for (row, (left, right)) in left.iter().zip(right).enumerate() {
                if !close(left, right) {
                    out.push(format!(
                        "layer {index} {key}[{row}]: {left} against {right}"
                    ));
                }
            }
        }
    }
    out
}

/// True when two JSON values are the same, numbers within a micrometre.
fn close(left: &serde_json::Value, right: &serde_json::Value) -> bool {
    match (left, right) {
        (serde_json::Value::Number(left), serde_json::Value::Number(right)) => {
            let (left, right) = (
                left.as_f64().unwrap_or(f64::NAN),
                right.as_f64().unwrap_or(f64::NAN),
            );
            (left - right).abs() <= 1_000.0
        }
        (serde_json::Value::Array(left), serde_json::Value::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| close(left, right))
        }
        (serde_json::Value::Object(left), serde_json::Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(key, value)| right.get(key).is_some_and(|other| close(value, other)))
        }
        (left, right) => left == right,
    }
}

/// The command: two files, one answer.
pub(crate) fn compare_artwork(args: &[String]) -> i32 {
    let paths = args
        .iter()
        .filter(|argument| !argument.starts_with("--"))
        .collect::<Vec<_>>();
    let json_only = !args.iter().any(|argument| argument == "--quiet");
    let [left, right] = paths.as_slice() else {
        eprintln!("compare-artwork needs two Gerber files");
        return 2;
    };
    let read = |path: &str| {
        std::fs::read(path)
            .map_err(|error| format!("{path}: {error}"))
            .and_then(|bytes| {
                let name = std::path::Path::new(path)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("layer")
                    .to_owned();
                projection(&bytes, &name)
            })
    };
    let left_value = match read(left) {
        Ok(value) => value,
        Err(message) => {
            eprintln!("compare-artwork: {message}");
            return 1;
        }
    };
    let right_value = match read(right) {
        Ok(value) => value,
        Err(message) => {
            eprintln!("compare-artwork: {message}");
            return 1;
        }
    };
    let found = differences(&left_value, &right_value);
    if json_only {
        println!(
            "{}",
            json!({ "equal": found.is_empty(), "differences": found })
        );
    }
    i32::from(!found.is_empty())
}
