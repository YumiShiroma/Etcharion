//! Finding an IPC-D-356 netlist beside a fabrication folder.
//!
//! A Gerber folder often carries the shop's test netlist next to the artwork.
//! When exactly one file in the folder names IPC-D-356 in its head, the DFM and
//! `info` commands read it without a flag; an explicit `--netlist` always wins.
//!
//! The report names the file, not its path. A folder listed in
//! `ETCHARION_PRIVATE_ROOTS` is replaced by a neutral label, the same courtesy
//! the interface applies to a private job.

use std::path::{Path, PathBuf};

use etcharion_model::Board;

/// The private-folder environment variable, as the interface reads it.
const PRIVATE_ROOTS: &str = "ETCHARION_PRIVATE_ROOTS";

/// A netlist the command will apply.
#[derive(Debug)]
pub(crate) struct FoundNetlist {
    /// Name the report may print.
    pub(crate) label: String,
    /// Parsed records.
    pub(crate) netlist: etcharion_dfm::d356::Netlist,
}

/// Reads the explicit netlist, or the one file in a folder that names the format.
///
/// More than one candidate in a folder is not guessed: auto-detection only
/// answers when exactly one file has the header. An explicit path is read even
/// when the folder holds none, and a file without the header is refused.
pub(crate) fn find(input: &Path, explicit: Option<&Path>) -> Result<Option<FoundNetlist>, String> {
    let path = match explicit {
        Some(path) => path.to_path_buf(),
        None => match automatic(input) {
            Some(path) => path,
            None => return Ok(None),
        },
    };
    let netlist = etcharion_dfm::d356::read(&path).map_err(|error| format!("netlist: {error}"))?;
    Ok(Some(FoundNetlist {
        label: label(&path),
        netlist,
    }))
}

/// The one file in a folder whose head names IPC-D-356, if there is exactly one.
fn automatic(input: &Path) -> Option<PathBuf> {
    if !input.is_dir() {
        return None;
    }
    let entries = std::fs::read_dir(input).ok()?;
    let mut found = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && etcharion_dfm::d356::is_netlist(path))
        .collect::<Vec<_>>();
    found.sort();
    if found.len() == 1 { found.pop() } else { None }
}

/// Writes the file's nets into the pads the records land on.
pub(crate) fn import(board: &mut Board, found: &FoundNetlist) -> etcharion_dfm::NetlistReport {
    etcharion_dfm::apply_netlist(board, &found.netlist, &found.label)
}

/// Finds, reads and applies the netlist in one step.
///
/// `Ok(None)` means the folder holds no netlist and none was asked for.
pub(crate) fn load_for(
    board: &mut Board,
    input: &Path,
    explicit: Option<&Path>,
) -> Result<Option<etcharion_dfm::NetlistReport>, String> {
    Ok(find(input, explicit)?
        .as_ref()
        .map(|found| import(board, found)))
}

/// The file name, or a neutral phrase when the folder is private.
fn label(path: &Path) -> String {
    if private(path) {
        return "a private netlist".to_owned();
    }
    path.file_name().map_or_else(
        || "netlist".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Whether a path sits under a folder named in [`PRIVATE_ROOTS`].
///
/// Comparison is by path component, so a sibling that shares a prefix is not
/// covered. The check is the interface's courtesy, not a security boundary.
fn private(path: &Path) -> bool {
    let Some(value) = std::env::var_os(PRIVATE_ROOTS) else {
        return false;
    };
    let value = value.to_string_lossy();
    let canonical = path.canonicalize().ok();
    value
        .split([':', ';'])
        .filter(|root| !root.is_empty())
        .any(|root| {
            let root = Path::new(root);
            path.strip_prefix(root).is_ok()
                || canonical.as_deref().is_some_and(|canonical| {
                    root.canonicalize()
                        .is_ok_and(|root| canonical.strip_prefix(root).is_ok())
                })
        })
}
