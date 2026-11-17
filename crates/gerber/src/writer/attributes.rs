//! `TO` attributes for the object that follows them.

use std::fmt::Write as _;

use etcharion_model::{GraphicObject, Layer};

/// Renders the `TO` attributes that attach to the next object.
pub(super) fn object_attributes(object: &GraphicObject, layer: &Layer) -> String {
    let Some(attributes) = layer.object_attributes(object) else {
        return String::new();
    };
    let mut text = String::new();
    for (key, value) in attributes {
        let _ = writeln!(text, "%TO{key},{value}*%");
    }
    text
}

/// Clears object attributes after the object they described.
pub(super) fn reset_attributes(object: &GraphicObject, layer: &Layer) -> &'static str {
    if layer.object_attributes(object).is_some() {
        "%TD*%\n"
    } else {
        ""
    }
}
