//! `schema`: the JSON contract every report promises.
//!
//! One schema per report a command can print with `--json`. A new key in a
//! report belongs here in the same commit, so a consumer can validate without
//! this code and a rename is visibly a contract change.

use serde_json::{Value, json};

/// Prints the schema for one report.
pub(crate) fn schema(args: &[String]) -> i32 {
    let kind = args.first().map_or("dfm", String::as_str);
    let Some(value) = document(kind) else {
        eprintln!(
            "schema: unknown report `{kind}`; use dfm, info, diff, debris, parts, part-frames, testpoints, check-nets, boolean, panel or
stencil"
        );
        return 2;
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

/// The schema of one report, or `None` when the name is unknown.
fn document(kind: &str) -> Option<Value> {
    let schema = match kind {
        "dfm" => dfm(),
        "info" => info(),
        "diff" => diff(),
        "debris" => debris(),
        "parts" => parts(),
        "part-frames" => part_frames(),
        "testpoints" => testpoints(),
        "check-nets" => check_nets(),
        "boolean" => boolean(),
        "panel" => panel_report(),
        "stencil" => stencil(),
        _ => return None,
    };
    Some(schema)
}

/// A point in nanometres.
fn point() -> Value {
    json!({
        "type": "object",
        "required": ["x", "y"],
        "properties": {
            "x": {"type": "integer"},
            "y": {"type": "integer"}
        }
    })
}

fn dfm_finding() -> Value {
    json!({
        "type": "object",
        "required": ["rule", "severity", "layer", "count", "measured_nm", "limit_nm", "position_nm", "message"],
        "properties": {
            "rule": {"type": "string"},
            "severity": {"enum": ["info", "warning", "error"]},
            "layer": {"type": "string"},
            "layer_index": {
                "type": "integer",
                "minimum": 0,
                "description": "Board layer index; absent for component and board findings"
            },
            "count": {"type": "integer"},
            "measured_nm": {"type": "integer"},
            "limit_nm": {"type": "integer"},
            "position_nm": {
                "type": "array",
                "items": {"type": "integer"},
                "minItems": 2,
                "maxItems": 2
            },
            "message": {"type": "string"}
        }
    })
}

fn dfm() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://etcharion.dev/schema/dfm.schema.json",
        "title": "DFM report",
        "type": "object",
        "required": ["profile", "ipc_class", "findings"],
        "properties": {
            "profile": {"type": "string"},
            "ipc_class": {"type": "integer", "minimum": 1, "maximum": 3},
            "template": {"type": ["string", "null"], "description": "Template name the profile was created from"},
            "level": {"type": ["string", "null"], "description": "Service level identifier, such as `advanced`"},
            "foil_um": {"type": ["integer", "null"], "description": "Selected copper foil in micrometres"},
            "nets": {"type": "integer", "description": "Distinct nets the run was given; zero without connectivity"},
            "net_source": {"enum": ["extracted", "imported"], "description": "Where the nets came from; absent without connectivity"},
            "netlist": {
                "type": ["object", "null"],
                "description": "What an IPC-D-356A import matched; absent when no netlist was read",
                "properties": {
                    "label": {"type": "string"},
                    "nets": {"type": "integer"},
                    "matched": {"type": "integer"},
                    "unmatched": {"type": "integer"},
                    "ambiguous": {"type": "integer"},
                    "conflicts": {"type": "integer"},
                    "propagated": {"type": "integer"},
                    "unnamed_groups": {"type": "integer"},
                    "unnamed_objects": {"type": "integer"},
                    "unnamed_kinds": {"type": "object"},
                    "conflict_samples": {"type": "array", "items": {"type": "string"}},
                    "skipped": {"type": "integer"}
                }
            },
            "findings": {"type": "array", "items": dfm_finding()},
            "waived": {"type": "array", "items": {"type": "object"}}
        }
    })
}

fn info() -> Value {
    json!({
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
            "border_mm": {
                "type": ["array", "null"],
                "items": {"type": "number"},
                "minItems": 4,
                "maxItems": 4
            },
            "layers": {"type": "array", "items": {"type": "object"}}
        }
    })
}

fn diff() -> Value {
    let layer = json!({
        "type": "object",
        "required": ["name", "kind", "before", "after", "added", "removed"],
        "properties": {
            "name": {"type": "string"},
            "kind": {
                "type": "string",
                "description": "Layer kind as `info` spells it: copper, drill, outline, silkscreen, ..."
            },
            "before": {"type": "integer", "description": "Objects before"},
            "after": {"type": "integer", "description": "Objects after"},
            "added": {"type": "integer"},
            "removed": {"type": "integer"},
            "retyped": {"type": "boolean"},
            "before_bounds": {"type": ["array", "null"], "items": {"type": "number"}},
            "after_bounds": {"type": ["array", "null"], "items": {"type": "number"}},
            "apertures_added": {"type": "array", "items": {"type": "integer"}},
            "apertures_removed": {"type": "array", "items": {"type": "integer"}},
            "apertures_changed": {"type": "array", "items": {"type": "integer"}}
        }
    });
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://etcharion.dev/schema/diff.schema.json",
        "title": "Board revision diff",
        "type": "object",
        "required": ["summary", "layers", "components", "nets"],
        "properties": {
            "summary": {"type": "object"},
            "layers": {"type": "array", "items": layer},
            "components": {"type": "object"},
            "nets": {"type": "object"}
        }
    })
}

/// One loose object, as `debris` reports it.
fn debris_item() -> Value {
    json!({
        "type": "object",
        "required": ["layer", "object", "kind", "position"],
        "properties": {
            "layer": {"type": "string"},
            "object": {"type": "integer"},
            "kind": {"type": "string"},
            "position": {
                "type": "array",
                "items": {"type": "integer"},
                "minItems": 2,
                "maxItems": 2
            }
        }
    })
}

fn duplicate_group() -> Value {
    json!({
        "type": "object",
        "required": ["layer", "count", "kind", "position"],
        "properties": {
            "layer": {"type": "string"},
            "count": {"type": "integer"},
            "kind": {"type": "string"},
            "position": {
                "type": "array",
                "items": {"type": "integer"},
                "minItems": 2,
                "maxItems": 2
            }
        }
    })
}

fn debris() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://etcharion.dev/schema/debris.schema.json",
        "title": "Debris report",
        "type": "object",
        "required": ["zero_length", "duplicates", "missing_aperture"],
        "properties": {
            "zero_length": {"type": "array", "items": debris_item()},
            "duplicates": {"type": "array", "items": duplicate_group()},
            "missing_aperture": {"type": "array", "items": debris_item()}
        }
    })
}

fn component_pin() -> Value {
    json!({
        "type": "object",
        "required": ["number", "net", "position", "rotation"],
        "properties": {
            "number": {"type": "string"},
            "net": {"type": ["string", "null"]},
            "position": point(),
            "rotation": {"type": "number"}
        }
    })
}

fn component() -> Value {
    json!({
        "type": "object",
        "required": ["reference", "value", "footprint", "side", "position", "rotation", "pins", "properties"],
        "properties": {
            "reference": {"type": "string"},
            "value": {"type": "string"},
            "footprint": {"type": "string"},
            "side": {"enum": ["Top", "Bottom", "Inner", "None"]},
            "position": point(),
            "rotation": {"type": "number"},
            "pins": {"type": "array", "items": component_pin()},
            "properties": {
                "type": "object",
                "additionalProperties": {"type": "string"}
            }
        }
    })
}

fn parts() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://etcharion.dev/schema/parts.schema.json",
        "title": "Placed components",
        "type": "array",
        "items": component()
    })
}

fn part_frames() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://etcharion.dev/schema/part-frames.schema.json",
        "title": "Part frames as the viewer draws them",
        "type": "array",
        "items": {
            "type": "object",
            "required": ["reference", "centroid_mm", "corners_mm"],
            "properties": {
                "reference": {"type": "string"},
                "centroid_mm": millimetres(),
                "corners_mm": {
                    "type": "array",
                    "items": millimetres(),
                    "minItems": 4,
                    "maxItems": 4
                }
            }
        }
    })
}

/// An `[x, y]` pair in millimetres.
fn millimetres() -> Value {
    json!({
        "type": "array",
        "items": {"type": "number"},
        "minItems": 2,
        "maxItems": 2
    })
}

fn testpoints() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://etcharion.dev/schema/testpoints.schema.json",
        "title": "Probe candidates",
        "type": "array",
        "items": {
            "type": "object",
            "required": ["x_mm", "y_mm", "diameter_mm", "layer", "net"],
            "properties": {
                "x_mm": {"type": "number"},
                "y_mm": {"type": "number"},
                "diameter_mm": {"type": "number"},
                "layer": {"type": "string"},
                "net": {"type": ["integer", "null"]}
            }
        }
    })
}

fn unconnected_example() -> Value {
    json!({
        "type": "object",
        "required": ["layer", "object", "position_mm"],
        "properties": {
            "layer": {"type": "string"},
            "object": {"type": "integer"},
            "position_mm": {
                "type": ["array", "null"],
                "items": {"type": "number"},
                "minItems": 2,
                "maxItems": 2
            }
        }
    })
}

fn check_nets() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://etcharion.dev/schema/check-nets.schema.json",
        "title": "Connectivity health",
        "type": "object",
        "required": ["nets", "connected_objects", "copper_objects", "unconnected", "single_object_nets", "drills", "examples"],
        "properties": {
            "nets": {"type": "integer"},
            "connected_objects": {"type": "integer"},
            "copper_objects": {"type": "integer"},
            "unconnected": {"type": "integer"},
            "single_object_nets": {"type": "integer"},
            "drills": {"type": "integer"},
            "examples": {"type": "array", "items": unconnected_example()}
        }
    })
}

fn boolean() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://etcharion.dev/schema/boolean.schema.json",
        "title": "Boolean operation report",
        "type": "object",
        "required": ["operation", "subject_rings", "cutter_rings", "compounds", "area_mm2", "bbox_mm", "elapsed_ms"],
        "properties": {
            "operation": {"enum": ["union", "subtract", "intersect"]},
            "subject_rings": {"type": "integer"},
            "cutter_rings": {"type": "integer"},
            "compounds": {"type": "integer"},
            "area_mm2": {"type": "number"},
            "bbox_mm": {
                "type": ["array", "null"],
                "items": {"type": "number"},
                "minItems": 4,
                "maxItems": 4
            },
            "elapsed_ms": {"type": "number"}
        }
    })
}

fn panel_report() -> Value {
    let finding = json!({
        "type": "object",
        "required": [
            "rule",
            "severity",
            "layer",
            "count",
            "measured_nm",
            "limit_nm",
            "position_nm",
            "message"
        ],
        "properties": {
            "rule": {"type": "string", "description": "Dotted rule identifier, panel.-prefixed"},
            "severity": {"type": "string", "enum": ["info", "warning", "error"]},
            "layer": {"type": "string", "description": "Empty for a handling rule"},
            "layer_index": {
                "type": "integer",
                "minimum": 0,
                "description": "Board layer index; absent for handling findings"
            },
            "count": {"type": "integer", "minimum": 1},
            "measured_nm": {"type": "integer"},
            "limit_nm": {"type": "integer"},
            "position_nm": {
                "type": "array",
                "items": {"type": "integer"},
                "minItems": 2,
                "maxItems": 2
            },
            "message": {"type": "string"}
        }
    });
    let waiver = json!({"type": "object"});
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://etcharion.dev/schema/panel.schema.json",
        "title": "Panel handling report",
        "type": "object",
        "required": ["profile", "ipc_class", "findings", "waived"],
        "properties": {
            "profile": {"type": "string", "const": "panel"},
            "ipc_class": {"type": "integer", "minimum": 1, "maximum": 3},
            "findings": {"type": "array", "items": finding},
            "waived": {"type": "array", "items": waiver}
        }
    })
}

fn stencil() -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://etcharion.dev/schema/stencil.schema.json",
        "title": "Stencil report",
        "type": "object",
        "required": ["pads", "layers", "min_area_ratio", "below_area", "below_aspect"],
        "properties": {
            "pads": {"type": "integer"},
            "layers": {"type": "integer"},
            "min_area_ratio": {"type": "number"},
            "below_area": {"type": "integer"},
            "below_aspect": {"type": "integer"},
            "datum": {"type": "string", "enum": ["space origin", "stencil origin"]}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key a schema requires must also be described. A `required` entry
    /// without a matching property is the mistake that let `count` go missing
    /// from the DFM schema.
    fn check(node: &Value, path: &str, problems: &mut Vec<String>) {
        if let Some(required) = node["required"].as_array() {
            for key in required.iter().filter_map(Value::as_str) {
                if node["properties"][key].is_null() {
                    problems.push(format!("{path}: required `{key}` has no property"));
                }
            }
        }
        if let Some(properties) = node["properties"].as_object() {
            for (key, child) in properties {
                check(child, &format!("{path}.{key}"), problems);
            }
        }
        if let Some(items) = node.get("items") {
            check(items, &format!("{path}[]"), problems);
        }
    }

    #[test]
    fn every_schema_is_consistent_with_itself() {
        let mut problems = Vec::new();
        for kind in [
            "dfm",
            "info",
            "diff",
            "debris",
            "parts",
            "part-frames",
            "testpoints",
            "check-nets",
            "boolean",
            "stencil",
            "panel",
        ] {
            let schema = document(kind).expect("schema");
            check(&schema, kind, &mut problems);
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn an_unknown_report_is_not_a_schema() {
        assert!(document("nope").is_none());
    }
}
