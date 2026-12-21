//! Job text decoding and legacy code-page detection.

use std::path::Path;

/// Reads a job text file in whatever encoding the exporter wrote.
pub(crate) fn read_text(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|bytes| decode_text(&bytes))
}

/// Reads a job text file with the job's detected legacy code page, when any.
pub(crate) fn read_text_with(
    path: &Path,
    encoding: Option<&'static encoding_rs::Encoding>,
) -> Option<String> {
    std::fs::read(path)
        .ok()
        .map(|bytes| decode_with_hint(&bytes, encoding))
}

/// Detects one legacy code page from a text-rich file of the job.
///
/// Altium writes a CP1251 job, but a mostly ASCII `eda/data` or netlist with
/// one Cyrillic net name is too little evidence for per-file detection and
/// falls back to Windows-1252. The component file repeats the Russian
/// component properties, so its detected encoding is the job's.
pub(crate) fn job_encoding(step_root: &Path) -> Option<&'static encoding_rs::Encoding> {
    for relative in [
        "layers/comp_+_top/components",
        "layers/comp_+_bot/components",
        "eda/data",
    ] {
        let Ok(bytes) = std::fs::read(step_root.join(relative)) else {
            continue;
        };
        if bytes.iter().any(|&byte| byte >= 0x80) && std::str::from_utf8(&bytes).is_err() {
            return Some(detect_legacy_encoding(&bytes));
        }
    }
    None
}

/// The legacy code page `chardetng` picks for bytes that are not UTF-8.
fn detect_legacy_encoding(bytes: &[u8]) -> &'static encoding_rs::Encoding {
    let mut detector = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Allow);
    detector.feed(bytes, true);
    detector.guess(None, chardetng::Utf8Detection::Deny)
}

/// Decodes file bytes using the job hint for legacy files.
pub(crate) fn decode_with_hint(
    bytes: &[u8],
    hint: Option<&'static encoding_rs::Encoding>,
) -> String {
    if let Some(text) = decode_utf32(bytes) {
        return text;
    }
    if let Some((encoding, bom_len)) = encoding_rs::Encoding::for_bom(bytes) {
        let (text, _, _) = encoding.decode(&bytes[bom_len..]);
        return text.into_owned();
    }
    if let Some(encoding) = utf16_guess(bytes) {
        let (text, _, _) = encoding.decode(bytes);
        return text.into_owned();
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    if let Some(encoding) = hint {
        let (text, _, _) = encoding.decode(bytes);
        return text.into_owned();
    }
    let encoding = detect_legacy_encoding(bytes);
    let (text, _, _) = encoding.decode(bytes);
    text.into_owned()
}

/// Decodes file bytes using BOM, valid UTF-8, UTF-16 or encoding detection.
///
/// ODB++ is nominally UTF-8, but exporters write the local Windows, DOS,
/// ISO-8859, Macintosh or Asian code page. Invalid UTF-8 used to fail the whole
/// read silently and drop every component or net in the file. `chardetng` plus
/// `encoding_rs` cover the legacy encodings (Windows-1251/1252/1253 and the
/// rest, KOI8, IBM866, GBK/GB18030, Big5, EUC-JP, Shift_JIS, EUC-KR and
/// ISO-8859-*), and explicit BOM/heuristic paths cover UTF-8, UTF-16 and
/// UTF-32.
pub(crate) fn decode_text(bytes: &[u8]) -> String {
    decode_with_hint(bytes, None)
}

/// Decodes UTF-32 with a byte-order mark, a code page the WHATWG set omits.
fn decode_utf32(bytes: &[u8]) -> Option<String> {
    let (little, body) = if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE, 0x00, 0x00]) {
        (true, rest)
    } else {
        let rest = bytes.strip_prefix(&[0x00, 0x00, 0xFE, 0xFF])?;
        (false, rest)
    };
    let text = body
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| {
            let code = if little {
                u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
            } else {
                u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
            };
            char::from_u32(code).unwrap_or('\u{FFFD}')
        })
        .collect();
    Some(text)
}

/// Recognises BOM-less UTF-16 from the alternating zero bytes of its ASCII.
fn utf16_guess(bytes: &[u8]) -> Option<&'static encoding_rs::Encoding> {
    if bytes.len() < 4 || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let pairs = bytes.len() / 2;
    let even_zero = bytes.iter().step_by(2).filter(|&&byte| byte == 0).count();
    let odd_zero = bytes
        .iter()
        .skip(1)
        .step_by(2)
        .filter(|&&byte| byte == 0)
        .count();
    if odd_zero * 4 >= pairs * 3 && even_zero * 8 <= pairs {
        Some(encoding_rs::UTF_16LE)
    } else if even_zero * 4 >= pairs * 3 && odd_zero * 8 <= pairs {
        Some(encoding_rs::UTF_16BE)
    } else {
        None
    }
}
