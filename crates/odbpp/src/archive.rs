//! Reading a job from a directory, a ZIP or a gzipped tar.
//!
//! ODB++ ships as a directory tree, as a ZIP job or as a `.tgz`; the extension
//! is not enough, because the same job arrives named `.tgz` in both archive
//! forms. The archive is unpacked to a temporary tree, read by [`read_job`], and
//! removed: the board is the only thing the caller keeps.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::{OdbError, Parsed};

/// Reads a job directory or a ZIP of one.
///
/// # Errors
///
/// Returns [`OdbError`] when the job cannot be read, has no matrix, or a layer it
/// names has no features file.
pub fn read(path: &Path) -> Result<Parsed, OdbError> {
    if path.is_dir() {
        return read_job(path);
    }

    // A ZIP job is unpacked, read, and removed: the board is the only thing the
    // caller keeps, so the temporary tree has no reason to survive.
    let temporary = std::env::temp_dir().join(format!(
        "etcharion-odb-{}-{}",
        std::process::id(),
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("job")
    ));
    let _ = std::fs::remove_dir_all(&temporary);
    std::fs::create_dir_all(&temporary).map_err(|source| OdbError::Io {
        path: temporary.display().to_string(),
        source,
    })?;

    let mut file = std::fs::File::open(path).map_err(|source| OdbError::Io {
        path: path.display().to_string(),
        source,
    })?;
    // ODB++ ships zipped or as a gzipped tarball; the extension is not enough,
    // because both arrive named `.tgz` in the wild. The magic is read from the
    // same handle and the offset is rewound: a cloned handle would share the
    // offset and leave the decoder two bytes into the stream.
    let mut magic = [0u8; 2];
    file.read_exact(&mut magic)
        .map_err(|error| OdbError::Archive(error.to_string()))?;
    file.seek(SeekFrom::Start(0))
        .map_err(|error| OdbError::Archive(error.to_string()))?;
    if magic == [0x1f, 0x8b] {
        extract_tar_gz(file, &temporary)?;
    } else {
        let mut archive =
            zip::ZipArchive::new(file).map_err(|error| OdbError::Archive(error.to_string()))?;
        archive
            .extract(&temporary)
            .map_err(|error| OdbError::Archive(error.to_string()))?;
    }

    let result = read_job(&temporary);
    let _ = std::fs::remove_dir_all(&temporary);
    result
}

/// Unpacks a gzipped tar job, refusing entries that would leave the directory.
fn extract_tar_gz(file: std::fs::File, target: &std::path::Path) -> Result<(), OdbError> {
    let decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|error| OdbError::Archive(error.to_string()))?;
    for entry in entries {
        let mut entry = entry.map_err(|error| OdbError::Archive(error.to_string()))?;
        entry
            .unpack_in(target)
            .map_err(|error| OdbError::Archive(error.to_string()))?;
    }
    Ok(())
}

/// Reports whether a path looks like an ODB++ job.
#[must_use]
pub fn is_job(path: &Path) -> bool {
    if path.is_dir() {
        return find_matrix(path).is_some();
    }
    let lower = path.to_string_lossy().to_ascii_lowercase();
    lower.ends_with(".zip") || lower.ends_with(".tgz")
}

pub(crate) fn find_matrix(root: &Path) -> Option<PathBuf> {
    let direct = root.join("matrix").join("matrix");
    if direct.is_file() {
        return Some(direct);
    }
    // Archives often wrap the job in a single directory.
    for entry in std::fs::read_dir(root).ok()? {
        let entry = entry.ok()?;
        let nested = entry.path().join("matrix").join("matrix");
        if nested.is_file() {
            return Some(nested);
        }
    }
    None
}

fn read_job(root: &Path) -> Result<Parsed, OdbError> {
    crate::read_job(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Board, Layer, LayerKind, LayerSide, Nm, Point};

    #[test]
    fn a_gzipped_tar_job_reads_like_a_directory() {
        use flate2::Compression;
        use flate2::write::GzEncoder;

        let root = std::env::temp_dir().join(format!("etcharion-odb-tgz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let job = root.join("job");
        let mut board = Board::new();
        let mut layer = Layer::new("top", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(
            10,
            etcharion_model::Aperture {
                code: 10,
                shape: etcharion_model::ApertureShape::Circle {
                    diameter: Nm::new(500_000),
                },
            },
        );
        layer.add_object(
            etcharion_model::ObjectKind::Trace,
            10,
            Nm::new(200_000),
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(1_000_000), Nm::new(0)),
            ],
            &[],
        );
        board.push(layer);
        etcharion_odbpp_write(&board, &job);

        let direct = read(&job).unwrap();
        assert_eq!(direct.board.layers.len(), 1, "the directory job itself");

        let archive = root.join("job.tgz");
        let file = std::fs::File::create(&archive).unwrap();
        let encoder = GzEncoder::new(file, Compression::default());
        let mut tar = tar::Builder::new(encoder);
        tar.append_dir_all("job", &job).unwrap();
        tar.finish().unwrap();
        let encoder = tar.into_inner().unwrap();
        encoder.finish().unwrap();

        let parsed = read(&archive).unwrap();
        assert_eq!(parsed.board.layers.len(), 1);
        assert_eq!(parsed.board.layers[0].ty, etcharion_model::LayerType::Top);
        assert_eq!(parsed.board.layers[0].objects.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The writer lives in the crate root; the test only needs the directory.
    fn etcharion_odbpp_write(board: &Board, root: &Path) {
        crate::write(board, root).unwrap();
    }
}
