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

/// Why a typed destination cannot be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// Nothing is typed, or only spaces.
    Empty,
    /// The name ends in a dot or a space, or is `.` or `..`.
    Reserved,
    /// The name holds a character a file name cannot.
    BadCharacter(char),
    /// A file format was pointed at a folder.
    Folder,
    /// A folder format was pointed at a file.
    File,
}

impl Fault {
    /// The Fluent key that names the fault.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Empty => "export-needs-path",
            Self::Reserved => "export-name-reserved",
            Self::BadCharacter(_) => "export-name-character",
            Self::Folder => "export-name-is-folder",
            Self::File => "export-name-is-file",
        }
    }
}

/// Characters a name cannot hold, whichever filesystem the export lands on.
///
/// Linux would accept most of them; a folder copied to a Windows share or a
/// FAT stick then fails to open, which is a worse surprise than a refusal here.
const FORBIDDEN: [char; 8] = ['<', '>', ':', '"', '|', '?', '*', '\0'];

/// Checks a typed destination before the job starts.
///
/// A name that cannot be written fails the job with an operating-system message
/// after the progress card has already appeared. The dialog can say the same
/// thing in one line before anything runs, and say which part is wrong.
///
/// This reads the disk: it asks whether the destination already exists and what
/// it is.
pub(crate) fn destination_fault(path: &Path, folder: bool) -> Option<Fault> {
    if path.as_os_str().is_empty() {
        return Some(Fault::Empty);
    }
    let name = path.file_name()?.to_string_lossy().into_owned();
    if name.trim().is_empty() {
        return Some(Fault::Empty);
    }
    if name == "." || name == ".." || name.ends_with(' ') || name.ends_with('.') {
        return Some(Fault::Reserved);
    }
    if let Some(bad) = name
        .chars()
        .find(|character| FORBIDDEN.contains(character) || character.is_control())
    {
        return Some(Fault::BadCharacter(bad));
    }
    match (path.exists(), path.is_dir()) {
        (true, true) if !folder => Some(Fault::Folder),
        (true, false) if folder => Some(Fault::File),
        _ => None,
    }
}

/// The fault in a typed destination, with the trim the field needs.
pub(crate) fn typed_fault(typed: &str, folder: bool) -> Option<Fault> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Some(Fault::Empty);
    }
    destination_fault(Path::new(typed), folder)
}

/// The fault in words, naming the character when there is one.
pub(crate) fn fault_text(localizer: &etcharion_i18n::Localizer, fault: Fault) -> String {
    let text = localizer.tr(fault.key());
    match fault {
        Fault::BadCharacter(character) => format!("{text}: {character}"),
        _ => text,
    }
}

/// Keeps a typed destination, replaces one that was only the previous default.
pub(crate) fn next_export_path(current: &str, last_default: &str, new_default: &str) -> String {
    if current.trim().is_empty() || current == last_default {
        new_default.to_owned()
    } else {
        current.to_owned()
    }
}

/// The extension a single-file format writes.
pub(crate) fn file_extension(format: usize) -> &'static str {
    match format {
        2 => "ipc2581",
        4 => "dxf",
        _ => "",
    }
}

/// The file name used when a file format has no path yet.
pub(crate) fn default_file_name(format: usize) -> std::ffi::OsString {
    match format {
        2 => "board.ipc2581".into(),
        4 => "board.dxf".into(),
        _ => "export".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_cannot_be_written_is_named_before_the_job() {
        let path = |text: &str| PathBuf::from(text);
        assert_eq!(destination_fault(&path(""), false), Some(Fault::Empty));
        assert_eq!(destination_fault(&path("   "), false), Some(Fault::Empty));
        assert_eq!(
            destination_fault(&path("/out/export."), false),
            Some(Fault::Reserved)
        );
        assert_eq!(
            destination_fault(&path("/out/export "), true),
            Some(Fault::Reserved)
        );
        assert_eq!(
            destination_fault(&path("/out/ex:port"), false),
            Some(Fault::BadCharacter(':'))
        );
        assert_eq!(
            destination_fault(&path("/out/ex\tport"), true),
            Some(Fault::BadCharacter('\t'))
        );
        // A plain path and a path with spaces inside the name are both fine.
        assert_eq!(destination_fault(&path("/out/board.dxf"), false), None);
        assert_eq!(destination_fault(&path("/out/my board"), true), None);
        // The names are named, so the caller does not have to spell the text.
        assert_eq!(Fault::BadCharacter(':').key(), "export-name-character");
        // The field is trimmed before it is read, so spaces around a path are
        // not a fault of their own.
        assert_eq!(typed_fault("   ", false), Some(Fault::Empty));
        assert_eq!(typed_fault(" /out/board.dxf ", false), None);
    }

    #[test]
    fn a_destination_that_is_the_wrong_kind_is_caught_before_the_write() {
        let root = std::env::temp_dir().join("etcharion-export-fault");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("taken")).expect("the test owns this folder");
        std::fs::write(root.join("taken.pdx"), b"x").expect("the test owns this file");
        assert_eq!(
            destination_fault(&root.join("taken"), false),
            Some(Fault::Folder)
        );
        assert_eq!(
            destination_fault(&root.join("taken.pdx"), true),
            Some(Fault::File)
        );
        // The matching kinds are what the formats expect.
        assert_eq!(destination_fault(&root.join("taken"), true), None);
        assert_eq!(destination_fault(&root.join("taken.pdx"), false), None);
        // A destination that does not exist yet is a normal first export.
        assert_eq!(destination_fault(&root.join("fresh"), true), None);
        std::fs::remove_dir_all(&root).expect("the test owns this folder");
    }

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
