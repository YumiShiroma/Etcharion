//! The entry points the file browser offers: the root, mounted filesystems and
//! removable media.
//!
//! One model serves both platforms. Unix reads the mount table and keeps the
//! filesystems a person can actually use; Windows turns the probed drive letters
//! into the same [`Volume`] rows. The parser is a pure function over the table's
//! text, so no test depends on which disks this machine has, and a mount point
//! is never probed with `is_dir`: an unreadable volume stays listed and reports
//! its error when it is opened.

use std::path::{Path, PathBuf};

/// One place the browser can enter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Volume {
    /// The mount point or drive root.
    pub(crate) path: PathBuf,
    /// What the row says: a path component, or `/` for the root.
    pub(crate) label: String,
    /// The device and filesystem, shown on hover.
    pub(crate) detail: String,
    /// Whether this is removable media rather than a fixed filesystem.
    pub(crate) removable: bool,
}

/// Filesystems whose mount points are worth offering.
const FILESYSTEMS: [&str; 12] = [
    "ext4", "ext3", "ext2", "btrfs", "xfs", "f2fs", "vfat", "exfat", "ntfs", "ntfs3", "iso9660",
    "udf",
];

/// Mount points the snap daemon owns; they are implementation detail.
const SNAP_PREFIXES: [&str; 3] = ["/var/lib/snapd/", "/snap/", "/run/snapd/"];

/// The volumes in a mount table, root first, then removable media, then the
/// rest by label.
///
/// Pseudo filesystems are dropped by the allowlist, a mount point that appears
/// twice is kept once, and a second mount of the same device (a bind mount) is
/// dropped because the first row already names that media.
pub(crate) fn volumes_from_mounts(text: &str) -> Vec<Volume> {
    let mut volumes = Vec::new();
    let mut seen_paths = std::collections::BTreeSet::new();
    let mut seen_devices = std::collections::BTreeSet::new();
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let (Some(device), Some(mount), Some(filesystem)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let path = PathBuf::from(unescape(mount));
        if seen_paths.contains(&path) || is_snap(&path) {
            continue;
        }
        let root = path == Path::new("/");
        if !root && !FILESYSTEMS.contains(&filesystem) {
            continue;
        }
        let device = unescape(device);
        if !seen_devices.insert(device.clone()) {
            continue;
        }
        seen_paths.insert(path.clone());
        volumes.push(Volume {
            label: label_of(&path),
            detail: format!("{device} · {filesystem}"),
            removable: is_removable(&path),
            path,
        });
    }
    if !volumes.iter().any(|volume| volume.path == Path::new("/")) {
        volumes.push(root_volume());
    }
    sort_volumes(&mut volumes);
    volumes
}

/// The volumes of a table that may not exist, with the root as the floor.
///
/// A table that cannot be read is not an error the dialog shows: `Home` and `/`
/// are enough to start from, and the volumes appear the next time the list
/// opens once the table is back.
pub(crate) fn volumes_or_root(table: Option<&str>) -> Vec<Volume> {
    let volumes = table.map_or_else(Vec::new, volumes_from_mounts);
    if volumes.is_empty() {
        vec![root_volume()]
    } else {
        volumes
    }
}

/// The mount table read from `/proc/mounts`, falling back to `/etc/mtab`.
#[cfg(not(windows))]
pub(crate) fn system_volumes() -> Vec<Volume> {
    let table = std::fs::read_to_string("/proc/mounts")
        .or_else(|_| std::fs::read_to_string("/etc/mtab"))
        .ok();
    volumes_or_root(table.as_deref())
}

/// The drive letters the probe found, in the same model as a mount point.
#[cfg(windows)]
pub(crate) fn drive_volumes(roots: impl IntoIterator<Item = PathBuf>) -> Vec<Volume> {
    roots
        .into_iter()
        .map(|path| Volume {
            label: path.display().to_string(),
            detail: String::new(),
            removable: false,
            path,
        })
        .collect()
}

/// A mount point as the table spells it, with the octal escapes removed.
fn unescape(field: &str) -> String {
    field
        .replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\134", "\\")
}

/// The row's readable name: the last component, or `/` for the root.
fn label_of(path: &Path) -> String {
    if path == Path::new("/") {
        return "/".to_owned();
    }
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Whether the mount point is removable media.
///
/// Desktop environments mount a stick under `/run/media/<user>` or `/media`, so
/// the path itself is enough; reading `$USER` here would make the parser depend
/// on the machine that runs the test.
fn is_removable(path: &Path) -> bool {
    path == Path::new("/media") || path.starts_with("/run/media") || path.starts_with("/media")
}

/// Whether the snap daemon owns the mount point.
fn is_snap(path: &Path) -> bool {
    SNAP_PREFIXES.iter().any(|prefix| path.starts_with(prefix))
}

/// The root row used when the table has nothing to offer.
fn root_volume() -> Volume {
    Volume {
        path: PathBuf::from("/"),
        label: "/".to_owned(),
        detail: String::new(),
        removable: false,
    }
}

/// Root first, then removable media, each group by label.
fn sort_volumes(volumes: &mut [Volume]) {
    volumes.sort_by(|left, right| {
        rank(left)
            .cmp(&rank(right))
            .then_with(|| left.label.cmp(&right.label))
            .then_with(|| left.path.cmp(&right.path))
    });
}

/// The ordering group of a volume.
fn rank(volume: &Volume) -> u8 {
    if volume.path == Path::new("/") {
        0
    } else if volume.removable {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(path: &str, label: &str, detail: &str, removable: bool) -> Volume {
        Volume {
            path: PathBuf::from(path),
            label: label.to_owned(),
            detail: detail.to_owned(),
            removable,
        }
    }

    #[test]
    fn a_mount_table_becomes_places_in_the_readable_order() {
        let table = r#"/dev/nvme0n1p2 / ext4 rw,relatime 0 0
/dev/sdb1 /run/media/user/USB ntfs3 rw,nosuid,nodev 0 0
/dev/mmcblk0p1 /media/user/CARD vfat rw 0 0
tmpfs /tmp tmpfs rw 0 0
cgroup2 /sys/fs/cgroup cgroup2 rw 0 0
/dev/loop0 /snap/core/1 squashfs ro 0 0
/dev/loop1 /snap/firefox/2 squashfs ro 0 0
/dev/mmcblk0p1 /media/user/CARD vfat rw 0 0
/dev/sdb1 /mnt/bind ntfs3 rw 0 0
/dev/sdc1 /mnt/My\040Disk xfs rw 0 0
/dev/sdd1 /mnt/Zeta ext4 rw 0 0
/dev/sde1 /mnt/Alpha btrfs rw 0 0
"#;
        assert_eq!(
            volumes_from_mounts(table),
            [
                volume("/", "/", "/dev/nvme0n1p2 · ext4", false),
                volume("/media/user/CARD", "CARD", "/dev/mmcblk0p1 · vfat", true),
                volume("/run/media/user/USB", "USB", "/dev/sdb1 · ntfs3", true),
                volume("/mnt/Alpha", "Alpha", "/dev/sde1 · btrfs", false),
                volume("/mnt/My Disk", "My Disk", "/dev/sdc1 · xfs", false),
                volume("/mnt/Zeta", "Zeta", "/dev/sdd1 · ext4", false),
            ]
        );
    }

    #[test]
    fn an_empty_or_missing_table_leaves_home_and_the_root() {
        let only_root = [volume("/", "/", "", false)];
        assert_eq!(volumes_from_mounts(""), only_root);
        assert_eq!(volumes_or_root(None), only_root);
        assert_eq!(volumes_or_root(Some("")), only_root);
        assert_eq!(volumes_or_root(Some("tmpfs /tmp tmpfs rw 0 0")), only_root);
        assert_eq!(volumes_or_root(Some("garbage\nnot a mount")), only_root);
    }
}
