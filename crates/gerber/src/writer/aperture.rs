//! Aperture codes: the registry that hands them out and their `ADD` definitions.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use etcharion_model::{Aperture, ApertureShape, GraphicObject, Layer, Nm};

use super::DEFAULT_APERTURE_NM;
use super::format::{Format, length};

/// True when the shape has a native `ADD` command.
fn is_native(shape: &ApertureShape) -> bool {
    match shape {
        ApertureShape::Circle { .. } => true,
        // A rotated rectangle or stadium has no native command; the outline
        // macro below keeps it exact, which is what the reader expects back.
        // The same goes for round or chamfered corners: `R` has no corner
        // styling, so writing one would silently square the pad off.
        ApertureShape::Rectangle {
            rotation, corner, ..
        } => rotation.get() == 0.0 && *corner == etcharion_model::CornerStyle::Square,
        ApertureShape::Obround { rotation, .. } => rotation.get() == 0.0,
        ApertureShape::Polygon { vertices, .. } => *vertices >= 3,
        // Everything else is written as an outline macro, which is valid
        // RS-274X and round-trips through this reader.
        ApertureShape::RoundedRectangle { .. }
        | ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Donut { .. }
        | ApertureShape::Thermal { .. }
        | ApertureShape::DPack { .. }
        | ApertureShape::HomePlate { .. }
        | ApertureShape::Unsupported => false,
    }
}

/// Renders an outline macro for a shape that has no native command.
///
/// One primitive per ring, so a disjoint macro keeps all of its parts. The
/// layout matches the reference writer, including the repeated closing point.
fn outline_macro(code: u32, rings: &[etcharion_model::Ring], format: Format) -> Option<String> {
    let mut primitives = String::new();
    let mut used = 0usize;

    for ring in rings {
        if ring.len() < 3 {
            continue;
        }
        used += 1;
        let _ = write!(primitives, "4,1,{},", ring.len());
        for point in ring {
            let _ = write!(
                primitives,
                "{:.6},{:.6},",
                length(point.x, format),
                length(point.y, format)
            );
        }
        let _ = write!(
            primitives,
            "{:.6},{:.6},0*",
            length(ring[0].x, format),
            length(ring[0].y, format)
        );
    }

    if used == 0 {
        return None;
    }

    let name = format!("ETCHARION_OUTLINE_{code}");
    Some(format!("%AM{name}*{primitives}%\n%ADD{code}{name}*%"))
}

/// Allocates output D-codes while preserving valid source numbers.
pub(super) struct Registry {
    pub(super) definitions: BTreeMap<u32, Aperture>,
    code_map: BTreeMap<u32, u32>,
    diameter_codes: BTreeMap<i64, u32>,
    next: u32,
}

impl Registry {
    pub(super) fn from_layer(layer: &Layer) -> Self {
        let mut definitions = BTreeMap::new();
        let mut code_map = BTreeMap::new();
        let mut diameter_codes = BTreeMap::new();
        let mut next = 10u32;

        for (source, aperture) in &layer.apertures {
            if aperture.shape.outline().is_none() {
                continue;
            }
            let mut code = if *source >= 10 && !definitions.contains_key(source) {
                *source
            } else {
                0
            };
            if code == 0 {
                while definitions.contains_key(&next) || layer.apertures.contains_key(&next) {
                    next += 1;
                }
                code = next;
                next += 1;
            }
            let converted = Aperture {
                code,
                shape: aperture.shape.clone(),
            };
            if let ApertureShape::Circle { diameter } = converted.shape {
                diameter_codes.entry(diameter.get()).or_insert(code);
            }
            definitions.insert(code, converted);
            code_map.insert(*source, code);
        }

        Self {
            definitions,
            code_map,
            diameter_codes,
            next: next.max(10),
        }
    }

    fn allocate(&mut self, shape: ApertureShape) -> u32 {
        let mut code = self.next;
        while self.definitions.contains_key(&code) {
            code += 1;
        }
        self.next = code + 1;
        self.definitions.insert(
            code,
            Aperture {
                code,
                shape: shape.clone(),
            },
        );
        if let ApertureShape::Circle { diameter } = shape {
            self.diameter_codes.entry(diameter.get()).or_insert(code);
        }
        code
    }

    pub(super) fn circle_code(&mut self, diameter: Nm) -> u32 {
        let diameter = diameter.get().max(1);
        if let Some(code) = self.diameter_codes.get(&diameter) {
            return *code;
        }
        let code = self.allocate(ApertureShape::Circle {
            diameter: Nm::new(diameter),
        });
        self.diameter_codes.insert(diameter, code);
        code
    }

    pub(super) fn source_code(
        &mut self,
        source: u32,
        object: &GraphicObject,
        layer: &Layer,
    ) -> u32 {
        if let Some(code) = self.code_map.get(&source) {
            return *code;
        }
        let diameter = layer
            .object_bounds(object)
            .map_or(DEFAULT_APERTURE_NM, |bounds| {
                bounds.width().get().max(bounds.height().get()).max(1)
            });
        self.circle_code(Nm::new(diameter))
    }
}

pub(super) fn aperture_definition(aperture: &Aperture, format: Format) -> Option<String> {
    if !is_native(&aperture.shape) {
        return outline_macro(aperture.code, &aperture.shape.outline()?, format);
    }
    let code = aperture.code;
    let mut text = String::new();
    match &aperture.shape {
        ApertureShape::Circle { diameter } => {
            let _ = write!(text, "%ADD{code}C,{:.6}*%", length(*diameter, format));
        }
        ApertureShape::Rectangle { width, height, .. } => {
            let _ = write!(
                text,
                "%ADD{code}R,{:.6}X{:.6}*%",
                length(*width, format),
                length(*height, format)
            );
        }
        ApertureShape::Obround { width, height, .. } => {
            let _ = write!(
                text,
                "%ADD{code}O,{:.6}X{:.6}*%",
                length(*width, format),
                length(*height, format)
            );
        }
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation,
        } => {
            let _ = write!(
                text,
                "%ADD{code}P,{:.6}X{vertices}X{}*%",
                length(*diameter, format),
                degrees(rotation.get())
            );
        }
        _ => return None,
    }
    Some(text)
}

/// Formats an angle the way `str.format` does with `{:g}`.
fn degrees(value: f64) -> String {
    let text = format!("{value}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}
