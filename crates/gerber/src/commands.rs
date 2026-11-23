//! Reading the numbers an extended Gerber command carries.
//!
//! A command writes its parameters as `<letter><number>` pairs — `%OFA1.5B2*%`,
//! `%LR90*%`, `%SRX2Y3I5J4*%`. A distance may come with an explicit decimal
//! point or in the file's coordinate format, whichever the writer chose, so one
//! reader decides for all of them.

use crate::parser::Format;

pub(crate) fn parse_coord(
    raw: &[u8],
    integer_digits: u32,
    decimal_digits: u32,
    trailing: bool,
    scale: i64,
) -> Option<i64> {
    if raw.is_empty() || raw == b"-" {
        return None;
    }
    let negative = raw[0] == b'-';
    let digits = if negative { &raw[1..] } else { raw };
    let mut value: i128 = 0;
    for &digit in digits {
        if !digit.is_ascii_digit() {
            return None;
        }
        value = value
            .checked_mul(10)?
            .checked_add(i128::from(digit - b'0'))?;
    }
    if negative {
        value = -value;
    }
    if trailing {
        let width = (integer_digits + decimal_digits) as usize;
        let missing = width.saturating_sub(digits.len());
        value = value.checked_mul(10i128.checked_pow(missing as u32)?)?;
    }
    let denominator = 10i128.checked_pow(decimal_digits)?;
    let numerator = value.checked_mul(i128::from(scale))?;
    let rounded = if numerator >= 0 {
        (numerator + denominator / 2) / denominator
    } else {
        (numerator - denominator / 2) / denominator
    };
    i64::try_from(rounded).ok()
}

/// A plain decimal after `letter` in an extended command.
pub(crate) fn number(body: &[u8], letter: u8) -> Option<f64> {
    let start = body.iter().position(|byte| *byte == letter)? + 1;
    let rest = &body[start..];
    let end = rest
        .iter()
        .position(|byte| byte.is_ascii_alphabetic())
        .unwrap_or(rest.len());
    std::str::from_utf8(&rest[..end]).ok()?.trim().parse().ok()
}

/// A whole number after `letter` in an extended command.
pub(crate) fn integer(body: &[u8], letter: u8) -> Option<u32> {
    let start = body.iter().position(|byte| *byte == letter)? + 1;
    let rest = &body[start..];
    let end = rest
        .iter()
        .position(|byte| byte.is_ascii_alphabetic())
        .unwrap_or(rest.len());
    std::str::from_utf8(&rest[..end]).ok()?.trim().parse().ok()
}

/// A distance after `letter`, with an explicit decimal point or in the
/// file's coordinate format, whichever the writer used.
pub(crate) fn measure(body: &[u8], letter: u8, format: Format, scale: i64) -> Option<i64> {
    let start = body.iter().position(|byte| *byte == letter)? + 1;
    let rest = &body[start..];
    let end = rest
        .iter()
        .position(|byte| byte.is_ascii_alphabetic())
        .unwrap_or(rest.len());
    let raw = &rest[..end];
    if raw.contains(&b'.') {
        let value = std::str::from_utf8(raw).ok()?.trim().parse::<f64>().ok()?;
        let scaled = value * scale as f64;
        if !scaled.is_finite() || scaled < i64::MIN as f64 || scaled > i64::MAX as f64 {
            return None;
        }
        return Some(scaled.round() as i64);
    }
    parse_coord(raw, format.x_int, format.x_dec, format.trailing, scale)
}
