//! Reading a job from a directory, a ZIP or a gzipped tar.
//!
//! ODB++ ships as a directory tree, as a ZIP job or as a `.tgz`; the extension
//! is not enough, because the same job arrives named `.tgz` in both archive
//! forms. The archive is unpacked to a temporary tree, read by [`read_job`], and
//! removed: the board is the only thing the caller keeps.
//!
//! Every archive is untrusted. Names are checked component by component before
//! anything is created, a symlink or link entry is refused, and a duplicate
//! name resolves as "last wins": the later entry replaces the earlier one.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{OdbError, Parsed};

/// Serial that keeps two extractions in one process apart.
static TEMPORARY_SERIAL: AtomicU64 = AtomicU64::new(0);

/// A temporary extraction root no other process can predict or pre-create.
///
/// The old name was `etcharion-odb-<pid>-<file>`; a local user could plant a
/// symlink or a directory there and redirect the extraction. The root now carries
/// a clock component and a process-local serial, and the caller removes it before
/// creating it.
fn temporary_root() -> PathBuf {
    let serial = TEMPORARY_SERIAL.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    std::env::temp_dir().join(format!(
        "etcharion-odb-{}-{nanos}-{serial}",
        std::process::id()
    ))
}

/// Largest number of entries a job archive may hold.
///
/// A large ODB++ job is a few hundred members: one features file, one attrlist
/// and one component list per step and layer. 4 096 leaves room for an array
/// of several hundred panels and still refuses an archive whose only purpose is
/// to make the extractor loop.
const MAX_ENTRIES: usize = 4_096;

/// Largest uncompressed member, in bytes.
///
/// A 256 MiB features file is already far beyond the largest board this program
/// has seen. The cap is per entry, so one hostile member cannot fill the disk
/// while the others stay small.
const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

/// Largest uncompressed total, in bytes, for one archive.
///
/// One gigabyte covers a job with every layer at the per-entry cap several
/// times over, while a zip bomb stops long before the disk does.
const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

/// Largest decompression ratio, uncompressed over compressed, for one entry.
///
/// Gerber and ODB++ text compresses at roughly ten to thirty times; real
/// archives do not approach 200:1, while a bomb of zeros inflates thousands of
/// times.
const MAX_RATIO: u64 = 200;

/// Reads a job directory or a ZIP of one.
///
/// # Errors
///
/// Returns [`OdbError`] when the job cannot be read, has no matrix, or a layer it
/// names has no features file.
pub fn read(path: &Path) -> Result<Parsed, OdbError> {
    if path.is_dir() {
        if find_matrix(path).is_none()
            && let Some(archive) = wrapped_archive(path)
        {
            return read(&archive);
        }
        return read_job(path);
    }

    // A ZIP job is unpacked, read, and removed: the board is the only thing the
    // caller keeps, so the temporary tree has no reason to survive.
    let temporary = temporary_root();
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
    let extraction = if magic == [0x1f, 0x8b] {
        extract_tar_gz(file, &temporary)
    } else {
        extract_zip(file, &temporary)
    };

    let result = match extraction {
        Ok(()) => read_job(&temporary),
        Err(error) => Err(error),
    };
    let _ = std::fs::remove_dir_all(&temporary);
    result
}

/// Turns an entry name into a path relative to the extraction directory.
///
/// The check is component-wise and treats both `/` and `\` as separators, so a
/// name written for Windows cannot carry a `..` past a Unix check. A parent
/// component, a root, a drive letter, a colon, an empty name and a NUL are
/// refused; the result is rebuilt from the accepted components, so it cannot
/// contain `..`.
fn relative_path(name: &str) -> Result<PathBuf, &'static str> {
    if name.is_empty() || name.contains('\0') {
        return Err("an empty or NUL-containing name");
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return Err("an absolute path");
    }
    let mut path = PathBuf::new();
    for part in name.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err("a parent-directory component");
        }
        if part.contains(':') {
            return Err("a colon (drive letter or alternate stream)");
        }
        path.push(part);
    }
    if path.as_os_str().is_empty() {
        return Err("an empty name");
    }
    Ok(path)
}

/// The error for one refused entry, naming the entry and the rule.
fn refused(name: &str, why: &str) -> OdbError {
    OdbError::Archive(format!("entry `{name}` refused: {why}"))
}

/// The error for an archive over the entry-count cap.
fn too_many(entries: usize) -> OdbError {
    OdbError::Archive(format!(
        "the archive holds {entries} entries; the limit is {MAX_ENTRIES}"
    ))
}

/// Whether `uncompressed` bytes from `compressed` bytes exceed [`MAX_RATIO`].
fn ratio_exceeded(uncompressed: u64, compressed: u64) -> bool {
    uncompressed > 0 && uncompressed > compressed.max(1).saturating_mul(MAX_RATIO)
}

/// Checks the sizes an entry declares before any byte is written.
fn check_size(name: &str, declared: u64, compressed: u64, total: u64) -> Result<(), OdbError> {
    if declared > MAX_ENTRY_BYTES {
        return Err(refused(
            name,
            &format!("uncompressed size {declared} exceeds the {MAX_ENTRY_BYTES}-byte entry limit"),
        ));
    }
    if total.saturating_add(declared) > MAX_TOTAL_BYTES {
        return Err(refused(
            name,
            &format!("the archive would exceed the {MAX_TOTAL_BYTES}-byte total limit"),
        ));
    }
    if ratio_exceeded(declared, compressed) {
        return Err(refused(
            name,
            &format!(
                "decompresses {declared} bytes from {compressed}; the {MAX_RATIO}x ratio limit is exceeded"
            ),
        ));
    }
    Ok(())
}

/// Copies one entry into `path`, bounded by its declared size and the totals.
fn write_member<R: Read>(
    name: &str,
    entry: &mut R,
    path: &Path,
    declared: u64,
    compressed: Option<u64>,
    total: &mut u64,
) -> Result<(), OdbError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| OdbError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    let mut file = std::fs::File::create(path).map_err(|source| OdbError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let remaining = MAX_TOTAL_BYTES.saturating_sub(*total);
    let limit = declared.min(MAX_ENTRY_BYTES).min(remaining);
    let written =
        std::io::copy(&mut entry.take(limit.saturating_add(1)), &mut file).map_err(|source| {
            OdbError::Io {
                path: path.display().to_string(),
                source,
            }
        })?;
    if written > limit {
        let _ = std::fs::remove_file(path);
        let why = if written > MAX_ENTRY_BYTES {
            format!("exceeds the {MAX_ENTRY_BYTES}-byte entry limit")
        } else if written > remaining {
            format!("exceeds the {MAX_TOTAL_BYTES}-byte total limit")
        } else {
            format!("inflates past its declared {declared} bytes")
        };
        return Err(refused(name, &why));
    }
    if compressed.is_some_and(|compressed| ratio_exceeded(written, compressed)) {
        let _ = std::fs::remove_file(path);
        return Err(refused(
            name,
            &format!("the {MAX_RATIO}x ratio limit is exceeded"),
        ));
    }
    *total += written;
    Ok(())
}

/// Unpacks a ZIP job, refusing entries that would leave the directory.
fn extract_zip<R: Read + Seek>(file: R, target: &Path) -> Result<(), OdbError> {
    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| OdbError::Archive(error.to_string()))?;
    if archive.len() > MAX_ENTRIES {
        return Err(too_many(archive.len()));
    }
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| OdbError::Archive(error.to_string()))?;
        let name = entry
            .name()
            .map_err(|error| OdbError::Archive(error.to_string()))?
            .to_string();
        if entry.is_symlink() {
            return Err(refused(&name, "a symlink entry"));
        }
        let relative = relative_path(&name).map_err(|why| refused(&name, why))?;
        let declared = entry.size();
        let compressed = entry.compressed_size();
        check_size(&name, declared, compressed, total)?;
        let path = target.join(&relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&path).map_err(|source| OdbError::Io {
                path: path.display().to_string(),
                source,
            })?;
            continue;
        }
        write_member(
            &name,
            &mut entry,
            &path,
            declared,
            Some(compressed),
            &mut total,
        )?;
    }
    Ok(())
}

/// Unpacks a gzipped tar job, refusing entries that would leave the directory.
fn extract_tar_gz(file: std::fs::File, target: &Path) -> Result<(), OdbError> {
    let compressed = file
        .metadata()
        .map_err(|source| OdbError::Io {
            path: "the job archive".to_owned(),
            source,
        })?
        .len();
    let decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|error| OdbError::Archive(error.to_string()))?;
    let mut total = 0u64;
    for (index, entry) in entries.enumerate() {
        if index >= MAX_ENTRIES {
            return Err(too_many(index + 1));
        }
        let mut entry = entry.map_err(|error| OdbError::Archive(error.to_string()))?;
        let name = entry
            .path()
            .map_err(|error| OdbError::Archive(error.to_string()))?
            .to_string_lossy()
            .into_owned();
        let kind = entry.header().entry_type();
        if kind.is_symlink() || kind.is_hard_link() {
            return Err(refused(&name, "a symlink or hard link"));
        }
        if !kind.is_file() && !kind.is_dir() {
            return Err(refused(&name, "a special file"));
        }
        let relative = relative_path(&name).map_err(|why| refused(&name, why))?;
        let declared = entry.size();
        if declared > MAX_ENTRY_BYTES {
            return Err(refused(
                &name,
                &format!(
                    "uncompressed size {declared} exceeds the {MAX_ENTRY_BYTES}-byte entry limit"
                ),
            ));
        }
        if total.saturating_add(declared) > MAX_TOTAL_BYTES {
            return Err(refused(
                &name,
                &format!("the archive would exceed the {MAX_TOTAL_BYTES}-byte total limit"),
            ));
        }
        if total.saturating_add(declared) > compressed.max(1).saturating_mul(MAX_RATIO) {
            return Err(refused(
                &name,
                &format!("the archive inflates past the {MAX_RATIO}x ratio limit"),
            ));
        }
        let path = target.join(&relative);
        if kind.is_dir() {
            std::fs::create_dir_all(&path).map_err(|source| OdbError::Io {
                path: path.display().to_string(),
                source,
            })?;
            continue;
        }
        write_member(&name, &mut entry, &path, declared, None, &mut total)?;
    }
    if ratio_exceeded(total, compressed) {
        return Err(OdbError::Archive(format!(
            "the archive inflates past the {MAX_RATIO}x ratio limit"
        )));
    }
    Ok(())
}

/// Reports whether a path looks like an ODB++ job.
#[must_use]
pub fn is_job(path: &Path) -> bool {
    if path.is_dir() {
        return find_matrix(path).is_some() || wrapped_archive(path).is_some();
    }
    let lower = path.to_string_lossy().to_ascii_lowercase();
    lower.ends_with(".zip") || lower.ends_with(".tgz")
}

/// One archive inside a folder that wraps it, as unpacked downloads do.
fn wrapped_archive(dir: &Path) -> Option<PathBuf> {
    let mut entries = std::fs::read_dir(dir).ok()?;
    let entry = entries.next()?.ok()?;
    if entries.next().is_some() {
        return None;
    }
    let path = entry.path();
    if !path.is_file() {
        return None;
    }
    let lower = path.to_string_lossy().to_ascii_lowercase();
    (lower.ends_with(".zip") || lower.ends_with(".tgz")).then_some(path)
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
    use std::io::Cursor;

    fn scratch(_label: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("dest")).unwrap();
        dir
    }

    pub(super) fn zip_bytes(entries: &[(&str, &[u8], u32)]) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            for (name, data, attributes) in entries {
                let mut options = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated);
                if *attributes != 0 {
                    options = options.external_attributes(*attributes);
                }
                writer.start_file(*name, options).unwrap();
                std::io::Write::write_all(&mut writer, data).unwrap();
            }
            writer.finish().unwrap();
        }
        cursor.into_inner()
    }

    #[test]
    fn a_parent_component_is_refused_outside_and_inside() {
        for name in ["../escape.txt", "..\\escape.txt"] {
            let root = scratch("parent");
            let bytes = zip_bytes(&[(name, b"owned", 0)]);
            let error = extract_zip(Cursor::new(bytes), &root.path().join("dest")).unwrap_err();
            assert!(error.to_string().contains(name), "{error}");
            assert!(!root.path().join("escape.txt").exists());
            assert!(!root.path().join("dest").join("escape.txt").exists());
        }
    }

    #[test]
    fn an_absolute_path_or_drive_letter_is_refused() {
        for name in ["/etc/etcharion-escape", "C:\\etcharion-escape"] {
            let root = scratch("absolute");
            let bytes = zip_bytes(&[(name, b"owned", 0)]);
            let error = extract_zip(Cursor::new(bytes), &root.path().join("dest")).unwrap_err();
            assert!(error.to_string().contains(name), "{error}");
            assert!(!root.path().join("dest").join("etc").exists());
            assert!(!root.path().join("dest").join("etcharion-escape").exists());
        }
    }

    #[test]
    fn ten_thousand_entries_hit_the_count_cap() {
        let root = scratch("count");
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            for index in 0..10_000 {
                writer
                    .start_file(
                        format!("f{index}"),
                        zip::write::SimpleFileOptions::default(),
                    )
                    .unwrap();
                std::io::Write::write_all(&mut writer, b"x").unwrap();
            }
            writer.finish().unwrap();
        }
        let error = extract_zip(cursor, &root.path().join("dest")).unwrap_err();
        assert!(error.to_string().contains("limit is 4096"), "{error}");
    }

    #[test]
    fn an_entry_that_inflates_a_thousandfold_hits_the_ratio_cap() {
        let root = scratch("ratio");
        let zeros = vec![0u8; 1024 * 1024];
        let bytes = zip_bytes(&[("bomb.bin", &zeros, 0)]);
        let error = extract_zip(Cursor::new(bytes), &root.path().join("dest")).unwrap_err();
        assert!(error.to_string().contains("ratio"), "{error}");
        assert!(!root.path().join("dest").join("bomb.bin").exists());
    }

    #[test]
    fn a_symlink_entry_is_refused() {
        let root = scratch("symlink");
        // The upper 16 bits of the external attributes are the Unix mode.
        let bytes = zip_bytes(&[("link", b"../../outside", 0o120777 << 16)]);
        let error = extract_zip(Cursor::new(bytes), &root.path().join("dest")).unwrap_err();
        assert!(error.to_string().contains("symlink"), "{error}");
        assert!(!root.path().join("dest").join("link").exists());
    }

    #[test]
    fn a_duplicate_name_keeps_the_last_entry() {
        let root = scratch("duplicate");
        // `ZipWriter` refuses to write two entries of one name, so the archive
        // is assembled by hand: a hostile producer is not so careful.
        let bytes = stored_zip(&[("same.txt", b"first", 0), ("same.txt", b"second", 0)]);
        extract_zip(Cursor::new(bytes), &root.path().join("dest")).unwrap();
        assert_eq!(
            std::fs::read(root.path().join("dest").join("same.txt")).unwrap(),
            b"second"
        );
    }

    /// A stored-only ZIP that may carry duplicate names.
    fn stored_zip(entries: &[(&str, &[u8], u32)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data, attributes) in entries {
            let offset = out.len() as u32;
            let crc = crc32(data);
            let size = data.len() as u32;
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(data);

            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&0x0314u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&attributes.to_le_bytes());
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let central_offset = out.len() as u32;
        out.extend_from_slice(&central);
        let count = entries.len() as u16;
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&central_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xedb8_8320 & mask);
            }
        }
        !crc
    }
}

#[cfg(test)]
mod tar_tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;

    fn gz_tar(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let encoder = GzEncoder::new(Vec::new(), Compression::default());
        let mut builder = tar::Builder::new(encoder);
        for (name, data) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_path(name).unwrap();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append(&header, *data).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    fn gz_tar_symlink(name: &str, target: &str) -> Vec<u8> {
        let encoder = GzEncoder::new(Vec::new(), Compression::default());
        let mut builder = tar::Builder::new(encoder);
        let mut header = tar::Header::new_gnu();
        header.set_path(name).unwrap();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_link_name(target).unwrap();
        header.set_size(0);
        header.set_mode(0o777);
        header.set_cksum();
        builder.append(&header, &[][..]).unwrap();
        builder.into_inner().unwrap().finish().unwrap()
    }

    const JOB_TGZ: &[(&str, &[u8])] = &[
        (
            "matrix/matrix",
            b"STEP {\n    NAME=PCB\n}\n\nLAYER {\n    CONTEXT=BOARD\n    TYPE=SIGNAL\n    NAME=F.CU\n    POLARITY=POSITIVE\n}\n",
        ),
        (
            "steps/pcb/layers/f.cu/features",
            b"UNITS=MM\n$0 r1000.0\nP 1.0 1.0 0 P 0 0\nP 4.0 1.0 0 P 0 0\nL 1.0 1.0 4.0 1.0 0 P 0\n",
        ),
    ];

    #[test]
    fn a_folder_wrapping_one_archive_reads_as_the_job() {
        let dir = tempfile::tempdir().unwrap();
        let wrapper = dir.path().join("odb_inch");
        std::fs::create_dir_all(&wrapper).unwrap();
        let entries = JOB_TGZ
            .iter()
            .map(|(name, data)| (*name, *data, 0))
            .collect::<Vec<_>>();
        let archive = wrapper.join("job.zip");
        std::fs::write(&archive, super::tests::zip_bytes(&entries)).unwrap();
        assert!(is_job(&wrapper));
        let parsed = read(&wrapper).expect("the wrapped archive reads");
        assert_eq!(parsed.stats.pads, 2);
        assert_eq!(parsed.stats.lines, 1);
    }

    #[test]
    fn a_gzipped_tar_job_reads_by_magic_not_extension() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("job.tgz");
        std::fs::write(&path, gz_tar(JOB_TGZ)).unwrap();
        let parsed = read(&path).expect("the .tgz job reads");
        assert_eq!(parsed.stats.layers, 1);
        assert_eq!(parsed.stats.pads, 2);
        assert_eq!(parsed.stats.lines, 1);
    }

    #[test]
    fn a_zip_job_named_tgz_reads_as_a_zip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("job.tgz");
        let entries = JOB_TGZ
            .iter()
            .map(|(name, data)| (*name, *data, 0))
            .collect::<Vec<_>>();
        let bytes = super::tests::zip_bytes(&entries);
        std::fs::write(&path, bytes).unwrap();
        let parsed = read(&path).expect("the misnamed ZIP job reads");
        assert_eq!(parsed.stats.pads, 2);
        assert_eq!(parsed.stats.lines, 1);
    }

    /// A tar archive assembled by hand, because the `tar` builder refuses to
    /// write a traversal name even in a test.
    fn raw_gz_tar(name: &str, data: &[u8]) -> Vec<u8> {
        let mut header = [0u8; 512];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[100..108].copy_from_slice(b"0000644\0");
        header[108..116].copy_from_slice(b"0000000\0");
        header[116..124].copy_from_slice(b"0000000\0");
        header[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
        header[136..148].copy_from_slice(b"00000000000\0");
        header[148..156].copy_from_slice(b"        ");
        header[156] = b'0';
        header[257..263].copy_from_slice(b"ustar\0");
        header[263..265].copy_from_slice(b"00");
        let sum: u32 = header.iter().map(|&byte| u32::from(byte)).sum();
        header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        let mut tar = header.to_vec();
        tar.extend_from_slice(data);
        let padding = (512 - data.len() % 512) % 512;
        tar.resize(tar.len() + padding, 0);
        tar.extend_from_slice(&[0u8; 1024]);
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        std::io::Write::write_all(&mut encoder, &tar).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn a_tar_parent_escape_is_refused_before_extraction() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = raw_gz_tar("../escape.txt", b"owned");
        let dest = dir.path().join("dest");
        std::fs::create_dir_all(&dest).unwrap();
        let error = extract_tar_gz(
            {
                let path = dir.path().join("bad.tgz");
                std::fs::write(&path, &bytes).unwrap();
                std::fs::File::open(&path).unwrap()
            },
            &dest,
        )
        .unwrap_err();
        assert!(error.to_string().contains("../escape.txt"), "{error}");
        assert!(!dir.path().join("escape.txt").exists());
        assert!(!dest.join("escape.txt").exists());
    }

    #[test]
    fn a_tar_symlink_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = gz_tar_symlink("link", "../../outside");
        let dest = dir.path().join("dest");
        std::fs::create_dir_all(&dest).unwrap();
        let path = dir.path().join("link.tgz");
        std::fs::write(&path, &bytes).unwrap();
        let error = extract_tar_gz(std::fs::File::open(&path).unwrap(), &dest).unwrap_err();
        assert!(error.to_string().contains("symlink"), "{error}");
        assert!(!dest.join("link").exists());
    }
}
