//! The JSON form of an aperture shape.
//!
//! The library stores payloads as JSON, and the first format kept only a name
//! and a flat list of numbers: a rotated chamfered rectangle came back square,
//! an outline lost its points and a macro lost everything. The definition
//! written here restores the shape the item was made from, and the old payload
//! is still read so files written before it keep working.

use etcharion_model::{ApertureShape, Deg, Nm, Point};
use serde_json::{Value, json};

pub(crate) fn shape_name(shape: &ApertureShape) -> &'static str {
    match shape {
        ApertureShape::Circle { .. } => "circle",
        ApertureShape::Rectangle { .. } => "rectangle",
        ApertureShape::RoundedRectangle { .. } => "rounded_rectangle",
        ApertureShape::Obround { .. } => "obround",
        ApertureShape::Polygon { .. } => "polygon",
        ApertureShape::Outline { .. } => "outline",
        ApertureShape::Macro { .. } => "macro",
        ApertureShape::Donut { .. } => "donut",
        ApertureShape::Thermal { .. } => "thermal",
        ApertureShape::DPack { .. } => "dpack",
        ApertureShape::HomePlate { .. } => "home_plate",
        ApertureShape::Unsupported => "unsupported",
    }
}

pub(crate) fn shape_parameters(shape: &ApertureShape) -> Vec<i64> {
    match shape {
        ApertureShape::Circle { diameter } => vec![diameter.get()],
        ApertureShape::Rectangle { width, height, .. }
        | ApertureShape::Obround { width, height, .. } => {
            vec![width.get(), height.get()]
        }
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            ..
        } => vec![width.get(), height.get(), radius.get()],
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => vec![diameter.get(), i64::from(*vertices), rotation.get() as i64],
        ApertureShape::Outline { points } => points
            .iter()
            .flat_map(|point| [point.x.get(), point.y.get()])
            .collect(),
        ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => Vec::new(),
    }
}

/// The JSON form of one aperture shape.
///
/// The first payload kept a name and a flat list of numbers, which lost the
/// corner style, the outline points and every macro. The definition is written
/// beside that summary and read in preference to it, so an item restores the
/// shape it was made from.
pub(crate) fn shape_to_json(shape: &ApertureShape) -> Option<Value> {
    let value = match shape {
        ApertureShape::Circle { diameter } => json!({
            "kind": "circle",
            "diameter": diameter.get(),
        }),
        ApertureShape::Rectangle {
            width,
            height,
            rotation,
            corner,
            mirror,
            corner_size,
        } => json!({
            "kind": "rectangle",
            "width": width.get(),
            "height": height.get(),
            "rotation": rotation.get(),
            "corner": corner_name(*corner),
            "mirror": mirror_name(*mirror),
            "corner_size": corner_size.get(),
        }),
        ApertureShape::RoundedRectangle {
            width,
            height,
            radius,
            rotation,
        } => json!({
            "kind": "rounded_rectangle",
            "width": width.get(),
            "height": height.get(),
            "radius": radius.get(),
            "rotation": rotation.get(),
        }),
        ApertureShape::Obround {
            width,
            height,
            rotation,
        } => json!({
            "kind": "obround",
            "width": width.get(),
            "height": height.get(),
            "rotation": rotation.get(),
        }),
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => json!({
            "kind": "polygon",
            "diameter": diameter.get(),
            "vertices": vertices,
            "rotation": rotation.get(),
        }),
        ApertureShape::Outline { points } => json!({
            "kind": "outline",
            "points": points_to_json(points),
        }),
        ApertureShape::Macro { shapes } => json!({
            "kind": "macro",
            "shapes": shapes.iter().map(macro_to_json).collect::<Vec<_>>(),
        }),
        ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. } => compound_to_json(shape)?,
        ApertureShape::Unsupported => return None,
    };
    Some(value)
}

/// The families with more than a width and a height.
fn compound_to_json(shape: &ApertureShape) -> Option<Value> {
    Some(match shape {
        ApertureShape::Donut {
            width,
            height,
            thickness,
            rotation,
        } => json!({
            "kind": "donut",
            "width": width.get(),
            "height": height.get(),
            "thickness": thickness.get(),
            "rotation": rotation.get(),
        }),
        ApertureShape::Thermal {
            outer,
            inner,
            spokes,
            spoke_angle,
            gap,
            rotation,
        } => json!({
            "kind": "thermal",
            "outer": outer.get(),
            "inner": inner.get(),
            "spokes": spokes,
            "spoke_angle": spoke_angle.get(),
            "gap": gap.get(),
            "rotation": rotation.get(),
        }),
        ApertureShape::DPack {
            width,
            height,
            gap_x,
            gap_y,
            columns,
            rows,
            corner,
            rotation,
        } => json!({
            "kind": "dpack",
            "width": width.get(),
            "height": height.get(),
            "gap_x": gap_x.get(),
            "gap_y": gap_y.get(),
            "columns": columns,
            "rows": rows,
            // Written since 0.0.728; a file from before reads it as zero.
            "corner": corner.get(),
            "rotation": rotation.get(),
        }),
        ApertureShape::HomePlate {
            width,
            height,
            cut,
            corner_radius,
            rotation,
            variant,
        } => json!({
            "kind": "home_plate",
            "width": width.get(),
            "height": height.get(),
            "cut": cut.get(),
            // Written since 0.0.725; a file from before reads it as zero.
            "corner_radius": corner_radius.get(),
            "rotation": rotation.get(),
            "variant": plate_name(*variant),
        }),
        _ => return None,
    })
}

/// Reads the JSON form written by [`shape_to_json`].
pub(crate) fn shape_from_json(value: &Value) -> Option<ApertureShape> {
    let number = |key: &str| value.get(key)?.as_i64().map(Nm::new);
    let count = |key: &str| value.get(key)?.as_u64().map(|value| value as u32);
    let angle = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    Some(match value.get("kind")?.as_str()? {
        "circle" => ApertureShape::Circle {
            diameter: number("diameter")?,
        },
        "rectangle" => ApertureShape::Rectangle {
            width: number("width")?,
            height: number("height")?,
            rotation: Deg::new(angle("rotation")),
            corner: corner_from(value.get("corner").and_then(Value::as_str)),
            mirror: mirror_from(value.get("mirror").and_then(Value::as_str)),
            corner_size: number("corner_size").unwrap_or(Nm::ZERO),
        },
        "rounded_rectangle" => ApertureShape::RoundedRectangle {
            width: number("width")?,
            height: number("height")?,
            radius: number("radius")?,
            rotation: Deg::new(angle("rotation")),
        },
        "obround" => ApertureShape::Obround {
            width: number("width")?,
            height: number("height")?,
            rotation: Deg::new(angle("rotation")),
        },
        "polygon" => ApertureShape::Polygon {
            diameter: number("diameter")?,
            vertices: count("vertices")?.max(3),
            rotation: Deg::new(angle("rotation")),
        },
        "outline" => ApertureShape::Outline {
            points: points_from_json(value.get("points")?)?,
        },
        "macro" => ApertureShape::Macro {
            shapes: value
                .get("shapes")?
                .as_array()?
                .iter()
                .map(macro_from_json)
                .collect::<Option<Vec<_>>>()?,
        },
        "donut" => ApertureShape::Donut {
            width: number("width")?,
            height: number("height")?,
            thickness: number("thickness")?,
            rotation: Deg::new(angle("rotation")),
        },
        "thermal" => ApertureShape::Thermal {
            outer: number("outer")?,
            inner: number("inner")?,
            spokes: count("spokes")?,
            spoke_angle: Deg::new(angle("spoke_angle")),
            gap: number("gap")?,
            rotation: Deg::new(angle("rotation")),
        },
        "dpack" => ApertureShape::DPack {
            width: number("width")?,
            height: number("height")?,
            gap_x: number("gap_x")?,
            gap_y: number("gap_y")?,
            columns: count("columns")?,
            rows: count("rows")?,
            // Absent in a payload written before 0.0.728: those pads were square.
            corner: number("corner").unwrap_or(Nm::ZERO),
            rotation: Deg::new(angle("rotation")),
        },
        "home_plate" => ApertureShape::HomePlate {
            width: number("width")?,
            height: number("height")?,
            cut: number("cut")?,
            // Absent in a payload written before 0.0.725: those plates were flat.
            corner_radius: number("corner_radius").unwrap_or(Nm::ZERO),
            rotation: Deg::new(angle("rotation")),
            variant: plate_from(value.get("variant").and_then(Value::as_str)),
        },
        _ => return None,
    })
}

fn points_to_json(points: &[Point]) -> Vec<Value> {
    points
        .iter()
        .map(|point| json!([point.x.get(), point.y.get()]))
        .collect()
}

fn points_from_json(value: &Value) -> Option<Vec<Point>> {
    let points = value
        .as_array()?
        .iter()
        .map(|pair| {
            let pair = pair.as_array()?;
            Some(Point::new(
                Nm::new(pair.first()?.as_i64()?),
                Nm::new(pair.get(1)?.as_i64()?),
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    (points.len() >= 3).then_some(points)
}

fn macro_to_json(shape: &etcharion_model::MacroShape) -> Value {
    use etcharion_model::MacroShape;
    match shape {
        MacroShape::Circle { centre, diameter } => json!({
            "kind": "circle",
            "x": centre.x.get(),
            "y": centre.y.get(),
            "diameter": diameter.get(),
        }),
        MacroShape::Rectangle {
            centre,
            width,
            height,
            rotation,
        } => json!({
            "kind": "rectangle",
            "x": centre.x.get(),
            "y": centre.y.get(),
            "width": width.get(),
            "height": height.get(),
            "rotation": rotation.get(),
        }),
        MacroShape::Polygon { points } => json!({
            "kind": "polygon",
            "points": points_to_json(points),
        }),
    }
}

fn macro_from_json(value: &Value) -> Option<etcharion_model::MacroShape> {
    use etcharion_model::MacroShape;
    let number = |key: &str| value.get(key)?.as_i64();
    let centre = || Some(Point::new(Nm::new(number("x")?), Nm::new(number("y")?)));
    Some(match value.get("kind")?.as_str()? {
        "circle" => MacroShape::Circle {
            centre: centre()?,
            diameter: Nm::new(number("diameter")?),
        },
        "rectangle" => MacroShape::Rectangle {
            centre: centre()?,
            width: Nm::new(number("width")?),
            height: Nm::new(number("height")?),
            rotation: Deg::new(value.get("rotation").and_then(Value::as_f64).unwrap_or(0.0)),
        },
        "polygon" => MacroShape::Polygon {
            points: points_from_json(value.get("points")?)?,
        },
        _ => return None,
    })
}

fn corner_name(corner: etcharion_model::CornerStyle) -> &'static str {
    use etcharion_model::CornerStyle as C;
    match corner {
        C::Square => "square",
        C::Round => "round",
        C::Chamfer => "chamfer",
    }
}

fn corner_from(name: Option<&str>) -> etcharion_model::CornerStyle {
    use etcharion_model::CornerStyle as C;
    match name {
        Some("round") => C::Round,
        Some("chamfer") => C::Chamfer,
        _ => C::Square,
    }
}

fn mirror_name(mirror: etcharion_model::Mirror) -> &'static str {
    use etcharion_model::Mirror as M;
    match mirror {
        M::None => "none",
        M::X => "x",
        M::Y => "y",
    }
}

fn mirror_from(name: Option<&str>) -> etcharion_model::Mirror {
    use etcharion_model::Mirror as M;
    match name {
        Some("x") => M::X,
        Some("y") => M::Y,
        _ => M::None,
    }
}

fn plate_name(variant: etcharion_model::HomePlateVariant) -> &'static str {
    use etcharion_model::HomePlateVariant as V;
    match variant {
        V::Plain => "plain",
        V::Inverted => "inverted",
        V::Flat => "flat",
        V::Radius => "radius",
        V::RadiusInverted => "radius_inverted",
    }
}

fn plate_from(name: Option<&str>) -> etcharion_model::HomePlateVariant {
    use etcharion_model::HomePlateVariant as V;
    match name {
        Some("inverted") => V::Inverted,
        Some("flat") => V::Flat,
        Some("radius") => V::Radius,
        Some("radius_inverted") => V::RadiusInverted,
        _ => V::Plain,
    }
}

/// The payload a library aperture is stored with.
pub(crate) fn aperture_payload(shape: &ApertureShape) -> Value {
    let mut payload = json!({
        "shape": shape_name(shape),
        "parameters": shape_parameters(shape),
    });
    if let Some(definition) = shape_to_json(shape)
        && let Some(map) = payload.as_object_mut()
    {
        map.insert("definition".to_owned(), definition);
    }
    payload
}

pub(crate) fn shape_from_payload(payload: &Value) -> Option<ApertureShape> {
    if let Some(definition) = payload.get("definition")
        && let Some(shape) = shape_from_json(definition)
    {
        return Some(shape);
    }
    // The first format: a name and a flat list of numbers.
    let shape = payload.get("shape")?.as_str()?;
    let parameters = payload
        .get("parameters")?
        .as_array()?
        .iter()
        .filter_map(Value::as_i64)
        .collect::<Vec<_>>();

    match shape {
        "circle" => Some(ApertureShape::Circle {
            diameter: Nm::new(*parameters.first()?),
        }),
        "rectangle" => Some(ApertureShape::Rectangle {
            width: Nm::new(*parameters.first()?),
            height: Nm::new(*parameters.get(1)?),
            rotation: Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        }),
        "obround" => Some(ApertureShape::Obround {
            width: Nm::new(*parameters.first()?),
            height: Nm::new(*parameters.get(1)?),
            rotation: Deg::ZERO,
        }),
        "rounded_rectangle" => Some(ApertureShape::RoundedRectangle {
            width: Nm::new(*parameters.first()?),
            height: Nm::new(*parameters.get(1)?),
            radius: Nm::new(*parameters.get(2)?),
            rotation: Deg::ZERO,
        }),
        "polygon" => Some(ApertureShape::Polygon {
            diameter: Nm::new(*parameters.first()?),
            vertices: *parameters.get(1)? as u32,
            rotation: Deg::new(*parameters.get(2).unwrap_or(&0) as f64),
        }),
        "outline" => {
            let points = parameters
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| Point::new(Nm::new(pair[0]), Nm::new(pair[1])))
                .collect::<Vec<_>>();
            (points.len() >= 3).then_some(ApertureShape::Outline { points })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_home_plate_payload_reads_a_zero_corner_radius() {
        let payload = json!({
            "kind": "home_plate",
            "width": 2_000_000,
            "height": 1_000_000,
            "cut": 300_000,
            "rotation": 0.0,
            "variant": "plain",
        });
        let shape = shape_from_json(&payload).expect("an old home plate still reads");
        assert!(
            matches!(shape, ApertureShape::HomePlate { corner_radius, .. } if corner_radius == Nm::ZERO),
            "a payload written before 0.0.725 has square outer corners"
        );
    }

    #[test]
    fn an_old_dpack_payload_reads_a_zero_corner() {
        let payload = json!({
            "kind": "dpack",
            "width": 500_000,
            "height": 400_000,
            "gap_x": 200_000,
            "gap_y": 200_000,
            "columns": 3,
            "rows": 2,
            "rotation": 0.0,
        });
        let shape = shape_from_json(&payload).expect("an old D-pack still reads");
        assert!(
            matches!(shape, ApertureShape::DPack { corner, .. } if corner == Nm::ZERO),
            "a payload written before 0.0.728 has square pads"
        );
    }
}
