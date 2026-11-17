//! What a fabrication folder holds, decided by what a file says.
//!
//! Exporters number their output: CAM350 writes `drl1`, `GRB_6` and `G1`, none
//! of which a table of extensions anticipates. A table is therefore the wrong
//! rule: the content is the format. A file is artwork when it opens as Gerber
//! or Excellon, whatever its name; only a file that reads as neither is left
//! out.
//!
//! The probe is a few hundred bytes, never the whole file, and it is checked
//! for a NUL byte or invalid UTF-8 before any signature is looked for, so a
//! binary board file or an image is skipped without being decoded.

use std::io::Read;
use std::path::Path;

/// Bytes read from the front of a file to decide what it is.
pub(crate) const PROBE: usize = 512;

/// What a source file turned out to be.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Artwork {
    /// Gerber artwork.
    Gerber,
    /// An Excellon drill or mill file.
    Drill,
}

/// Names that are not fabrication sources even when they contain ASCII text.
///
/// A PDF or an archive is a document, not artwork. Everything else is judged by
/// its content; a `.brd` that opens as Gerber is the board frame.
const NOT_ARTWORK: [&str; 11] = [
    "pdf", "png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "zip", "gz", "rar",
];

/// Classifies a file from its name and the first bytes of its content.
///
/// A strong Gerber signature wins first, so a real Gerber named `.nc` or
/// `.drl1` is never turned into a drill. An Excellon header is enough for the
/// rest; an unknown extension is not a reason to drop a readable source.
#[must_use]
pub(crate) fn classify(name: &str, head: &[u8]) -> Option<Artwork> {
    if not_artwork(name) {
        return None;
    }
    let text = text_of(head)?;
    let text = text.trim_start_matches('\u{feff}');
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(20)
        .collect();
    let first = *lines.first()?;

    // `G04` and `%FS` are the two openings a Gerber file is written with.
    if lines
        .iter()
        .any(|line| line.starts_with("G04") || line.starts_with("%FS"))
    {
        return Some(Artwork::Gerber);
    }
    if excellon_header(&lines) {
        return Some(Artwork::Drill);
    }
    if gerber_command(first) {
        return Some(Artwork::Gerber);
    }
    None
}

/// Classifies a path from a small probe, or `None` when it is not artwork.
pub(crate) fn probe(path: &Path) -> Option<Artwork> {
    let name = path.file_name()?.to_string_lossy();
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = [0u8; PROBE];
    let read = file.read(&mut head).ok()?;
    classify(&name, &head[..read])
}

/// Whether the name is a known non-artwork container.
fn not_artwork(name: &str) -> bool {
    name.rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .is_some_and(|extension| NOT_ARTWORK.contains(&extension.as_str()))
}

/// The probe as text, or `None` when it carries binary bytes.
///
/// A multi-byte character cut by the probe is truncated rather than rejected:
/// the cut is the probe's, not the file's.
fn text_of(head: &[u8]) -> Option<&str> {
    if head.contains(&0) {
        return None;
    }
    match std::str::from_utf8(head) {
        Ok(text) => Some(text),
        Err(error) if error.error_len().is_none() => {
            std::str::from_utf8(&head[..error.valid_up_to()]).ok()
        }
        Err(_) => None,
    }
}

/// Whether the leading lines carry an Excellon header.
fn excellon_header(lines: &[&str]) -> bool {
    lines.iter().any(|line| {
        let line = line.trim();
        line == "M48"
            || line.starts_with("M95")
            || line == "%"
            || line.starts_with("METRIC")
            || line.starts_with("INCH")
            || line.starts_with("FMAT,")
            || tool_definition(line)
    })
}

/// Whether a line defines a tool as `T01C0.3`, Excellon's own shape.
fn tool_definition(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('T') else {
        return false;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && rest[digits..].starts_with('C')
}

/// Whether the first non-blank line is a Gerber command.
///
/// A `%` parameter is one; a lone `%` is not, because that is Excellon's end of
/// header.
fn gerber_command(line: &str) -> bool {
    let command = line.trim();
    if command.len() > 1 && command.starts_with('%') {
        return true;
    }
    ["G01", "G02", "G03", "G36", "G37", "G54", "G75", "M02"]
        .iter()
        .any(|prefix| command.starts_with(prefix))
        || command
            .strip_prefix('D')
            .is_some_and(|rest| rest.bytes().take_while(u8::is_ascii_digit).count() > 0)
        || ((command.starts_with('X') || command.starts_with('Y'))
            && (command.contains("D01") || command.contains("D02") || command.contains("D03")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GERBER: &[u8] =
        b"G04 CAM350*\n%FSLAX44Y44*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nX0Y0D03*\nM02*\n";
    const DRILL: &[u8] = b"M48\nMETRIC\nT1C0.800\n%\nT1\nX10.0Y5.0\nM30\n";

    #[test]
    fn a_numbered_drill_suffix_is_read_as_excellon() {
        assert_eq!(classify("board.drl1", DRILL), Some(Artwork::Drill));
        assert_eq!(classify("board.drl9", DRILL), Some(Artwork::Drill));
        assert_eq!(classify("board.drl", DRILL), Some(Artwork::Drill));
    }

    #[test]
    fn a_gerber_keeps_its_content_whatever_the_name_says() {
        assert_eq!(classify("board.nc", GERBER), Some(Artwork::Gerber));
        assert_eq!(classify("board.drl1", GERBER), Some(Artwork::Gerber));
        assert_eq!(classify("board.GRB_6", GERBER), Some(Artwork::Gerber));
        assert_eq!(classify("board.brd", GERBER), Some(Artwork::Gerber));
    }

    #[test]
    fn an_extension_alone_is_not_artwork() {
        assert_eq!(classify("board.gbr", b""), None);
        assert_eq!(classify("board.drl1", b"not a fabrication file\n"), None);
    }

    #[test]
    fn a_text_file_needs_a_drill_header() {
        assert_eq!(classify("notes.txt", b"a report\n"), None);
        assert_eq!(classify("drill.txt", DRILL), Some(Artwork::Drill));
    }

    #[test]
    fn a_binary_or_document_file_is_skipped() {
        assert_eq!(classify("board.png", GERBER), None);
        assert_eq!(classify("board.pdf", b"%PDF-1.7\n"), None);
        assert_eq!(classify("board.gbr", b"\x7fELF\x00\x01"), None);
    }

    #[test]
    fn a_bare_gerber_command_still_opens_as_gerber() {
        assert_eq!(
            classify("numbered.123", b"D10*\nX1000000Y1000000D03*\nM02*\n"),
            Some(Artwork::Gerber)
        );
        assert_eq!(
            classify("numbered.123", b"%TF.FileFunction,Copper,L1,Top*%\n"),
            Some(Artwork::Gerber)
        );
    }
}
