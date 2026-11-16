//! Decimal Excellon writing.
//!
//! Only round hits and routed slots are emitted, and tool numbers are
//! canonicalised by diameter and by the attributes that change what the tool is
//! — plating, hole class and drill kind — so reopening a written file does not
//! depend on the exporter-local numbering and two tools that share a size are
//! not silently merged. The layout matches the reference writer.

use std::collections::BTreeMap;

use etcharion_model::{ApertureShape, DrillTool, HoleKind, Layer, ObjectKind, Plating};

const NM_PER_MM: i64 = 1_000_000;
const DIGITS: usize = 3;

fn length(nm: i64) -> String {
    format!("{:.*}", DIGITS, nm as f64 / NM_PER_MM as f64)
}

/// Writes a coordinate pair straight into the document.
///
/// A hole is three numbers, and a drill file is mostly holes: formatting each
/// coordinate into a `String` and copying it gave every one of them an
/// allocation of its own.
fn push_pair(text: &mut String, point: etcharion_model::Point) {
    use std::fmt::Write as _;
    let _ = write!(
        text,
        "X{:.*}Y{:.*}",
        DIGITS,
        point.x.get() as f64 / NM_PER_MM as f64,
        DIGITS,
        point.y.get() as f64 / NM_PER_MM as f64
    );
}

/// What makes two drill tools different: the size and everything that changes
/// the `TA.AperFunction` hint. Two tools that differ in any field stay apart.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ToolKey {
    diameter: i64,
    plating: u8,
    hole: u8,
    kind: u8,
}

impl ToolKey {
    fn new(diameter: i64, info: DrillTool) -> Self {
        Self {
            diameter,
            plating: match info.plating {
                Plating::Unknown => 0,
                Plating::Plated => 1,
                Plating::NonPlated => 2,
            },
            hole: match info.hole {
                HoleKind::Unknown => 0,
                HoleKind::Via => 1,
                HoleKind::Component => 2,
                HoleKind::Through => 3,
            },
            kind: match info.kind {
                etcharion_model::DrillKind::Drill => 0,
                etcharion_model::DrillKind::Mill => 1,
            },
        }
    }
}

/// Renders a drill layer as a decimal Excellon document.
///
/// Returns an empty string when the layer holds no drill geometry.
#[must_use]
pub fn excellon_text(layer: &Layer) -> String {
    // Only circle apertures become tools; anything else is not drill data.
    // Codes that agree on size, plating, hole class and kind share one tool.
    let mut codes: BTreeMap<ToolKey, Vec<u32>> = BTreeMap::new();
    for (code, aperture) in &layer.apertures {
        if let ApertureShape::Circle { diameter } = aperture.shape {
            let info = layer.drill_tools.get(code).copied().unwrap_or_default();
            codes
                .entry(ToolKey::new(diameter.get(), info))
                .or_default()
                .push(*code);
        }
    }

    let mut tool_of: BTreeMap<u32, u32> = BTreeMap::new();
    for (index, members) in codes.values().enumerate() {
        for code in members {
            tool_of.insert(*code, index as u32 + 1);
        }
    }

    let mut text = String::from("M48\nMETRIC,TZ\nG90\n");
    for (index, (key, members)) in codes.iter().enumerate() {
        // Keep the plating hint next to the tool: an Excellon header may mix
        // plated and non-plated tools, and a project reopen must not lose it.
        if let Some(code) = members.first()
            && let Some(info) = layer.drill_tools.get(code)
        {
            let hint = tool_comment(info);
            if !hint.is_empty() {
                text.push_str(&format!("; #@! TA.AperFunction,{hint}\n"));
            }
        }
        text.push_str(&format!("T{}C{}\n", index + 1, length(key.diameter)));
    }
    text.push_str("%\nG05\n");

    // Bucketed in one pass, not scanned once per tool: a drill file of a
    // hundred thousand holes spent its time walking the whole layer again for
    // every tool in turn.
    let mut flashes: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut routes: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (index, object) in layer.objects.iter().enumerate() {
        let Some(tool) = tool_of.get(&object.aperture).copied() else {
            continue;
        };
        let bucket = match object.kind {
            ObjectKind::Flash => &mut flashes,
            ObjectKind::Trace => &mut routes,
            _ => continue,
        };
        bucket.entry(tool).or_default().push(index);
    }

    for tool in 1..=codes.len() as u32 {
        text.push_str(&format!("T{tool}\n"));

        for index in flashes.get(&tool).into_iter().flatten() {
            let object = &layer.objects[*index];
            if let Some(point) = layer.object_points(object).first() {
                push_pair(&mut text, *point);
                text.push('\n');
            }
        }

        for index in routes.get(&tool).into_iter().flatten() {
            let points = layer.object_points(&layer.objects[*index]);
            let Some(first) = points.first() else {
                continue;
            };
            text.push_str("G00");
            push_pair(&mut text, *first);
            text.push_str("\nM15\n");
            // Every segment, not the first one: a routed slot is a polyline,
            // and stopping at the second point lost the rest of the groove
            // without saying so.
            for point in &points[1..] {
                text.push_str("G01");
                push_pair(&mut text, *point);
                text.push('\n');
            }
            text.push_str("M16\n");
        }
    }

    text.push_str("M30\n");
    text
}

/// The `TA.AperFunction` hint for one tool, empty when nothing is known.
fn tool_comment(tool: &DrillTool) -> String {
    let mut parts = Vec::new();
    match tool.plating {
        Plating::Plated => {
            parts.push("Plated");
            parts.push("PTH");
        }
        Plating::NonPlated => {
            parts.push("NonPlated");
            parts.push("NPTH");
        }
        Plating::Unknown => {}
    }
    match tool.hole {
        HoleKind::Via => parts.push("ViaDrill"),
        HoleKind::Component => parts.push("ComponentDrill"),
        HoleKind::Through => parts.push("ThroughDrill"),
        HoleKind::Unknown => {}
    }
    parts.join(",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Aperture, DrillKind, DrillTool, HoleKind, LayerKind, LayerSide, Nm, Plating, Point,
    };
    use proptest::prelude::*;

    fn drill_layer() -> Layer {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        layer.apertures.insert(
            1,
            Aperture {
                code: 1,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(800_000),
                },
            },
        );
        layer.apertures.insert(
            2,
            Aperture {
                code: 2,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(3_200_000),
                },
            },
        );
        layer.add_object(
            ObjectKind::Flash,
            1,
            Nm::ZERO,
            &[Point::new(Nm::new(10_000_000), Nm::new(20_000_000))],
            &[],
        );
        layer.add_object(
            ObjectKind::Flash,
            2,
            Nm::ZERO,
            &[Point::new(Nm::new(0), Nm::new(0))],
            &[],
        );
        layer.add_object(
            ObjectKind::Trace,
            2,
            Nm::new(3_200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(0)),
            ],
            &[],
        );
        layer
    }

    #[test]
    fn a_routed_slot_keeps_every_segment() {
        let mut layer = drill_layer();
        layer.add_object(
            ObjectKind::Trace,
            2,
            Nm::new(3_200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(0)),
                Point::new(Nm::new(5_000_000), Nm::new(5_000_000)),
            ],
            &[],
        );
        let text = excellon_text(&layer);
        assert_eq!(text.matches("G01").count(), 3, "{text}");
        assert!(text.contains("X5.000Y5.000"), "{text}");
    }

    #[test]
    fn plating_survives_a_round_trip() {
        let mut layer = drill_layer();
        layer.drill_tools.insert(
            1,
            DrillTool {
                plating: Plating::Plated,
                kind: DrillKind::Drill,
                hole: HoleKind::Via,
            },
        );
        layer.drill_tools.insert(
            2,
            DrillTool {
                plating: Plating::NonPlated,
                kind: DrillKind::Drill,
                hole: HoleKind::Component,
            },
        );
        let text = excellon_text(&layer);
        assert!(text.contains("TA.AperFunction,Plated,PTH,ViaDrill"));
        assert!(text.contains("TA.AperFunction,NonPlated,NPTH,ComponentDrill"));
        let parsed = crate::parse("drill", text.as_bytes()).expect("round trip");
        let via = parsed
            .layer
            .drill_tools
            .values()
            .find(|tool| tool.hole == HoleKind::Via)
            .expect("via tool");
        assert_eq!(via.plating, Plating::Plated);
        let mounting = parsed
            .layer
            .drill_tools
            .values()
            .find(|tool| tool.hole == HoleKind::Component)
            .expect("component tool");
        assert_eq!(mounting.plating, Plating::NonPlated);
    }

    proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(32))]

        #[test]
        fn a_written_drill_file_round_trips(
            hits in proptest::collection::vec(
                (0u8..2, -20_000i64..20_000, -20_000i64..20_000),
                1..30,
            ),
            slot in (-20_000i64..20_000, -20_000i64..20_000, -20_000i64..20_000, -20_000i64..20_000),
        ) {
            let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
            for (code, diameter) in [(1u32, 800_000i64), (2, 1_600_000)] {
                layer.apertures.insert(
                    code,
                    Aperture {
                        code,
                        shape: ApertureShape::Circle {
                            diameter: Nm::new(diameter),
                        },
                    },
                );
            }
            for (tool, x, y) in &hits {
                let point = Point::new(Nm::new(x * 1_000), Nm::new(y * 1_000));
                layer.add_object(
                    ObjectKind::Flash,
                    u32::from(*tool) + 1,
                    Nm::ZERO,
                    &[point],
                    &[],
                );
            }
            let start = Point::new(Nm::new(slot.0 * 1_000), Nm::new(slot.1 * 1_000));
            let end = Point::new(Nm::new(slot.2 * 1_000), Nm::new(slot.3 * 1_000));
            layer.add_object(ObjectKind::Trace, 2, Nm::new(1_600_000), &[start, end], &[]);

            let mut used = std::collections::BTreeSet::new();
            for (tool, _, _) in &hits {
                used.insert(u32::from(*tool) + 1);
            }
            used.insert(2);

            let text = excellon_text(&layer);
            let parsed = crate::parse("drill.drl", text.as_bytes()).expect("writer output parses");
            prop_assert_eq!(parsed.stats.tools, used.len());
            prop_assert_eq!(parsed.stats.hits, hits.len());
            prop_assert_eq!(parsed.stats.slots, 1);
        }
    }

    #[test]
    fn tools_are_numbered_by_diameter() {
        let text = excellon_text(&drill_layer());
        assert!(text.starts_with("M48\nMETRIC,TZ\nG90\nT1C0.800\nT2C3.200\n%\nG05\n"));
        assert!(text.ends_with("M30\n"));
    }

    #[test]
    fn hits_and_slots_are_grouped_by_tool() {
        let text = excellon_text(&drill_layer());
        assert!(text.contains("T1\nX10.000Y20.000\n"));
        assert!(text.contains("T2\nX0.000Y0.000\nG00X0.000Y0.000\nM15\nG01X5.000Y0.000\nM16\n"));
    }

    #[test]
    fn same_size_tools_keep_their_plating() {
        let mut layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        for (code, x) in [(1u32, 1_000_000i64), (2, 5_000_000)] {
            layer.apertures.insert(
                code,
                Aperture {
                    code,
                    shape: ApertureShape::Circle {
                        diameter: Nm::new(1_000_000),
                    },
                },
            );
            layer.add_object(
                ObjectKind::Flash,
                code,
                Nm::ZERO,
                &[Point::new(Nm::new(x), Nm::new(0))],
                &[],
            );
        }
        layer.drill_tools.insert(
            1,
            DrillTool {
                plating: Plating::Plated,
                kind: DrillKind::Drill,
                hole: HoleKind::Via,
            },
        );
        layer.drill_tools.insert(
            2,
            DrillTool {
                plating: Plating::NonPlated,
                kind: DrillKind::Drill,
                hole: HoleKind::Component,
            },
        );

        let text = excellon_text(&layer);
        // One size, two tools: the attributes are what keeps them apart.
        assert_eq!(text.matches("C1.000\n").count(), 2, "{text}");
        assert!(text.contains("TA.AperFunction,Plated,PTH,ViaDrill"));
        assert!(text.contains("TA.AperFunction,NonPlated,NPTH,ComponentDrill"));

        let parsed = crate::parse("drill", text.as_bytes()).expect("round trip");
        assert_eq!(parsed.stats.tools, 2);
        assert_eq!(parsed.stats.hits, 2);
        assert_eq!(
            parsed
                .layer
                .drill_tools
                .values()
                .filter(|tool| tool.plating == Plating::Plated)
                .count(),
            1
        );
        assert_eq!(
            parsed
                .layer
                .drill_tools
                .values()
                .filter(|tool| tool.plating == Plating::NonPlated)
                .count(),
            1
        );
    }

    #[test]
    fn an_empty_layer_still_produces_a_valid_file() {
        let layer = Layer::new("drill", LayerKind::Drill, LayerSide::None);
        let text = excellon_text(&layer);
        assert_eq!(text, "M48\nMETRIC,TZ\nG90\n%\nG05\nM30\n");
    }
}
