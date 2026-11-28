//! IPC-D-356A netlist reading.
//!
//! A fabricator's test netlist is fixed-column text: a `P  VER IPC-D-356A`
//! header, `P  NNAME<n> <net>` parameters, and one `317` (plated through hole)
//! or `327` (SMD pad) record per test point. The reader keeps the net a record
//! names, its position in micrometres, the reference designator and pin, and
//! whether the access code marks the point plated.
//!
//! The file is untrusted: a short line, a malformed `X`/`Y`, an unknown record
//! type or a file without the header is counted or refused, never a panic. The
//! record cap is an error, not a silently truncated file.

use std::collections::BTreeMap;
use std::path::Path;

use etcharion_model::{Board, LayerKind, Nm, ObjectKind, Point, Polarity};
use serde::Serialize;
use thiserror::Error;

/// Largest IPC-D-356 file the reader accepts, in bytes.
pub const MAX_BYTES: usize = 256 * 1024 * 1024;

/// Largest number of `317`/`327` records in one file.
pub const MAX_RECORDS: usize = 1_000_000;

/// How far a netlist point may sit from a pad outline and still name it.
pub const MATCH_TOLERANCE_NM: i64 = 5_000;

/// Bytes read from a file's head when deciding whether it is a netlist.
pub const HEAD_BYTES: usize = 4 * 1024;

/// One test-point record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Net name, or `None` for `N/C` (not connected).
    pub net: Option<String>,
    /// Reference designator from columns 21–26.
    pub refdes: String,
    /// Pin from columns 28–31.
    pub pin: String,
    /// Position, in nanometres.
    pub x_nm: i64,
    /// Position, in nanometres.
    pub y_nm: i64,
    /// The access code, such as `A01`, without its `P`/`U` prefix.
    pub access: String,
    /// Whether the access code is plated (`P`, not `U`).
    pub plated: bool,
}

/// What the reader skipped and counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Records read.
    pub records: usize,
    /// `317`/`327` lines that were too short or carried no usable `X`/`Y`.
    pub skipped: usize,
    /// Records whose net is `N/C`.
    pub nc: usize,
    /// Distinct named nets, excluding `N/C`.
    pub nets: usize,
}

/// A parsed test netlist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Netlist {
    /// Records in file order.
    pub entries: Vec<Entry>,
    /// What was read and skipped.
    pub stats: Stats,
}

impl Netlist {
    /// Entries grouped by net name, ignoring `N/C`.
    ///
    /// The map and the slices borrow from the netlist, so a caller that only
    /// wants to walk the names copies no strings.
    #[must_use]
    pub fn by_net(&self) -> BTreeMap<&str, Vec<&Entry>> {
        let mut map: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
        for entry in &self.entries {
            if let Some(net) = entry.net.as_deref() {
                map.entry(net).or_default().push(entry);
            }
        }
        map
    }

    /// Distinct named nets, excluding `N/C`.
    #[must_use]
    pub fn net_count(&self) -> usize {
        self.stats.nets
    }
}

/// A reason an IPC-D-356 file was refused.
#[derive(Debug, Error)]
pub enum Error {
    /// The file is empty.
    #[error("empty IPC-D-356 file")]
    Empty,
    /// No line in the head carries the format name.
    #[error("not an IPC-D-356 file: no line names IPC-D-356 in the first {HEAD_BYTES} bytes")]
    Header,
    /// The file is larger than [`MAX_BYTES`].
    #[error("IPC-D-356 file is {bytes} bytes; the limit is {max}")]
    TooLarge {
        /// Bytes read.
        bytes: usize,
        /// The limit.
        max: usize,
    },
    /// The file carries more records than [`MAX_RECORDS`].
    #[error("IPC-D-356 file has {records} records; the limit is {max}")]
    TooMany {
        /// Records found.
        records: usize,
        /// The limit.
        max: usize,
    },
    /// The file could not be read.
    #[error("cannot read {path}: {source}")]
    Io {
        /// Path involved.
        path: String,
        /// Underlying error.
        source: std::io::Error,
    },
}

/// Whether a path's head names the format.
#[must_use]
pub fn is_netlist(path: &Path) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    use std::io::Read as _;
    let mut head = [0u8; HEAD_BYTES];
    let Ok(read) = file.read(&mut head) else {
        return false;
    };
    has_header(&head[..read])
}

/// Reads and parses an IPC-D-356 file.
///
/// # Errors
///
/// Returns [`Error::Io`] when the file cannot be read, [`Error::Empty`] for an
/// empty file, [`Error::Header`] when the head does not name the format, and a
/// limit error above [`MAX_BYTES`] or [`MAX_RECORDS`].
pub fn read(path: &Path) -> Result<Netlist, Error> {
    let bytes = std::fs::read(path).map_err(|source| Error::Io {
        path: path.display().to_string(),
        source,
    })?;
    parse(&bytes)
}

/// Parses IPC-D-356 bytes.
///
/// The text is decoded as UTF-8 when it is valid and as Latin-1 otherwise,
/// because a net name is an eight-bit field and a shop may write either.
///
/// # Errors
///
/// Returns [`Error::Empty`] for no bytes, [`Error::Header`] when the head does
/// not name the format, and a limit error above [`MAX_BYTES`] or
/// [`MAX_RECORDS`].
pub fn parse(bytes: &[u8]) -> Result<Netlist, Error> {
    if bytes.is_empty() {
        return Err(Error::Empty);
    }
    if bytes.len() > MAX_BYTES {
        return Err(Error::TooLarge {
            bytes: bytes.len(),
            max: MAX_BYTES,
        });
    }
    if !has_header(bytes) {
        return Err(Error::Header);
    }

    let scale_nm = unit_scale(bytes);
    let mut netlist = Netlist::default();
    let mut names = std::collections::BTreeSet::new();

    for line in bytes.split(|byte| *byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.len() < 3 || (&line[..3] != b"317" && &line[..3] != b"327") {
            continue;
        }
        if netlist.stats.records >= MAX_RECORDS {
            return Err(Error::TooMany {
                records: netlist.stats.records + 1,
                max: MAX_RECORDS,
            });
        }
        let Some(entry) = entry(line, scale_nm) else {
            netlist.stats.skipped += 1;
            continue;
        };
        if entry.net.is_none() {
            netlist.stats.nc += 1;
        } else if let Some(net) = &entry.net {
            names.insert(net.clone());
        }
        netlist.stats.records += 1;
        netlist.entries.push(entry);
    }

    netlist.stats.nets = names.len();
    Ok(netlist)
}

/// Whether a head carries the format name.
fn has_header(bytes: &[u8]) -> bool {
    let text = decode(&bytes[..bytes.len().min(HEAD_BYTES)]);
    text.split('\n')
        .take(64)
        .any(|line| line.trim_end_matches('\r').contains("IPC-D-356"))
}

/// Decodes UTF-8, falling back to Latin-1 for any byte that is not valid UTF-8.
fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
    }
}

/// Nanometres per coordinate unit, from the `P  UNITS` parameter.
///
/// `CUST 1` is the metric file this reader meets: one unit is a micrometre.
/// `CUST 0` is 0.0001 inch; a file with no parameter is read as metric.
fn unit_scale(bytes: &[u8]) -> i64 {
    let text = decode(&bytes[..bytes.len().min(HEAD_BYTES)]);
    for line in text.split('\n') {
        let line = line.trim_end_matches('\r').trim();
        if !line.starts_with('P') || !line.to_ascii_uppercase().contains("UNITS") {
            continue;
        }
        let upper = line.to_ascii_uppercase();
        if upper.contains("CUST 0") || upper.contains("INCH") {
            return 2_540;
        }
        return 1_000;
    }
    1_000
}

/// One record, or `None` when its line cannot be used.
fn entry(line: &[u8], scale_nm: i64) -> Option<Entry> {
    let net = field(line, 3, 17);
    let net = if net.eq_ignore_ascii_case("N/C") {
        None
    } else if net.is_empty() {
        return None;
    } else {
        Some(net)
    };
    let access_field = decode(line.get(37..41)?);
    let access_field = access_field.trim();
    let kind_317 = &line[..3] == b"317";
    let (plated, access) = if let Some(rest) = access_field.strip_prefix('P') {
        (true, rest)
    } else if let Some(rest) = access_field.strip_prefix('U') {
        (false, rest)
    } else {
        // Our own writer names the layer without a plating marker; a through
        // hole is plated, an SMD pad is not.
        (kind_317, access_field)
    };
    let x = coordinate(line, b'X', 40, scale_nm)?;
    let y = coordinate(line, b'Y', 40, scale_nm)?;
    Some(Entry {
        net,
        refdes: field(line, 20, 26),
        pin: field(line, 26, 30),
        x_nm: x,
        y_nm: y,
        access: access.to_owned(),
        plated,
    })
}

/// A fixed column, trimmed, or an empty string when the line is shorter.
fn field(line: &[u8], start: usize, end: usize) -> String {
    decode(line.get(start..end).unwrap_or(b""))
        .trim()
        .to_owned()
}

/// The value after `axis`, in nanometres.
///
/// The field is an optional sign, optional spaces, then digits: this file writes
/// a leading space for a positive value (`X 032050`), while our own writer uses
/// a sign (`X+010000`). A malformed field yields `None`, which drops the record.
fn coordinate(line: &[u8], axis: u8, from: usize, scale_nm: i64) -> Option<i64> {
    let start = line.get(from..)?;
    let offset = start.iter().position(|byte| *byte == axis)?;
    let rest = &start[offset + 1..];
    let rest = rest.trim_ascii_start();
    let (negative, rest) = match rest.strip_prefix(b"-") {
        Some(rest) => (true, rest),
        None => (false, rest.strip_prefix(b"+").unwrap_or(rest)),
    };
    let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
    if digits == 0 || digits > 12 {
        return None;
    }
    let text = std::str::from_utf8(rest.get(..digits)?).ok()?;
    let value: i64 = text.parse().ok()?;
    let value = value.checked_mul(scale_nm)?;
    Some(if negative {
        value.checked_neg()?
    } else {
        value
    })
}

/// What one netlist import did to the board.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct NetlistReport {
    /// File name, or a neutral label when the path is private.
    pub label: String,
    /// Distinct net names the file carries, excluding `N/C`.
    pub nets: usize,
    /// Records that named a pad.
    pub matched: usize,
    /// Named records whose point landed on no pad.
    pub unmatched: usize,
    /// Records whose point fell inside more than one pad.
    pub ambiguous: usize,
    /// Pads the artwork already named differently.
    pub conflicts: usize,
    /// Objects that received their name through a connectivity group.
    pub propagated: usize,
    /// Groups of copper that no name reached.
    pub unnamed_groups: usize,
    /// Objects in those groups.
    pub unnamed_objects: usize,
    /// Objects that stayed unnamed, by object kind.
    pub unnamed_kinds: BTreeMap<String, usize>,
    /// Short examples of a name the artwork and the file disagree on.
    pub conflict_samples: Vec<String>,
    /// Malformed records the reader dropped.
    pub skipped: usize,
}

/// One pad a record landed on, for ranking.
#[derive(Clone, Copy)]
struct Candidate {
    area: i128,
    layer: usize,
    object: usize,
}

/// Gives every pad a record lands on the net the file states, then propagates.
///
/// A pad is a flash whose outline contains the point or lies within
/// [`MATCH_TOLERANCE_NM`] of it. When several pads contain one point the
/// smallest is the representative and the ambiguity is counted once for that
/// record; a through-hole record names every co-located pad on every copper
/// layer. A pad the artwork already named keeps its `.N`; a different name from
/// the file is counted as a conflict and the artwork wins. The names then travel
/// through the connectivity groups, so a trace touching a named pad is named
/// too; see [`propagate`].
pub fn apply_netlist(board: &mut Board, netlist: &Netlist, label: &str) -> NetlistReport {
    let mut report = NetlistReport {
        label: label.to_owned(),
        nets: netlist.net_count(),
        skipped: netlist.stats.skipped,
        ..NetlistReport::default()
    };
    let assignments = match_pads(board, netlist, &mut report);
    let from_netlist: std::collections::BTreeSet<(usize, usize)> =
        assignments.keys().copied().collect();

    for ((layer_index, object_index), net) in &assignments {
        set_net(board, *layer_index, *object_index, net);
    }

    propagate(board, &mut report, &from_netlist);
    report
}

/// Finds the pad each named record lands on and returns the names to write.
///
/// A through-hole point returns every pad at that point on every copper layer;
/// a side-specific point returns only its smallest pad. The caller writes the
/// names, so the probe pass never mutates the board while it measures it.
fn match_pads(
    board: &Board,
    netlist: &Netlist,
    report: &mut NetlistReport,
) -> BTreeMap<(usize, usize), String> {
    let mut assignments: BTreeMap<(usize, usize), String> = BTreeMap::new();
    let mut indexes = Vec::new();
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper {
            continue;
        }
        let margin = Nm::new(MATCH_TOLERANCE_NM).to_mm();
        let items = crate::shape::index_layer(layer, layer_index, margin, &[ObjectKind::Flash]);
        indexes.push((layer_index, rstar::RTree::bulk_load(items)));
    }
    let copper = indexes.len();

    for entry in &netlist.entries {
        let Some(net) = entry.net.as_deref() else {
            continue;
        };
        let allowed = access_layers(&entry.access, copper);
        let mut best: Option<Candidate> = None;
        let mut found = 0usize;
        let mut candidates: Vec<Candidate> = Vec::new();
        for (slot, (layer_index, tree)) in indexes.iter().enumerate() {
            if allowed.is_some_and(|layer| layer != slot) {
                continue;
            }
            // A negative plane draws what is taken away, not copper. Its
            // flashes are clearance openings and cannot carry a net name;
            // naming one would invent a conductor.
            if board
                .layers
                .get(*layer_index)
                .is_some_and(|layer| layer.polarity == Polarity::Negative)
            {
                continue;
            }
            let envelope = rstar::AABB::from_corners(
                [
                    Nm::new(entry.x_nm - MATCH_TOLERANCE_NM).to_mm(),
                    Nm::new(entry.y_nm - MATCH_TOLERANCE_NM).to_mm(),
                ],
                [
                    Nm::new(entry.x_nm + MATCH_TOLERANCE_NM).to_mm(),
                    Nm::new(entry.y_nm + MATCH_TOLERANCE_NM).to_mm(),
                ],
            );
            for item in tree.locate_in_envelope_intersecting(envelope) {
                if item.object.clear
                    || !contains_point(item, Point::new(Nm::new(entry.x_nm), Nm::new(entry.y_nm)))
                {
                    continue;
                }
                found += 1;
                let bounds = item.bounds;
                let area = i128::from(bounds.max().x.get() - bounds.min().x.get())
                    * i128::from(bounds.max().y.get() - bounds.min().y.get());
                let candidate = Candidate {
                    area,
                    layer: *layer_index,
                    object: item.index,
                };
                candidates.push(candidate);
                if best.as_ref().is_none_or(|current| {
                    (area, candidate.layer, candidate.object)
                        < (current.area, current.layer, current.object)
                }) {
                    best = Some(candidate);
                }
            }
        }
        let Some(best) = best else {
            report.unmatched += 1;
            continue;
        };
        report.matched += 1;
        if found > 1 {
            report.ambiguous += 1;
        }

        // A through-hole point is one plated barrel: every layer's pad at
        // that point belongs to the same conductor, so all of them take the
        // name even though the smallest is the record's representative.
        let targets: Vec<Candidate> = if through_hole(&entry.access) {
            candidates
        } else {
            vec![best]
        };
        for target in targets {
            offer(board, target, net, &mut assignments, report);
        }
    }

    assignments
}

/// Records one pad's name, or a conflict with what is already there.
fn offer(
    board: &Board,
    target: Candidate,
    net: &str,
    assignments: &mut BTreeMap<(usize, usize), String>,
    report: &mut NetlistReport,
) {
    let key = (target.layer, target.object);
    if let Some(assigned) = assignments.get(&key) {
        if assigned != net {
            report.conflicts += 1;
            sample(
                &mut report.conflict_samples,
                &format!("{assigned} and {net} on one pad"),
            );
        }
        return;
    }
    let layer = &board.layers[target.layer];
    let object = &layer.objects[target.object];
    if let Some(existing) = layer
        .object_attributes(object)
        .and_then(|attributes| attributes.get(".N"))
        .filter(|name| !name.is_empty())
    {
        if existing != net {
            report.conflicts += 1;
            sample(
                &mut report.conflict_samples,
                &format!("artwork {existing}, netlist {net}"),
            );
        }
        return;
    }
    assignments.insert(key, net.to_owned());
}

/// Keeps a few disagreements so the finding can say which names met.
fn sample(samples: &mut Vec<String>, text: &str) {
    if samples.len() < 4 && !samples.iter().any(|existing| existing == text) {
        samples.push(text.to_owned());
    }
}

/// Writes a copper object's `.N` name, keeping its other attributes.
fn set_net(board: &mut Board, layer_index: usize, object_index: usize, net: &str) {
    let Some(layer) = board.layers.get_mut(layer_index) else {
        return;
    };
    let Some(object) = layer.objects.get(object_index) else {
        return;
    };
    let mut attributes = layer.object_attributes(object).cloned().unwrap_or_default();
    attributes.insert(".N".to_owned(), net.to_owned());
    let id = layer.intern_attributes(&attributes);
    layer.assign_attributes(object_index, id);
}

/// Gives a group's one name to every member that touches it.
///
/// The groups are the same ones the clearance and short rules use. A group with
/// one name is one conductor, so a trace or pour touching a named pad carries
/// that name too. A group with several names is a short and keeps them. When a
/// single artwork name meets netlist names, the artwork wins and the clash is
/// one conflict. A group with no name is left for `copper.unattributed`, and
/// its objects are counted by kind so the report can say what stayed dark.
fn propagate(
    board: &mut Board,
    report: &mut NetlistReport,
    from_netlist: &std::collections::BTreeSet<(usize, usize)>,
) {
    let mut names: BTreeMap<(usize, usize), String> = BTreeMap::new();
    for (layer_index, layer) in board.layers.iter().enumerate() {
        if layer.kind() != LayerKind::Copper || layer.polarity == Polarity::Negative {
            continue;
        }
        for (object_index, object) in layer.objects.iter().enumerate() {
            if let Some(name) = layer
                .object_attributes(object)
                .and_then(|attributes| attributes.get(".N"))
                .filter(|name| !name.is_empty())
            {
                names.insert((layer_index, object_index), name.clone());
            }
        }
    }
    if names.is_empty() {
        return;
    }
    let ids: BTreeMap<&str, u32> = names
        .values()
        .map(String::as_str)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .enumerate()
        .map(|(index, name)| (name, index as u32))
        .collect();
    let mut id_names: BTreeMap<u32, &str> = BTreeMap::new();
    let mut map = crate::NetMap::new();
    for (key, name) in &names {
        let id = ids[name.as_str()];
        id_names.insert(id, name.as_str());
        map.insert(*key, id);
    }

    let mut propagate_to: Vec<((usize, usize), String)> = Vec::new();
    let mut unnamed: Vec<(usize, usize)> = Vec::new();
    {
        let connectivity = crate::connectivity::Connectivity::new(board, &map);
        for (layer_index, layer_groups) in connectivity.layers() {
            if board
                .layers
                .get(*layer_index)
                .is_some_and(|layer| layer.polarity == Polarity::Negative)
            {
                continue;
            }
            for group in layer_groups.groups() {
                if group.nets.is_empty() {
                    report.unnamed_groups += 1;
                    report.unnamed_objects += group.objects.len();
                    for object in &group.objects {
                        unnamed.push((*layer_index, *object));
                    }
                    continue;
                }
                if group.nets.len() == 1 {
                    let name = id_names[&group.nets.iter().next().copied().unwrap_or(0)];
                    for object in &group.objects {
                        if names.get(&(*layer_index, *object)).map(String::as_str) != Some(name) {
                            propagate_to.push(((*layer_index, *object), name.to_owned()));
                        }
                    }
                    continue;
                }
                if let Some(kept) = artwork_name(group, *layer_index, &names, from_netlist) {
                    let others = group
                        .nets
                        .iter()
                        .filter_map(|id| id_names.get(id).copied())
                        .filter(|name| *name != kept)
                        .collect::<Vec<_>>();
                    report.conflicts += 1;
                    sample(
                        &mut report.conflict_samples,
                        &format!("artwork {kept}, netlist {}", others.join(", ")),
                    );
                    for object in &group.objects {
                        if names.get(&(*layer_index, *object)).map(String::as_str) != Some(kept) {
                            propagate_to.push(((*layer_index, *object), kept.to_owned()));
                        }
                    }
                }
            }
        }
    }

    for (key, name) in propagate_to {
        set_net(board, key.0, key.1, &name);
        report.propagated += 1;
    }
    for (layer_index, object) in unnamed {
        let Some(kind) = board
            .layers
            .get(layer_index)
            .and_then(|layer| layer.objects.get(object))
            .map(|object| object.kind)
        else {
            continue;
        };
        let label = match kind {
            ObjectKind::Flash => "flash",
            ObjectKind::Trace => "trace",
            ObjectKind::Arc => "arc",
            ObjectKind::Region => "region",
            _ => "other",
        };
        *report.unnamed_kinds.entry(label.to_owned()).or_default() += 1;
    }
}

/// The one artwork name of a group whose other names came from the netlist.
fn artwork_name<'a>(
    group: &crate::connectivity::Group,
    layer_index: usize,
    names: &'a BTreeMap<(usize, usize), String>,
    from_netlist: &std::collections::BTreeSet<(usize, usize)>,
) -> Option<&'a str> {
    let mut artwork: Option<&str> = None;
    let mut has_netlist = false;
    for object in &group.objects {
        let key = (layer_index, *object);
        let Some(name) = names.get(&key).map(String::as_str) else {
            continue;
        };
        if from_netlist.contains(&key) {
            has_netlist = true;
        } else if let Some(previous) = artwork {
            if previous != name {
                return None;
            }
        } else {
            artwork = Some(name);
        }
    }
    if has_netlist { artwork } else { None }
}

/// Whether an access code names a through hole rather than one side.
///
/// `A00` is the convention the report uses for a `317` record; an absent code
/// is treated the same way, because the record type already says the point is
/// drilled.
fn through_hole(access: &str) -> bool {
    access.is_empty() || access == "A00"
}

/// Which copper layer an access code points at, by its 0-based position.
///
/// `A00` is a through hole and names pads on every copper layer; `A01` is the
/// first copper layer and `A10` the last, the convention the test report uses.
/// An inner code is used when the board has that many copper layers; anything
/// else falls back to every layer rather than guessing.
fn access_layers(access: &str, copper: usize) -> Option<usize> {
    let number = access.strip_prefix('A')?.parse::<usize>().ok()?;
    match number {
        0 => None,
        1 if copper > 0 => Some(0),
        10 if copper > 0 => Some(copper - 1),
        2..=9 if number <= copper => Some(number - 1),
        _ => None,
    }
}

/// Whether a flash's outline contains `point`, or lies within the tolerance.
fn contains_point(item: &crate::shape::ShapeItem<'_>, point: Point) -> bool {
    let bounds = item.bounds;
    let x = point.x.get();
    let y = point.y.get();
    if x < bounds.min().x.get() - MATCH_TOLERANCE_NM
        || y < bounds.min().y.get() - MATCH_TOLERANCE_NM
        || x > bounds.max().x.get() + MATCH_TOLERANCE_NM
        || y > bounds.max().y.get() + MATCH_TOLERANCE_NM
    {
        return false;
    }
    if crate::point_in_ring(point, &item.ring) {
        return true;
    }
    if item.ring.len() < 2 {
        return false;
    }
    crate::ring_segments(&item.ring)
        .into_iter()
        .map(|(a, b)| crate::point_segment_closest(point, a, b).0)
        .any(|distance| distance <= MATCH_TOLERANCE_NM)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str =
        "C  comment\r\nP  UNITS CUST 1\r\nP  VER IPC-D-356A\r\nP  NNAME1     GND\r\n";

    #[test]
    fn a_record_keeps_its_columns_and_micrometres() {
        let text = format!(
            "{HEADER}317GND              VIA   -     D0200PA00X 101500Y 045500X0000          S3\r\n\
             327N/C              DA11  -5         PA01X 032050Y 055200X0250Y0600R180 S0\r\n999\r\n"
        );
        let parsed = parse(text.as_bytes()).expect("read");
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.stats.records, 2);
        assert_eq!(parsed.stats.nc, 1);
        assert_eq!(parsed.stats.nets, 1);

        let first = &parsed.entries[0];
        assert_eq!(first.net.as_deref(), Some("GND"));
        assert_eq!(first.refdes, "VIA");
        assert_eq!(first.pin, "-");
        assert_eq!((first.x_nm, first.y_nm), (101_500_000, 45_500_000));
        assert_eq!(first.access, "A00");
        assert!(first.plated);

        let second = &parsed.entries[1];
        assert!(second.net.is_none(), "N/C is not a net");
        assert_eq!(second.refdes, "DA11");
        assert_eq!(second.pin, "-5");
        assert_eq!((second.x_nm, second.y_nm), (32_050_000, 55_200_000));
        assert_eq!(second.access, "A01");
        assert!(second.plated);
        assert_eq!(parsed.by_net().keys().copied().collect::<Vec<_>>(), ["GND"]);
    }

    #[test]
    fn a_negative_coordinate_and_an_unplated_access_are_read() {
        let text =
            format!("{HEADER}327GND              R1    -1         UA01X-010000Y+020000 S0\n");
        let parsed = parse(text.as_bytes()).expect("read");
        assert_eq!(parsed.entries[0].x_nm, -10_000_000);
        assert_eq!(parsed.entries[0].y_nm, 20_000_000);
        assert!(!parsed.entries[0].plated);
    }

    #[test]
    fn a_malformed_record_is_counted_and_the_rest_survive() {
        let text = format!(
            "{HEADER}317GND              VIA   -     D0200PA00X 101500Y\n\
             317+3V3             VIA   -     D0200PA00X 200000Y 300000X0000 S3\n"
        );
        let parsed = parse(text.as_bytes()).expect("read");
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.stats.skipped, 1);
        assert_eq!(parsed.entries[0].net.as_deref(), Some("+3V3"));
    }

    #[test]
    fn a_short_line_is_skipped_not_panicking() {
        let parsed = parse(format!("{HEADER}317GND\n").as_bytes()).expect("read");
        assert!(parsed.entries.is_empty());
        assert_eq!(parsed.stats.skipped, 1);
    }

    #[test]
    fn a_latin_1_name_is_decoded() {
        let mut text = format!("{HEADER}327").into_bytes();
        text.extend_from_slice(b"NET\xe9             R1    -1         PA01X 010000Y 020000 S0\n");
        let parsed = parse(&text).expect("read");
        assert_eq!(parsed.entries[0].net.as_deref(), Some("NETé"));
    }

    #[test]
    fn a_file_without_the_header_is_refused() {
        let error = parse(b"317GND R1X 010000Y 020000\n").expect_err("refused");
        assert!(matches!(error, Error::Header), "{error}");
        assert!(error.to_string().contains("IPC-D-356"));
    }

    #[test]
    fn an_empty_file_is_refused() {
        assert!(matches!(parse(b""), Err(Error::Empty)));
    }

    #[test]
    fn a_negative_plane_cannot_take_a_net_name() {
        use etcharion_model::{Aperture, ApertureShape, Layer, LayerSide};

        let mut top = Layer::new("F.CU", LayerKind::Copper, LayerSide::Top);
        top.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        top.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
            &[],
        );
        let mut plane = Layer::new("GND", LayerKind::Copper, LayerSide::Inner);
        plane.polarity = Polarity::Negative;
        plane.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(1_000_000),
                },
            },
        );
        plane.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(5_000_000), Nm::new(5_000_000))],
            &[],
        );
        let mut board = Board::new();
        board.push(top);
        board.push(plane);

        let text = format!(
            "{HEADER}317GND              VIA   -     D0200PA00X 005000Y 005000X0000 S3
"
        );
        let netlist = parse(text.as_bytes()).expect("read");
        let note = apply_netlist(&mut board, &netlist, "synthetic.ipc");
        assert_eq!(note.matched, 1);
        assert_eq!(note.conflicts, 0);
        assert_eq!(
            board.layers[0]
                .object_attributes(&board.layers[0].objects[0])
                .and_then(|attributes| attributes.get(".N"))
                .map(String::as_str),
            Some("GND")
        );
        assert!(
            board.layers[1]
                .object_attributes(&board.layers[1].objects[0])
                .is_none(),
            "a clear opening in a plane is not copper"
        );
    }

    #[test]
    fn the_units_parameter_sets_the_scale() {
        let text = b"P  UNITS CUST 0\r\nP  VER IPC-D-356A\r\n317GND              VIA   -     D0200PA00X 010000Y 020000 S3\r\n";
        let parsed = parse(text).expect("read");
        assert_eq!(parsed.entries[0].x_nm, 10_000 * 2_540);
    }
}
