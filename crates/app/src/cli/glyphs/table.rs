//! The measured table: what a glyph is, and how it is written out.

use std::collections::BTreeMap;

/// A measured character, ready to be drawn.
#[derive(Clone)]
pub(super) struct Glyph {
    pub(super) strokes: Vec<Vec<[f64; 2]>>,
    pub(super) ink: [f64; 2],
    pub(super) samples: usize,
    /// How far apart the samples sit, in cells; `UNKNOWN_SPREAD` if there was
    /// only one of them.
    pub(super) spread: f64,
    pub(super) borrowed: bool,
}

/// The measured table as JSON, so it can be compared and hand-checked.
pub(super) fn write_json(table: &BTreeMap<char, Glyph>) -> String {
    let mut out = String::from("{\n");
    let mut first = true;
    for (character, glyph) in table.iter() {
        if !first {
            out.push_str(",\n");
        }
        first = false;
        out.push_str(&format!(
            "  {}: {{\"samples\": {}, \"spread\": {:.3}, \"borrowed\": {}, \"ink\": [{:.4}, {:.4}], \"strokes\":",
            quote(*character),
            glyph.samples,
            glyph.spread,
            glyph.borrowed,
            glyph.ink[0],
            glyph.ink[1]
        ));
        out.push(' ');
        out.push_str(&strokes_json(&glyph.strokes));
        out.push('}');
    }
    out.push_str("\n}\n");
    out
}

/// Strokes as a JSON list of polylines.
fn strokes_json(strokes: &[Vec<[f64; 2]>]) -> String {
    let mut out = String::from("[");
    for (index, stroke) in strokes.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('[');
        for (index, point) in stroke.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&format!("[{:.5}, {:.5}]", point[0], point[1]));
        }
        out.push(']');
    }
    out.push(']');
    out
}

/// A character as a JSON key.
fn quote(character: char) -> String {
    match character {
        '"' => "\"\\\"\"".to_owned(),
        '\\' => "\"\\\\\"".to_owned(),
        other => format!("\"{other}\""),
    }
}

/// Reads back a measured table.
pub(super) fn read_json(text: &str) -> Result<BTreeMap<char, Glyph>, String> {
    let value: serde_json::Value =
        etcharion_model::json::from_str(text).map_err(|error| error.to_string())?;
    let object = value
        .as_object()
        .ok_or_else(|| "expected a table".to_owned())?;
    let mut out = BTreeMap::new();
    for (key, item) in object {
        let Some(character) = key.chars().next() else {
            continue;
        };
        let mut glyph = Glyph {
            strokes: Vec::new(),
            ink: [0.0, 1.0],
            samples: item
                .get("samples")
                .and_then(|value| value.as_u64())
                .unwrap_or(1) as usize,
            spread: item
                .get("spread")
                .and_then(|value| value.as_f64())
                .unwrap_or(1.0),
            borrowed: item
                .get("borrowed")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
        };
        if let Some(ink) = item.get("ink").and_then(|value| value.as_array())
            && let (Some(low), Some(high)) = (
                ink.first().and_then(|value| value.as_f64()),
                ink.get(1).and_then(|value| value.as_f64()),
            )
        {
            glyph.ink = [low, high];
        }
        for stroke in item
            .get("strokes")
            .and_then(|value| value.as_array())
            .into_iter()
            .flatten()
        {
            let points: Vec<[f64; 2]> = stroke
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|point| {
                    let pair = point.as_array()?;
                    Some([pair.first()?.as_f64()?, pair.get(1)?.as_f64()?])
                })
                .collect();
            if points.len() >= 2 {
                glyph.strokes.push(points);
            }
        }
        out.insert(character, glyph);
    }
    Ok(out)
}

/// The table as Rust, in the font's own units.
///
/// A cell is a thousand units across and a cap height a thousand up from the
/// baseline, so the numbers are exact and small enough to read.
pub(super) fn write_rust(table: &BTreeMap<char, Glyph>) -> String {
    let mut out = String::new();
    for (character, glyph) in table {
        if glyph.strokes.is_empty() {
            eprintln!("warning: {character:?} has no strokes and is left out");
            continue;
        }
        let strokes: Vec<String> = glyph
            .strokes
            .iter()
            .map(|stroke| {
                stroke
                    .iter()
                    .map(|point| {
                        format!(
                            "{},{}",
                            (point[0] * 1000.0).round() as i64,
                            (point[1] * 1000.0).round() as i64
                        )
                    })
                    .collect::<Vec<String>>()
                    .join(" ")
            })
            .collect();
        out.push_str(&format!(
            "        {} => \"{}\",\n",
            quote(*character),
            strokes.join("|")
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A written table reads back as the same glyphs.
    #[test]
    fn a_table_round_trips() {
        let mut table = BTreeMap::new();
        table.insert(
            'A',
            Glyph {
                strokes: vec![vec![[0.1, 0.0], [0.5, 1.0]], vec![[0.5, 1.0], [0.9, 0.0]]],
                ink: [0.1, 0.9],
                samples: 3,
                spread: 0.5,
                borrowed: false,
            },
        );
        let text = write_json(&table);
        let back = read_json(&text).expect("a written table reads");
        let glyph = back.get(&'A').expect("the character survives");
        assert_eq!(glyph.strokes.len(), 2, "{text}");
        assert_eq!(glyph.strokes[0].len(), 2);
        assert!((glyph.ink[0] - 0.1).abs() < 1e-6);
        assert_eq!(glyph.samples, 3);
    }
}
