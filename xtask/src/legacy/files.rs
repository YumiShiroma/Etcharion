//! Comparing one exported file with its committed copy.

use std::path::Path;
use std::process::Command;

/// What happened to one exported file.
pub(super) enum Verdict {
    /// The bytes are the same.
    Same,
    /// The bytes differ but the artwork does not.
    SameShape,
    /// The file is missing, unreadable or draws something else.
    Differs,
}

/// Compares one exported file with its expectation.
///
/// An arc is written as `G02`/`G03` here and as chords by the reference
/// (ADR 0011), so a file that draws one is compared by the shape it draws.
pub(super) fn compare_file(
    app: &Path,
    expected: &Path,
    candidate: &Path,
    name: &str,
    file_name: &std::ffi::OsStr,
) -> Verdict {
    let (Ok(left), Ok(right)) = (std::fs::read(expected), std::fs::read(candidate)) else {
        match std::fs::read(candidate) {
            Ok(_) => println!("{name}: cannot read expected {}", expected.display()),
            Err(_) => println!("{name}: {} is missing", file_name.to_string_lossy()),
        }
        return Verdict::Differs;
    };
    if left == right || without_generator_version(&left) == without_generator_version(&right) {
        return Verdict::Same;
    }
    if has_arc(&left) || has_arc(&right) {
        match same_artwork(app, expected, candidate) {
            Ok(true) => return Verdict::SameShape,
            Ok(false) => {
                println!(
                    "{name}: {} draws another shape",
                    file_name.to_string_lossy()
                );
                return Verdict::Differs;
            }
            Err(message) => {
                println!("{name}: {message}");
                return Verdict::Differs;
            }
        }
    }
    let at = left
        .iter()
        .zip(right.iter())
        .position(|(first, second)| first != second)
        .unwrap_or_else(|| left.len().min(right.len()));
    println!(
        "{name}: {} differs at byte {at} ({} vs {} bytes)",
        file_name.to_string_lossy(),
        left.len(),
        right.len()
    );
    Verdict::Differs
}

/// Drops the Etcharion version from the `TF.GenerationSoftware` attribute.
///
/// A release moves the version string in every exported Gerber; the frozen
/// corpus keeps the version of the build that produced it. The attribute names
/// the generator and draws nothing, so two files that differ only in that token
/// are the same artwork.
fn without_generator_version(bytes: &[u8]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return bytes.to_vec();
    };
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        let ending = &line[trimmed.len()..];
        if let Some(rest) = trimmed.strip_prefix("%TF.GenerationSoftware,Etcharion,")
            && rest.ends_with("*%")
        {
            out.push_str("%TF.GenerationSoftware,Etcharion,*%");
            out.push_str(ending);
            continue;
        }
        out.push_str(line);
    }
    out.into_bytes()
}

/// Whether a Gerber file draws a circular interpolation.
fn has_arc(bytes: &[u8]) -> bool {
    bytes
        .windows(4)
        .any(|window| window == b"G02*" || window == b"G03*")
}

/// Asks the application whether two artwork files draw the same shape.
fn same_artwork(app: &Path, left: &Path, right: &Path) -> Result<bool, String> {
    let output = Command::new(app)
        .arg("compare-artwork")
        .arg(left)
        .arg(right)
        .output()
        .map_err(|error| format!("legacy: cannot run compare-artwork: {error}"))?;
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "legacy: compare-artwork printed no verdict".to_owned())?;
    Ok(value["equal"].as_bool().unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_generator_version_is_not_an_artwork_difference() {
        let old = b"%TF.GenerationSoftware,Etcharion,0.0.1*%\n%FSLAX46Y46*%\n";
        let new = b"%TF.GenerationSoftware,Etcharion,0.1.1-2512*%\n%FSLAX46Y46*%\n";
        assert_eq!(
            without_generator_version(old),
            without_generator_version(new)
        );
        let moved = b"%TF.GenerationSoftware,Etcharion,0.0.1*%\n%FSLAX46Y46*%\nG01*\n";
        assert_ne!(
            without_generator_version(new),
            without_generator_version(moved)
        );
    }
}
