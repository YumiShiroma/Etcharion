//! The step `profile` as the board outline layer.
//!
//! ODB++ stores the board's cut shape in `steps/<step>/profile`, in the same
//! features grammar as a layer. Most exporters write no outline layer in
//! `matrix/matrix`, so reading only the matrix left the board with no Border
//! layer. The matrix stays authoritative for every layer it lists: the profile
//! is read only when the matrix itself supplies no [`LayerKind::Outline`]
//! layer. An outline the matrix already names (a `ROUT` layer, Altium's
//! `KEEP-OUT_LAYER__BOARD`, or a border-named document layer) is kept and the
//! profile is not added beside it, so the board never has two borders to
//! measure or rule against.

use std::io::ErrorKind;
use std::path::Path;

use etcharion_model::{Board, Layer, LayerKind, LayerSide};

use crate::features;
use crate::paths::under_root;
use crate::{OdbError, OdbStats, Text, decode_with_hint};

/// Name of the outline layer read from the step profile.
const PROFILE_LAYER: &str = "Profile";

/// Reads `steps/<step>/profile` into an outline layer unless the matrix named
/// an outline already.
///
/// A missing profile is not an error: many jobs carry the outline only in the
/// matrix. Any other read failure is reported like a layer's.
pub(crate) fn read_profile(
    job_root: &Path,
    step_root: &Path,
    has_matrix_outline: bool,
    layer_text: &Text<'_>,
    board: &mut Board,
    stats: &mut OdbStats,
) -> Result<(), OdbError> {
    if has_matrix_outline {
        return Ok(());
    }
    let path = under_root(job_root, step_root.join("profile"), "profile")?;
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(OdbError::Io {
                path: path.display().to_string(),
                source,
            });
        }
    };
    let text = decode_with_hint(&bytes, layer_text.encoding);
    let mut layer = Layer::new(PROFILE_LAYER, LayerKind::Outline, LayerSide::None);
    let read = features::read_features(
        &text,
        &mut layer,
        layer_text.font,
        layer_text.user,
        layer_text.pad_rotation,
    );
    stats.pads += read.stats.pads;
    stats.lines += read.stats.lines;
    stats.surfaces += read.stats.surfaces;
    stats.skipped_features += read.stats.skipped;
    stats.unknown_symbols += read.stats.unknown;
    stats.layers += 1;
    board.push(layer);
    Ok(())
}
