//! Destination names for the export dialog.

use std::path::{Path, PathBuf};

/// Where an export goes, given the document it belongs to.
///
/// Board exports keep their historical names; panel and stencil exports live in
/// their own folders so a later board export cannot overwrite them, and their
/// single-file formats have the company of that folder.
pub(crate) fn export_path_for(base: &Path, stem: &str, format: usize, scope: &str) -> PathBuf {
    let suffix = if scope == "board" {
        String::new()
    } else {
        format!("-{scope}")
    };
    match format {
        0 => base.join(format!("export{suffix}")),
        1 => base.join(format!("odb{suffix}")),
        3 => base.join(format!("drill{suffix}")),
        2 if suffix.is_empty() => base.join(format!("{stem}.ipc2581")),
        2 => base
            .join(format!("export{suffix}"))
            .join(format!("{stem}.ipc2581")),
        _ if suffix.is_empty() => base.join(format!("{stem}.dxf")),
        _ => base
            .join(format!("export{suffix}"))
            .join(format!("{stem}.dxf")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_and_stencil_exports_keep_their_own_folders() {
        let base = std::path::Path::new("/out");
        assert_eq!(
            export_path_for(base, "b", 0, "board"),
            std::path::PathBuf::from("/out/export")
        );
        assert_eq!(
            export_path_for(base, "b", 0, "panel"),
            std::path::PathBuf::from("/out/export-panel")
        );
        assert_eq!(
            export_path_for(base, "b", 2, "panel"),
            std::path::PathBuf::from("/out/export-panel/b.ipc2581")
        );
        assert_eq!(
            export_path_for(base, "b", 1, "stencil"),
            std::path::PathBuf::from("/out/odb-stencil")
        );
        assert_eq!(
            export_path_for(base, "b", 3, "panel"),
            std::path::PathBuf::from("/out/drill-panel")
        );
        assert_eq!(
            export_path_for(base, "b", 4, "stencil"),
            std::path::PathBuf::from("/out/export-stencil/b.dxf")
        );
    }
}
