//! Apertures read out of a Gerber file.
//!
//! A job carries pads this program has no shape for — an `AM` macro with a
//! cross, a rounded pad from another tool — and they are already parsed when the
//! file is read. This module is the adapter that turns a file into a list a
//! window can show; it lives here, not in the interface, because the interface
//! is not allowed to know file formats.

use std::path::Path;

use etcharion_model::{ApertureShape, Point};

/// One D-code of a file, with its outline.
#[derive(Clone, Debug)]
pub struct FileAperture {
    /// The file's D-code.
    pub code: u32,
    /// The shape as the parser resolved it.
    pub shape: ApertureShape,
    /// The rings the shape reduces to, empty when it has no outline.
    pub rings: Vec<Vec<Point>>,
}

/// Reads every aperture of a Gerber file that has an outline, in D-code order.
///
/// # Errors
///
/// Returns the error text when the file cannot be read or is not Gerber.
pub fn read_gerber_apertures(path: &Path) -> Result<Vec<FileAperture>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().to_string(),
    );
    let parsed = etcharion_gerber::parse(&name, &bytes)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    // A shape the model cannot draw has no outline to preview or place; it
    // stays out rather than arriving as an empty row.
    let mut apertures = parsed
        .layer
        .apertures
        .values()
        .filter_map(|aperture| {
            let rings = aperture.shape.outline()?;
            Some(FileAperture {
                code: aperture.code,
                rings,
                shape: aperture.shape.clone(),
            })
        })
        .collect::<Vec<_>>();
    apertures.sort_by_key(|aperture| aperture.code);
    Ok(apertures)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GERBER: &str = "\
%FSLAX46Y46*%
%MOMM*%
%AMCROSS*
1,1,1.0,0,0*%
%ADD10C,0.250*%
%ADD11CROSS*%
D10*
X1000000Y1000000D03*
D11*
X3000000Y1000000D03*
M02*
";

    #[test]
    fn a_macro_arrives_with_its_rings() {
        let dir = std::env::temp_dir().join("etcharion-aperture-file-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("macro.gbr");
        std::fs::write(&path, GERBER).unwrap();
        let apertures = read_gerber_apertures(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(apertures.len(), 2);
        assert_eq!(apertures[0].code, 10);
        assert!(matches!(apertures[0].shape, ApertureShape::Circle { .. }));
        assert_eq!(apertures[1].code, 11);
        assert!(
            !apertures[1].rings.is_empty(),
            "the macro reduces to an outline"
        );
    }

    #[test]
    fn a_missing_file_is_an_error() {
        assert!(read_gerber_apertures(Path::new("/nonexistent/x.gbr")).is_err());
    }
}
