//! The filesystem edge of `layout.json`: an explicit save that can report it
//! failed, with the text written beside the file and renamed over it so a full
//! disk leaves the previous settings intact.

use std::path::Path;

use crate::layout::Layout;

impl Layout {
    /// Writes the layout to `path` and reports a failure to the caller.
    ///
    /// The text is written beside the file and renamed over it, so a full disk
    /// or a refused permission leaves the previous settings intact instead of
    /// truncating them. Every private folder is removed first.
    pub(crate) fn save_to(&self, path: &Path) -> Result<(), String> {
        let Some(parent) = path.parent() else {
            return Err(format!("`{}` has no folder", path.display()));
        };
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
        let text = self
            .to_json(&crate::privacy::Privacy::from_env(false))
            .ok_or_else(|| "the settings could not be serialised".to_owned())?;
        let temporary = path.with_extension("json.tmp");
        std::fs::write(&temporary, text)
            .map_err(|error| format!("{}: {error}", temporary.display()))?;
        if let Err(error) = std::fs::rename(&temporary, path) {
            let _ = std::fs::remove_file(&temporary);
            return Err(format!("{}: {error}", path.display()));
        }
        Ok(())
    }
}
