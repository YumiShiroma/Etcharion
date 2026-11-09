//! Layer output naming and writing.
//!
//! `Path::with_extension` replaces everything after the last dot, which quietly
//! collapsed panel instances onto one file. Keeping the naming here means the
//! export and panel commands share one rule and one collision check.

use std::path::PathBuf;

/// Names an output file after the layer.
///
/// `Path::with_extension` replaces everything after the last dot, and a layer
/// name can carry more dots than a file extension. Replace the extension only
/// when the name really ends with a Gerber or Excellon one; otherwise append
/// the target extension.
fn output_name(layer: &str, extension: &str) -> PathBuf {
    let stem = if etcharion_gerber::is_gerber(layer) || etcharion_excellon::is_excellon(layer) {
        std::path::Path::new(layer).file_stem().map_or_else(
            || layer.to_owned(),
            |stem| stem.to_string_lossy().into_owned(),
        )
    } else {
        layer.to_owned()
    };
    PathBuf::from(format!("{stem}.{extension}"))
}

/// Names a file by keeping the whole layer name and adding the extension.
///
/// Used when the tidy rule above would make two layers collide: `board.gtl`
/// and `board.gm1` both want `board.gbr`, and losing one of them is worse than
/// an extra suffix.
fn appended_name(layer: &str, extension: &str) -> PathBuf {
    let suffix = format!(".{extension}");
    if layer.ends_with(&suffix) {
        PathBuf::from(layer)
    } else {
        PathBuf::from(format!("{layer}{suffix}"))
    }
}

/// Writes every layer as Gerber or Excellon and reports how many were written.
///
/// Names are tidy (source extension replaced) when that is unambiguous, and
/// fall back to keeping the whole layer name when the tidy names collide. Two
/// layers that still collide are an error: a silent overwrite is a missing
/// layer in a fabrication package.
pub(crate) fn write_layers(
    board: &etcharion_model::Board,
    output: &std::path::Path,
    software: &str,
) -> Result<usize, String> {
    let all = (0..board.layers.len()).collect::<Vec<_>>();
    write_selected(board, output, software, &all)
}

/// Writes the selected layers as Gerber or Excellon.
///
/// The naming rules are the ones `write_layers` uses; the subset is resolved
/// first, so a collision is only reported among the files actually written.
pub(crate) fn write_selected(
    board: &etcharion_model::Board,
    output: &std::path::Path,
    software: &str,
    selected: &[usize],
) -> Result<usize, String> {
    write_selected_with(board, output, software, selected, None)
}

/// The same writer with a progress handle the dialog can cancel.
pub(crate) fn write_selected_with(
    board: &etcharion_model::Board,
    output: &std::path::Path,
    software: &str,
    selected: &[usize],
    progress: Option<&etcharion_ui::Progress>,
) -> Result<usize, String> {
    let layers = selected
        .iter()
        .filter_map(|index| board.layers.get(*index))
        .collect::<Vec<_>>();
    let extensions = layers
        .iter()
        .map(|layer| {
            if layer.kind() == etcharion_model::LayerKind::Drill {
                "drl"
            } else {
                "gbr"
            }
        })
        .collect::<Vec<_>>();
    let mut names = layers
        .iter()
        .zip(&extensions)
        .map(|(layer, extension)| output_name(&layer.name, extension))
        .collect::<Vec<_>>();
    let unique = names.iter().collect::<std::collections::BTreeSet<_>>();
    if unique.len() != names.len() {
        names = layers
            .iter()
            .zip(&extensions)
            .map(|(layer, extension)| appended_name(&layer.name, extension))
            .collect();
    }

    let mut seen = std::collections::BTreeSet::new();
    let mut written = 0;
    for ((layer, extension), name) in layers.iter().zip(&extensions).zip(names) {
        if progress.is_some_and(etcharion_ui::Progress::cancelled) {
            return Err("cancelled".to_owned());
        }
        if !seen.insert(name.clone()) {
            return Err(format!(
                "two layers map to {}; rename one before exporting",
                output.join(&name).display()
            ));
        }
        let text = if *extension == "drl" {
            etcharion_excellon::excellon_text(layer)
        } else {
            etcharion_gerber::gerber_text(layer, software)
        };
        let target = output.join(&name);
        std::fs::write(&target, text)
            .map_err(|error| format!("cannot write {}: {error}", target.display()))?;
        written += 1;
        if let Some(progress) = progress {
            progress.advance();
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::output_name;

    #[test]
    fn a_source_extension_is_replaced() {
        assert_eq!(
            output_name("board.gbl", "gbr"),
            std::path::Path::new("board.gbr")
        );
        assert_eq!(
            output_name("board.drl", "drl"),
            std::path::Path::new("board.drl")
        );
        assert_eq!(
            output_name("board.gtl", "gbr"),
            std::path::Path::new("board.gbr")
        );
    }

    #[test]
    fn a_dotted_layer_name_keeps_its_suffix() {
        // The bug: all four names collapsed to `board.gbl.gbr`.
        let names: Vec<_> = ["c0r0", "c0r1", "c1r0", "c1r1"]
            .iter()
            .map(|instance| output_name(&format!("board.gbl.{instance}"), "gbr"))
            .collect();
        let unique: std::collections::BTreeSet<_> = names.iter().collect();
        assert_eq!(unique.len(), 4, "instances must not share a file name");
        assert_eq!(
            names[0],
            std::path::Path::new("board.gbl.c0r0.gbr"),
            "the instance suffix must survive"
        );
    }

    #[test]
    fn a_name_without_an_extension_gains_one() {
        assert_eq!(
            output_name("Panel_Outline", "gbr"),
            std::path::Path::new("Panel_Outline.gbr")
        );
        assert_eq!(
            output_name("Fiducials", "gbr"),
            std::path::Path::new("Fiducials.gbr")
        );
    }
}
