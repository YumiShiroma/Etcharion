//! The names a fabrication file becomes in the layer stack.
//!
//! An exporter's own extension and its function suffix both say something the
//! content does not, so the rules live here rather than in the loader.

/// The layer name a file gives: its own name without a file extension.
///
/// A format suffix (`.gbr`, `.drl`, `.txt`) is dropped outright. A function
/// suffix (`sample.GTP`, `panel.gm1`) names the layer, not the file, so it
/// becomes a hyphenated part of the name: `sample-GTP`. The type still decides
/// what the layer is, and two layers of one board keep distinct names without
/// an extension-looking dot in them.
pub(crate) fn layer_name(file_name: &str) -> String {
    let Some((stem, extension)) = file_name.rsplit_once('.') else {
        return file_name.to_owned();
    };
    let lower = extension.to_ascii_lowercase();
    let stem = if matches!(lower.as_str(), "gbr" | "drl" | "txt") {
        stem
    } else {
        file_name
    };
    let Some((base, function)) = stem.rsplit_once('.') else {
        return stem.to_owned();
    };
    if etcharion_gerber::is_gerber(&format!("layer.{function}")) {
        format!("{base}-{function}")
    } else {
        stem.to_owned()
    }
}

/// Lets an exporter's own extension settle a layer the content left `Other`.
///
/// CAM350 writes the board frame as `.brd`; the file attribute has already had
/// its say, so this only fills the silence left after it.
pub(crate) fn apply_name_hint(layer: &mut etcharion_model::Layer, name: &str) {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    if layer.kind() == etcharion_model::LayerKind::Other
        && extension.is_some_and(|extension| extension.eq_ignore_ascii_case("brd"))
    {
        layer.ty = etcharion_model::LayerType::Border;
        layer.side = etcharion_model::LayerSide::None;
    }
}

#[cfg(test)]
mod tests {
    use super::layer_name;

    #[test]
    fn a_layer_is_named_without_its_artwork_extension() {
        assert_eq!(layer_name("sample.GTP.gbr"), "sample-GTP");
        assert_eq!(layer_name("Frame.GBR"), "Frame");
        assert_eq!(layer_name("drill.TXT"), "drill");
        assert_eq!(layer_name("max37-PTH.drl"), "max37-PTH");
        // A function extension names the layer; it loses its dot.
        assert_eq!(layer_name("sample.GTP"), "sample-GTP");
        assert_eq!(layer_name("panel.gm1"), "panel-gm1");
        assert_eq!(layer_name("sample.gtp.gbr"), "sample-gtp");
        assert_eq!(layer_name("outline"), "outline");
    }
}
