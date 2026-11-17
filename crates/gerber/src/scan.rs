//! Byte scanning and unit rounding for the parser.
//!
//! These helpers read numbers and separators out of a command without
//! allocating, and turn a millimetre measurement into nanometres. They live
//! apart from [`crate::parser`] so that the parser module stays about grammar
//! and state, and so that each file keeps a readable size.

use etcharion_model::Nm;

use crate::parser::NM_PER_MM;

/// Rounds to the nearest integer, halves away from zero.
fn round_half_away(value: f64) -> i64 {
    if value >= 0.0 {
        (value + 0.5) as i64
    } else {
        (value - 0.5) as i64
    }
}

/// Rounds a millimetre measurement to nanometres.
pub(crate) fn round_mm(x_mm: f64) -> i64 {
    round_half_away(x_mm * NM_PER_MM as f64)
}

/// Whether `haystack` contains `needle`.
pub(crate) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// Reads a run of ASCII digits as an unsigned integer.
pub(crate) fn read_uint(bytes: &[u8], index: &mut usize) -> Option<u32> {
    let start = *index;
    while *index < bytes.len() && bytes[*index].is_ascii_digit() {
        *index += 1;
    }
    if *index == start {
        return None;
    }
    std::str::from_utf8(&bytes[start..*index])
        .ok()?
        .parse()
        .ok()
}

/// Reads an optionally negative run of ASCII digits as a byte slice.
pub(crate) fn read_number_slice<'a>(bytes: &'a [u8], index: &mut usize) -> &'a [u8] {
    let start = *index;
    if *index < bytes.len() && bytes[*index] == b'-' {
        *index += 1;
    }
    while *index < bytes.len() && bytes[*index].is_ascii_digit() {
        *index += 1;
    }
    &bytes[start..*index]
}

/// Reads the integer and decimal digit counts of a format field.
pub(crate) fn read_format_digits(bytes: &[u8], mut index: usize) -> (u32, u32, usize) {
    // A format field is exactly two digits: integer places and decimal places,
    // each 0..=9. Reading the whole run as a decimal count turned `Y46500000`
    // into ten-to-the-six-million and panicked on overflow. Extra digits are
    // ignored; the end of the field is the first two digits.
    let start = index;
    let mut digits = 0;
    while index < bytes.len() && bytes[index].is_ascii_digit() && digits < 2 {
        index += 1;
        digits += 1;
    }
    if digits == 0 {
        return (4, 6, index);
    }
    let integer = u32::from(bytes[start] - b'0');
    let decimal = if digits > 1 {
        u32::from(bytes[start + 1] - b'0')
    } else {
        0
    };
    (integer, decimal, index)
}

/// Splits an aperture parameter list on `X` and `,`.
pub(crate) fn split_params(bytes: &[u8]) -> Vec<&[u8]> {
    bytes
        .split(|&byte| byte == b'X' || byte == b',')
        .filter(|part| !part.is_empty())
        .collect()
}

/// Parses one parameter field as a float.
pub(crate) fn parse_f64(raw: &[u8]) -> Option<f64> {
    std::str::from_utf8(raw).ok()?.trim().parse().ok()
}

/// Reads field `index` of an aperture parameter list as a scaled length.
pub(crate) fn length(fields: &[&[u8]], index: usize, scale: i64) -> Nm {
    let value = fields
        .get(index)
        .and_then(|field| parse_f64(field))
        .unwrap_or(0.0);
    Nm::new(round_half_away(value * scale as f64))
}
