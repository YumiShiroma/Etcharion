//! RS-274X writing.
//!
//! The output deliberately mirrors the reference writer line for line: the same
//! zero suppression, the same six-decimal aperture fields, the same two `G01`
//! markers, the same order of aperture definitions and operations. A project
//! written by either implementation must reopen in the other, and the cheapest
//! way to keep that true is to emit the same bytes.
//!
//! An arc whose `ArcSpec` still matches its samples is written as `G02`/`G03`;
//! a hint an edit left behind falls back to the polyline of its points.

mod aperture;
mod attributes;
mod format;
mod objects;
#[cfg(test)]
mod tests;

use std::fmt::Write as _;

use etcharion_model::{Layer, Nm, ObjectKind, Polarity};

pub use format::Precision;

use aperture::{Registry, aperture_definition};
use objects::{arc_hint, write_arc, write_flash, write_polygon, write_region, write_trace};

/// Fallback stroke diameter for regions and unknown apertures, in nanometres.
pub const DEFAULT_APERTURE_NM: i64 = 100_000;

const INTEGER_DIGITS: u32 = 4;

/// Renders a layer as an RS-274X document in the default 4:6 precision.
///
/// `software` is the generator string for the `TF.GenerationSoftware` attribute.
#[must_use]
pub fn gerber_text(layer: &Layer, software: &str) -> String {
    gerber_text_with(layer, software, Precision::default())
}

/// Renders a layer with the coordinate precision the operator chose.
///
/// The integer part stays four digits; 4:4 and 4:5 round the coordinates to
/// 0.1 µm and 0.01 µm, and 4:6 is the nanometre the model already holds.
/// Aperture sizes are decimals in millimetres and do not depend on the
/// coordinate format.
#[must_use]
pub fn gerber_text_with(layer: &Layer, software: &str, precision: Precision) -> String {
    let mut registry = Registry::from_layer(layer);

    let mut attributes = layer.attributes.clone();
    attributes.insert(
        ".FilePolarity".to_owned(),
        if layer.polarity == Polarity::Positive {
            "Positive"
        } else {
            "Negative"
        }
        .to_owned(),
    );
    // The generator is an attribute like any other: adding it to the map
    // rather than past the map included it only for layers that had no
    // attributes at all, which is the opposite of a modern Gerber.
    attributes
        .entry(".GenerationSoftware".to_owned())
        .or_insert_with(|| software.to_owned());

    let mut body = String::new();
    for (key, value) in &attributes {
        let _ = writeln!(body, "%TF{key},{value}*%");
    }
    let digits = precision.digits();
    let _ = write!(
        body,
        "%FSLAX{INTEGER_DIGITS}{digits}Y{INTEGER_DIGITS}{digits}*%\n%MOMM*%\n"
    );
    // The layer's own polarity is a property of the film, not of the objects:
    // `%TF.FilePolarity,Negative*%` already tells the reader to invert, so the
    // artwork is always written dark. An object that is itself clear changes
    // the polarity for its own commands and changes it back afterwards.
    body.push_str("%LPD*%\n");
    body.push_str("G01*\n");

    let has_region = layer
        .objects
        .iter()
        .any(|object| object.kind == ObjectKind::Region && object.len >= 3);
    let region_code = if has_region {
        Some(registry.circle_code(Nm::new(DEFAULT_APERTURE_NM)))
    } else {
        None
    };

    let mut operations = String::new();
    let mut clear = false;
    for (index, object) in layer.objects.iter().enumerate() {
        if object.clear != clear {
            operations.push_str(if object.clear { "%LPC*%\n" } else { "%LPD*%\n" });
            clear = object.clear;
        }
        match object.kind {
            ObjectKind::Flash => {
                let code = registry.source_code(object.aperture, object, layer);
                operations.push_str(&write_flash(object, code, layer, precision));
            }
            ObjectKind::Arc => {
                let code = registry.circle_code(object.width);
                if object.len >= 2 {
                    // An arc whose hint still fits its points goes out as an
                    // arc; anything else is written as the polyline it is.
                    operations.push_str(&match arc_hint(object, layer) {
                        Some(spec) => write_arc(object, code, layer, spec, precision),
                        None => write_trace(object, code, layer, precision),
                    });
                }
            }
            ObjectKind::Trace => {
                // The code is allocated even for a degenerate trace, because the
                // reference writer does the same and its aperture table ends up
                // in the file either way.
                let code = registry.circle_code(object.width);
                if object.len >= 2 {
                    operations.push_str(&write_trace(object, code, layer, precision));
                }
            }
            ObjectKind::Polygon => {
                let code = registry.circle_code(object.width);
                if object.len >= 3 {
                    operations.push_str(&write_polygon(object, index, code, layer, precision));
                }
            }
            ObjectKind::Region => {
                if let Some(code) = region_code {
                    let _ = writeln!(operations, "D{code}*");
                    operations.push_str(&write_region(
                        object,
                        index,
                        object.clear,
                        layer,
                        precision,
                    ));
                }
            }
        }
    }

    for aperture in registry.definitions.values() {
        if let Some(definition) = aperture_definition(aperture) {
            body.push_str(&definition);
            body.push('\n');
        }
    }

    body.push_str("G01*\n");
    body.push_str(&operations);
    body.push_str("M02*\n");
    body
}
