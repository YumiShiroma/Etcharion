//! What a fabrication folder holds, decided by what a file says.
//!
//! Exporters number their output: CAM350 writes `drl1`, `GRB_6` and `G1`, none
//! of which a table of extensions anticipates. A table is therefore the wrong
//! rule: the content is the format. A file is artwork when it opens as Gerber
//! or Excellon, whatever its name; only a file that reads as neither is left
//! out.
//!
//! The probe is a few hundred bytes, never the whole file, and it is read as
//! **bytes**, never as text: every signature here is ASCII, so a CP1251,
//! CP1252, GBK or Latin-1 byte anywhere in the head — a Windows path in a
//! CAM350 `G04` comment, say — is opaque and can neither hide a signature nor
//! pass for one. Only a NUL byte rejects a file, because that is a binary
//! document and not artwork. A UTF-8 BOM is stepped over.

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
    if not_artwork(name) || head.contains(&0) {
        return None;
    }
    // A UTF-8 BOM is the only thing in front of a signature a reader may skip.
    let head = head.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(head);
    let lines = probe_lines(head);
    // Strong Gerber headers win over any Excellon marker. Loose commands
    // such as `G01` are not strong: a routed Excellon slot uses `G01` too,
    // so Excellon's header gets its say before those.
    if lines
        .iter()
        .any(|line| gerber_parameter(line) || gerber_percent(line) || d_command(line))
    {
        return Some(Artwork::Gerber);
    }
    if lines.iter().any(|line| excellon_line(line)) {
        return Some(Artwork::Drill);
    }
    if lines.iter().any(|line| gerber_command(line)) {
        return Some(Artwork::Gerber);
    }
    None
}

/// The format a known extension names, for a head the probe could not read.
///
/// The probe is a few hundred bytes, so a comment longer than that hides the
/// signature from it. The file's own name then gets the last word, and the parse
/// still has to produce objects before the layer is kept.
#[must_use]
pub(crate) fn by_extension(name: &str) -> Option<Artwork> {
    if etcharion_excellon::is_excellon(name) {
        return Some(Artwork::Drill);
    }
    etcharion_gerber::is_gerber(name).then_some(Artwork::Gerber)
}

/// Whether a path may be a source at all: its content says so, or its name.
///
/// The probe only sees a few hundred bytes, so a file whose signature sits past
/// them is still a source when its extension is one; the parse decides whether
/// it yields a layer.
#[must_use]
pub(crate) fn is_source(path: &Path) -> bool {
    if probe(path).is_some() {
        return true;
    }
    path.file_name()
        .and_then(|name| by_extension(&name.to_string_lossy()))
        .is_some()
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

/// The first non-blank lines of the probe, trimmed, as bytes.
///
/// The probe is a slice of a file, so its last line may be cut by the end; that
/// cut is the probe's, not the file's, and every signature sits at a line start.
fn probe_lines(head: &[u8]) -> Vec<&[u8]> {
    head.split(|&byte| byte == b'\n')
        .map(trim_ascii)
        .filter(|line| !line.is_empty())
        .take(20)
        .collect()
}

/// A line without its leading and trailing ASCII whitespace.
fn trim_ascii(mut line: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = line {
        if first.is_ascii_whitespace() {
            line = rest;
        } else {
            break;
        }
    }
    while let [rest @ .., last] = line {
        if last.is_ascii_whitespace() {
            line = rest;
        } else {
            break;
        }
    }
    line
}

/// Whether a line opens with a Gerber parameter.
fn gerber_parameter(line: &[u8]) -> bool {
    [
        b"G04".as_slice(),
        b"%FS",
        b"%MO",
        b"%ADD",
        b"%TF",
        b"%TA",
        b"%TO",
        b"%LN",
    ]
    .iter()
    .any(|prefix| line.starts_with(prefix))
}

/// Whether a line is a `%...%` Gerber parameter rather than Excellon's bare `%`.
fn gerber_percent(line: &[u8]) -> bool {
    line.len() > 1 && line[0] == b'%'
}

/// Whether a line is a Gerber command that opens a file on its own.
///
/// A loose `G01`/`D02` line is not a strong signature by itself: routed
/// Excellon milling uses `G01` under an Excellon header. Callers check this
/// after [`excellon_line`].
fn gerber_command(line: &[u8]) -> bool {
    if gerber_percent(line) {
        return true;
    }
    [
        b"G01".as_slice(),
        b"G02",
        b"G03",
        b"G36",
        b"G37",
        b"G54",
        b"G75",
        b"M02",
    ]
    .iter()
    .any(|prefix| line.starts_with(prefix))
        || d_command(line)
        || ((line.first() == Some(&b'X') || line.first() == Some(&b'Y'))
            && [b"D01".as_slice(), b"D02", b"D03"]
                .iter()
                .any(|needle| line.windows(3).any(|window| window == *needle)))
}

/// Whether a line is a `D`-code selection with at least one digit.
fn d_command(line: &[u8]) -> bool {
    line.strip_prefix(b"D")
        .is_some_and(|rest| rest.iter().take_while(|byte| byte.is_ascii_digit()).count() > 0)
}

/// Whether a line carries an Excellon header.
fn excellon_line(line: &[u8]) -> bool {
    line == b"M48"
        || line.starts_with(b"M95")
        || line == b"%"
        || line.starts_with(b"METRIC")
        || line.starts_with(b"INCH")
        || line.starts_with(b"FMAT,")
        || tool_definition(line)
}

/// Whether a line defines a tool as `T01C0.3`, Excellon's own shape.
fn tool_definition(line: &[u8]) -> bool {
    let Some(rest) = line.strip_prefix(b"T") else {
        return false;
    };
    let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
    digits > 0 && rest.get(digits) == Some(&b'C')
}

#[cfg(test)]
mod tests {
    use super::*;

    const GERBER: &[u8] =
        b"G04 CAM350*\n%FSLAX44Y44*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nX0Y0D03*\nM02*\n";
    const DRILL: &[u8] = b"M48\nMETRIC\nT1C0.800\n%\nT1\nX10.0Y5.0\nM30\n";
    /// A CAM350 Gerber whose `G04` database path carries a CP1251 byte (`0xF5`,
    /// the Cyrillic `х` inside a Windows path), then the header a Gerber opens
    /// with. The shape of a real file, none of its data.
    const LEGACY_GERBER: &[u8] =
        b"G04 Database: d:\\1\\name\xf53.cam *\n%FSLAX34Y34*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nX0Y0D03*\nM02*\n";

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
    fn a_legacy_byte_in_a_comment_does_not_hide_the_signature() {
        // The probe is read lossily: the `0xF5` in the database path becomes a
        // replacement character, and the ASCII `G04` and `%FS` around it still
        // decide the file.
        assert_eq!(
            classify("layer_1.gtl", LEGACY_GERBER),
            Some(Artwork::Gerber),
            "a CP1251 byte in a G04 comment hid a Gerber"
        );
        let drill = b"M48\nMETRIC\nT1C0.800\n%\n; tool \xf5\nT1\nX10.0Y5.0\nM30\n";
        assert_eq!(
            classify("layer_6.drl", drill),
            Some(Artwork::Drill),
            "a CP1251 byte in an Excellon comment hid a drill"
        );
    }

    /// A Gerber head whose `G04` comment carries `bytes` inside a Windows path.
    fn gerber_with(bytes: &[u8]) -> Vec<u8> {
        let mut head = b"G04 Database: d:\\1\\name".to_vec();
        head.extend_from_slice(bytes);
        head.extend_from_slice(
            b"3.cam *\n%FSLAX34Y34*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nX0Y0D03*\nM02*\n",
        );
        head
    }

    #[test]
    fn any_source_encoding_still_opens_as_gerber() {
        // CP1251 `х` in a path, CP1252 `é`, a GBK pair for `你`, and Latin-1
        // `©`: every one of them is opaque to the signature scan.
        for bytes in [&[0xF5][..], &[0xE9], &[0xC4, 0xE3], &[0xA9]] {
            let head = gerber_with(bytes);
            assert_eq!(
                classify("layer_1.gtl", &head),
                Some(Artwork::Gerber),
                "{bytes:02X?} hid the signature"
            );
            let parsed =
                etcharion_gerber::parse("layer_1.gtl", &head).expect("the parser reads it");
            assert_eq!(parsed.layer.len(), 1, "{bytes:02X?} cost the object too");
        }
    }

    #[test]
    fn a_bom_in_front_of_the_signature_is_stepped_over() {
        let mut head = vec![0xEF, 0xBB, 0xBF];
        head.extend_from_slice(&gerber_with(&[0xF5]));
        assert_eq!(classify("layer_1.gtl", &head), Some(Artwork::Gerber));
    }

    #[test]
    fn a_legacy_byte_in_a_layer_name_keeps_the_layer() {
        // `%LN` and `%TF` values are stored lossily, never rejected: a name with
        // replacement characters is cosmetic, the objects are not.
        let head = b"%LN Top \xf5 Copper*%\n%TF.FileFunction,Copper,L1,\xe9Top*%\n\
%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.0*%\nD10*\nX0Y0D03*\nM02*\n";
        let parsed = etcharion_gerber::parse("layer_1.gtl", head).expect("the parser reads it");
        assert_eq!(parsed.layer.len(), 1);
        assert!(
            parsed.layer.name.contains("Copper"),
            "the lossy name was dropped: {:?}",
            parsed.layer.name
        );
    }

    #[test]
    fn a_nul_byte_is_still_binary_whatever_the_signature() {
        assert_eq!(classify("layer_1.gtl", b"G04 CAM350*\n\x00"), None);
        assert_eq!(classify("board.gbr", b"%FSLAX34Y34*%\n\x00"), None);
        assert_eq!(classify("board.drl", b"M48\n\x00T1C0.8\n"), None);
    }

    #[test]
    fn a_binary_or_document_file_is_skipped() {
        assert_eq!(classify("board.png", GERBER), None);
        assert_eq!(classify("board.pdf", b"%PDF-1.7\n"), None);
        assert_eq!(classify("board.pdf", b"%PDF-1.7\n\xf5"), None);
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

    #[test]
    fn a_routed_excellon_with_g01_is_a_drill() {
        let routed =
            b"M48\nMETRIC,TZ\nT1C1.000\n%\nT1\nG00X10.0Y10.0\nM15\nG01X15.0Y10.0\nM16\nM30\n";
        assert_eq!(classify("drill.drl", routed), Some(Artwork::Drill));
    }
}
