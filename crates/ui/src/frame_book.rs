//! The stencil frames this machine knows, kept beside the layout.
//!
//! A frame is stored by reference. An imported frame keeps the absolute path of
//! its Gerber file and the extents measured when it was imported; the file is
//! read where it lies, never copied, and its header — which may name a customer
//! job — is never stored. A rectangle frame has no file at all: its geometry is
//! the four numbers that describe it.
//!
//! Every frame's origin is its centre. Nothing here stores a position or an
//! angle: placing a frame is the datum's job, not the frame's.

use std::path::{Path, PathBuf};

use etcharion_model::{Layer, LayerKind, LayerSide, Nm, ObjectKind, Point};
use etcharion_project::FrameArtwork;
use serde::{Deserialize, Serialize};

/// The frames installed on this machine.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct FrameBook {
    /// Frames in the order they were added.
    #[serde(default)]
    pub(crate) frames: Vec<FrameEntry>,
    /// What happened to a file one of whose entries could not be read.
    #[serde(skip)]
    pub(crate) load_note: Option<crate::layout_io::LayoutLoadNote>,
}

/// One frame in the book.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct FrameEntry {
    /// Stable identifier, used by the layout to remember the chosen frame.
    pub id: String,
    /// The name the panel and the library show.
    pub name: String,
    /// How the frame is described.
    pub kind: FrameKind,
}

/// A rectangle frame, or a Gerber file read in place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FrameKind {
    /// A sheet with a corner radius and a contour width, all in millimetres.
    Rectangle {
        /// Outer width.
        width_mm: f64,
        /// Outer height.
        height_mm: f64,
        /// Corner radius.
        corner_mm: f64,
        /// Contour width.
        line_mm: f64,
    },
    /// A referenced Gerber file and the extents measured at import.
    Gerber {
        /// Absolute path of the file; it is read where it lies.
        path: PathBuf,
        /// Width measured at import.
        width_mm: f64,
        /// Height measured at import.
        height_mm: f64,
        /// Stroked segments counted at import.
        segments: usize,
        /// Arcs counted at import.
        arcs: usize,
    },
}

impl FrameEntry {
    /// The outer width in millimetres.
    #[must_use]
    pub(crate) fn width_mm(&self) -> f64 {
        match &self.kind {
            FrameKind::Rectangle { width_mm, .. } | FrameKind::Gerber { width_mm, .. } => *width_mm,
        }
    }

    /// The outer height in millimetres.
    #[must_use]
    pub(crate) fn height_mm(&self) -> f64 {
        match &self.kind {
            FrameKind::Rectangle { height_mm, .. } | FrameKind::Gerber { height_mm, .. } => {
                *height_mm
            }
        }
    }

    /// The corner radius, when the frame is a rectangle.
    #[must_use]
    pub(crate) fn corner_mm(&self) -> Option<f64> {
        match &self.kind {
            FrameKind::Rectangle { corner_mm, .. } => Some(*corner_mm),
            FrameKind::Gerber { .. } => None,
        }
    }

    /// The file a Gerber frame reads, or `None` for a rectangle.
    #[must_use]
    pub(crate) fn path(&self) -> Option<&Path> {
        match &self.kind {
            FrameKind::Rectangle { .. } => None,
            FrameKind::Gerber { path, .. } => Some(path),
        }
    }

    /// The segments and arcs counted at import, for a Gerber frame.
    #[must_use]
    pub(crate) fn counts(&self) -> Option<(usize, usize)> {
        match &self.kind {
            FrameKind::Rectangle { .. } => None,
            FrameKind::Gerber { segments, arcs, .. } => Some((*segments, *arcs)),
        }
    }

    /// Reads the frame's drawing, or explains why it cannot be read.
    ///
    /// A Gerber file is opened again every time, so an edited file is the frame
    /// the stencil uses. A rectangle is built from its numbers.
    ///
    /// # Errors
    ///
    /// Returns the reader's sentence when the referenced file is missing, empty
    /// or not Gerber.
    pub(crate) fn artwork(&self) -> Result<FrameArtwork, String> {
        match &self.kind {
            FrameKind::Rectangle {
                width_mm,
                height_mm,
                corner_mm,
                line_mm,
            } => Ok(rectangle_artwork(
                *width_mm, *height_mm, *corner_mm, *line_mm,
            )),
            FrameKind::Gerber { path, .. } => etcharion_project::read_frame(path),
        }
    }
}

/// A frame that was just read from a file.
#[derive(Debug)]
pub(crate) struct ImportedFrame {
    /// The entry now in the book.
    pub(crate) entry: FrameEntry,
    /// Width measured by the reader.
    pub(crate) width_mm: f64,
    /// Height measured by the reader.
    pub(crate) height_mm: f64,
}

impl ImportedFrame {
    /// The sentence the import reports, in the engine's own words.
    ///
    /// The interface says it in the operator's language; this is the shape the
    /// contract pins.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn sentence(&self) -> String {
        format!(
            "Imported {} ({:.2} × {:.2} mm)",
            self.entry.name, self.width_mm, self.height_mm
        )
    }
}

impl FrameBook {
    /// Reads the book, falling back to empty for a missing or broken file.
    #[must_use]
    pub(crate) fn load() -> Self {
        Self::load_from(path().as_deref())
    }

    /// Reads the book at `path`, or empty when it is absent or refused.
    fn load_from(path: Option<&Path>) -> Self {
        let Some(path) = path else {
            return Self::default();
        };
        let (frames, load_note) = crate::layout_io::salvage(path, "frames", |_entry| true);
        Self { frames, load_note }
    }

    /// Writes the book to `path`.
    fn save_to(&self, path: &Path) -> Result<(), String> {
        crate::layout_io::write_json(path, self)
    }

    /// One frame by identifier.
    #[must_use]
    pub(crate) fn get(&self, id: &str) -> Option<&FrameEntry> {
        self.frames.iter().find(|entry| entry.id == id)
    }

    /// The next free `frame-N` identifier.
    fn next_id(&self) -> String {
        let mut number = 1;
        loop {
            let id = format!("frame-{number}");
            if self.get(&id).is_none() {
                return id;
            }
            number += 1;
        }
    }

    /// Adds or replaces an entry and writes the book.
    ///
    /// # Errors
    ///
    /// Returns the writer's sentence and leaves the book untouched when the
    /// file cannot be written.
    pub(crate) fn put(&mut self, entry: FrameEntry) -> Result<(), String> {
        self.put_to(entry, path().as_deref())
    }

    /// The write of [`Self::put`], for a chosen book file.
    fn put_to(&mut self, entry: FrameEntry, book: Option<&Path>) -> Result<(), String> {
        let before = self.clone();
        match self
            .frames
            .iter_mut()
            .find(|existing| existing.id == entry.id)
        {
            Some(existing) => *existing = entry,
            None => self.frames.push(entry),
        }
        let saved = match book {
            Some(path) => self.save_to(path),
            None => Ok(()),
        };
        if let Err(error) = saved {
            *self = before;
            return Err(error);
        }
        Ok(())
    }

    /// Removes a frame by identifier.
    ///
    /// # Errors
    ///
    /// Returns the writer's sentence and leaves the entry in place when the
    /// file cannot be written.
    pub(crate) fn remove(&mut self, id: &str) -> Result<(), String> {
        self.remove_from(id, path().as_deref())
    }

    /// The removal of [`Self::remove`], for a chosen book file.
    pub(crate) fn remove_from(&mut self, id: &str, book: Option<&Path>) -> Result<(), String> {
        let before = self.clone();
        self.frames.retain(|entry| entry.id != id);
        let saved = match book {
            Some(path) => self.save_to(path),
            None => Ok(()),
        };
        if let Err(error) = saved {
            *self = before;
            return Err(error);
        }
        Ok(())
    }

    /// Adds the owner's rectangle frame, which needs no file.
    ///
    /// # Errors
    ///
    /// Returns the writer's sentence when the book cannot be written.
    pub(crate) fn add_rectangle(
        &mut self,
        name: &str,
        width_mm: f64,
        height_mm: f64,
        corner_mm: f64,
        line_mm: f64,
    ) -> Result<FrameEntry, String> {
        let entry = self.rectangle_entry(name, width_mm, height_mm, corner_mm, line_mm);
        self.put(entry.clone())?;
        Ok(entry)
    }

    /// The addition of [`Self::add_rectangle`], for a chosen book file.
    #[cfg(test)]
    pub(crate) fn add_rectangle_to(
        &mut self,
        name: &str,
        width_mm: f64,
        height_mm: f64,
        corner_mm: f64,
        line_mm: f64,
        book: Option<&Path>,
    ) -> Result<FrameEntry, String> {
        let entry = self.rectangle_entry(name, width_mm, height_mm, corner_mm, line_mm);
        self.put_to(entry.clone(), book)?;
        Ok(entry)
    }

    /// The entry the rectangle form describes, with the next free identifier.
    fn rectangle_entry(
        &self,
        name: &str,
        width_mm: f64,
        height_mm: f64,
        corner_mm: f64,
        line_mm: f64,
    ) -> FrameEntry {
        FrameEntry {
            id: self.next_id(),
            name: name.to_owned(),
            kind: FrameKind::Rectangle {
                width_mm,
                height_mm,
                corner_mm,
                line_mm,
            },
        }
    }

    /// Imports a Gerber file into the book and reports what it measured.
    ///
    /// The file is read once through [`etcharion_project::read_frame`]; only its
    /// path and the measured numbers are kept. A file already in the book is
    /// updated in place rather than listed twice.
    ///
    /// # Errors
    ///
    /// Returns the reader's refusal, or the writer's sentence, and leaves the
    /// book as it was.
    pub(crate) fn import(&mut self, source: &Path) -> Result<ImportedFrame, String> {
        self.import_to(source, path().as_deref())
    }

    /// The import of [`Self::import`], for a chosen book file.
    fn import_to(&mut self, source: &Path, book: Option<&Path>) -> Result<ImportedFrame, String> {
        let artwork = etcharion_project::read_frame(source)?;
        let path = absolute(source);
        let existing = self.frames.iter().find(
            |entry| matches!(&entry.kind, FrameKind::Gerber { path: kept, .. } if *kept == path),
        );
        let entry = FrameEntry {
            id: existing.map_or_else(|| self.next_id(), |entry| entry.id.clone()),
            name: "Frame".to_owned(),
            kind: FrameKind::Gerber {
                path,
                width_mm: artwork.width_mm,
                height_mm: artwork.height_mm,
                segments: artwork.segments,
                arcs: artwork.arcs,
            },
        };
        let before = self.clone();
        match self.frames.iter_mut().find(|kept| kept.id == entry.id) {
            Some(kept) => *kept = entry.clone(),
            None => self.frames.push(entry.clone()),
        }
        let saved = match book {
            Some(path) => self.save_to(path),
            None => Ok(()),
        };
        if let Err(error) = saved {
            *self = before;
            return Err(error);
        }
        Ok(ImportedFrame {
            entry,
            width_mm: artwork.width_mm,
            height_mm: artwork.height_mm,
        })
    }
}

/// `source` as an absolute path, so the book is not tied to a working directory.
fn absolute(source: &Path) -> PathBuf {
    if source.is_absolute() {
        source.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|dir| dir.join(source))
            .unwrap_or_else(|_| source.to_path_buf())
    }
}

fn path() -> Option<PathBuf> {
    crate::layout::config_path().map(|path| path.with_file_name("stencil-frames.json"))
}

/// The drawing of a rectangle frame, centred on its own origin.
///
/// The numbers describe the outside of the sheet, so the contour runs half a
/// line inside that: a writer given this layer produces a frame whose visible
/// extents are exactly `width_mm` by `height_mm`.
fn rectangle_artwork(width_mm: f64, height_mm: f64, corner_mm: f64, line_mm: f64) -> FrameArtwork {
    let width = millimetres_to_nm(width_mm).max(1);
    let height = millimetres_to_nm(height_mm).max(1);
    let line_limit = (width.min(height) / 2).max(1);
    let line = millimetres_to_nm(line_mm).clamp(1, line_limit);
    let inner_w = (width - line).max(1);
    let inner_h = (height - line).max(1);
    let radius = millimetres_to_nm(corner_mm).clamp(0, inner_w.min(inner_h) / 2);
    let points = rounded_rectangle(inner_w, inner_h, radius);
    let mut layer = Layer::new("Frame", LayerKind::Outline, LayerSide::None);
    layer.add_object(ObjectKind::Trace, 0, Nm::new(line), &points, &[]);
    FrameArtwork {
        layer,
        width_mm: nanometres_to_mm(width),
        height_mm: nanometres_to_mm(height),
        segments: points.len().saturating_sub(1),
        arcs: if radius > 0 { 4 } else { 0 },
    }
}

/// A closed rounded rectangle, counter-clockwise about `(0, 0)`.
fn rounded_rectangle(width: i64, height: i64, radius: i64) -> Vec<Point> {
    let half_w = width / 2;
    let half_h = height / 2;
    let mut points = Vec::new();
    let corner = |centre: (i64, i64), from: f64| -> Vec<Point> {
        // Eight samples per quarter: enough for a thumbnail and for a writer
        // that samples the arc again, without pretending to be a curve.
        (1..=8)
            .map(|step| {
                let angle = from + std::f64::consts::FRAC_PI_2 * f64::from(step) / 8.0;
                Point::new(
                    Nm::new(centre.0 + (radius as f64 * angle.cos()).round() as i64),
                    Nm::new(centre.1 + (radius as f64 * angle.sin()).round() as i64),
                )
            })
            .collect()
    };
    points.push(Point::new(Nm::new(-half_w + radius), Nm::new(-half_h)));
    points.push(Point::new(Nm::new(half_w - radius), Nm::new(-half_h)));
    if radius > 0 {
        points.extend(corner(
            (half_w - radius, -half_h + radius),
            -std::f64::consts::FRAC_PI_2,
        ));
        points.push(Point::new(Nm::new(half_w), Nm::new(half_h - radius)));
        points.extend(corner((half_w - radius, half_h - radius), 0.0));
        points.push(Point::new(Nm::new(-half_w + radius), Nm::new(half_h)));
        points.extend(corner(
            (-half_w + radius, half_h - radius),
            std::f64::consts::FRAC_PI_2,
        ));
        points.push(Point::new(Nm::new(-half_w), Nm::new(-half_h + radius)));
        points.extend(corner(
            (-half_w + radius, -half_h + radius),
            std::f64::consts::PI,
        ));
    } else {
        points.push(Point::new(Nm::new(half_w), Nm::new(half_h)));
        points.push(Point::new(Nm::new(-half_w), Nm::new(half_h)));
    }
    points.push(Point::new(Nm::new(-half_w + radius), Nm::new(-half_h)));
    points
}

fn millimetres_to_nm(mm: f64) -> i64 {
    if mm.is_finite() {
        (mm * 1_000_000.0).round() as i64
    } else {
        0
    }
}

fn nanometres_to_mm(nm: i64) -> f64 {
    nm as f64 / 1_000_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rectangle 10 × 6 mm drawn with a 0.1 mm line.
    const FRAME: &str = "\
%FSLAX46Y46*%
%MOMM*%
%ADD10C,0.100000*%
D10*
X0Y0D02*
G01*
X10000000Y0D01*
X10000000Y6000000D01*
X0Y6000000D01*
X0Y0D01*
M02*
";

    fn synthetic(dir: &tempfile::TempDir) -> PathBuf {
        let path = dir.path().join("frame.gbr");
        std::fs::write(&path, FRAME).unwrap();
        path
    }

    fn rectangle() -> FrameEntry {
        FrameEntry {
            id: "frame-1".to_owned(),
            name: "737 square".to_owned(),
            kind: FrameKind::Rectangle {
                width_mm: 737.0,
                height_mm: 737.0,
                corner_mm: 4.0,
                line_mm: 4.0,
            },
        }
    }

    #[test]
    fn an_empty_document_is_an_empty_book() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stencil-frames.json");
        std::fs::write(&path, "{}").unwrap();

        let book = FrameBook::load_from(Some(&path));

        assert!(book.frames.is_empty());
        assert!(
            book.load_note.is_none(),
            "an empty book was quarantined instead of read"
        );
        assert!(path.exists(), "the empty book was moved aside");
    }

    #[test]
    fn a_book_round_trips_through_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stencil-frames.json");
        let mut book = FrameBook::default();
        book.frames.push(rectangle());
        book.save_to(&path).expect("the folder is writable");
        let back = FrameBook::load_from(Some(&path));
        assert_eq!(back, book);
    }

    #[test]
    fn a_broken_entry_keeps_the_readable_frames_and_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stencil-frames.json");
        let mut book = FrameBook::default();
        book.frames.push(rectangle());
        let mut value = serde_json::to_value(&book).unwrap();
        value["frames"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({ "id": 5 }));
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();

        let loaded = FrameBook::load_from(Some(&path));

        assert_eq!(loaded.frames.len(), 1, "the readable frame was lost");
        assert_eq!(loaded.frames[0].id, "frame-1");
        let note = loaded.load_note.expect("the loss is reported");
        assert!(note.moved, "the unreadable file was not set aside");
        assert!(
            std::fs::read_to_string(&note.kept)
                .unwrap()
                .contains("frame-1")
        );
    }

    #[test]
    fn importing_a_gerber_keeps_only_its_path_and_numbers() {
        let dir = tempfile::tempdir().unwrap();
        let source = synthetic(&dir);
        let book_path = dir.path().join("stencil-frames.json");
        let mut book = FrameBook::default();
        let imported = book
            .import_to(&source, Some(&book_path))
            .expect("the synthetic frame imports");
        assert_eq!(imported.sentence(), "Imported Frame (10.10 × 6.10 mm)");
        let entry = book
            .get(&imported.entry.id)
            .expect("the entry is in the book");
        assert_eq!(entry.path(), Some(source.as_path()));
        assert_eq!(entry.width_mm(), 10.1);
        assert_eq!(entry.height_mm(), 6.1);
        assert_eq!(entry.counts(), Some((4, 0)));
        let text = std::fs::read_to_string(&book_path).unwrap();
        assert!(text.contains("frame-1"));
        assert!(!text.contains("CUSTOMER"), "{text}");
        assert!(
            !text.contains("centre") && !text.contains("rotation"),
            "{text}"
        );
    }

    #[test]
    fn a_referenced_file_that_vanished_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let book_path = dir.path().join("stencil-frames.json");
        let source = synthetic(&dir);
        let mut book = FrameBook::default();
        let entry = book
            .import_to(&source, Some(&book_path))
            .expect("the synthetic frame imports")
            .entry;
        std::fs::remove_file(&source).unwrap();
        let error = entry.artwork().expect_err("the file is gone");
        assert_eq!(error, "cannot read: the file is missing");
    }

    #[test]
    fn a_rectangle_needs_no_file() {
        let entry = rectangle();
        assert!(entry.path().is_none());
        let artwork = entry.artwork().expect("the rectangle is built");
        assert!((artwork.width_mm - 737.0).abs() < 1e-9);
        assert!((artwork.height_mm - 737.0).abs() < 1e-9);
        assert_eq!(artwork.arcs, 4);
    }

    #[test]
    fn an_import_that_cannot_be_saved_is_reported_and_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let source = synthetic(&dir);
        let book_path = dir.path().join("stencil-frames.json");
        std::fs::create_dir(book_path.with_extension("json.tmp")).unwrap();
        let mut book = FrameBook::default();
        let error = book
            .import_to(&source, Some(&book_path))
            .expect_err("the temporary cannot be written");
        assert!(!error.is_empty());
        assert!(book.frames.is_empty(), "a refused write left an entry");
    }

    #[test]
    fn a_refusal_names_the_reason() {
        let dir = tempfile::tempdir().unwrap();
        let mut book = FrameBook::default();
        let error = book
            .import_to(&dir.path().join("absent.gbr"), None)
            .expect_err("nothing is there");
        assert_eq!(error, "cannot read: the file is missing");
    }
}
