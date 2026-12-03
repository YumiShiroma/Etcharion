//! RS-274X parsing.
//!
//! The parser is deliberately lenient: a malformed command is skipped rather
//! than aborting the file, because real exports from five different CAM tools
//! disagree about the corners of the specification. Geometry that cannot be
//! modelled is counted and reported instead of silently dropped.

use std::collections::{BTreeMap, HashMap};

use etcharion_model::{Aperture, ApertureShape, Deg, Layer, Nm, ObjectKind, Point, Polarity};

use crate::GerberError;
use crate::aperture_macro::{self, MacroDef};
use crate::block::{BlockObject, BlockOpen};
use crate::commands as command;
use crate::scan::{
    contains, length, parse_f64, read_format_digits, read_number_slice, read_uint, round_mm,
    split_params,
};

mod apertures;
mod attributes;
mod objects;

pub(crate) const NM_PER_MM: i64 = 1_000_000;
const NM_PER_INCH: i64 = 25_400_000;

/// What a file contained beyond the geometry that was kept.
#[derive(Clone, Copy, Debug, Default)]
pub struct ParseStats {
    /// Primitives added to the layer.
    pub objects: usize,
    /// Aperture definitions.
    pub apertures: usize,
    /// Primitives drawn with clear polarity.
    pub clear_objects: usize,
    /// Regions a clear area opened up.
    pub clear_cut: usize,
    /// Traces and pads a clear area covers: copper the file erases and this
    /// reader keeps. A non-zero count means the layer is only partly read.
    pub clear_over_artwork: usize,
    /// Objects a step-and-repeat block copied.
    pub repeated: usize,
    /// Block apertures read.
    pub blocks: usize,
    /// Macro apertures folded into one outline ring.
    pub macro_outlines: usize,
    /// `ADD` commands naming a macro that was never defined.
    pub unknown_macros: usize,
    /// Macro primitives the evaluator does not model, such as moiré (6),
    /// thermal (7) and lower-left line (22).
    ///
    /// A pad using such a macro keeps the primitives that were understood; this
    /// count is what says its spokes or rings are missing.
    pub macro_primitives_dropped: usize,
    /// Object attribute commands with no name or no value separator.
    ///
    /// The reader is lenient like the rest of the parser: such a command is
    /// skipped and counted here rather than aborting the file.
    pub attribute_errors: usize,
    /// Files that requested step-repeat or layer transforms, which are not
    /// applied yet.
    pub unsupported_commands: usize,
    /// `D03` operations: aperture flashes, before a macro expands one.
    pub flashes: usize,
    /// `D01` operations with linear interpolation.
    pub draws: usize,
    /// `D01` operations with `G02`/`G03`.
    pub arcs: usize,
    /// `G36` blocks: region contours, before clear polarity merges them.
    ///
    /// These four count what the file *asked for*, which is what another
    /// reader's report counts. `objects` counts what the model kept: a reader
    /// that joins a run of `D01` into one polyline, or subtracts a clear pour
    /// and unions the result, ends with fewer objects than operations.
    pub regions: usize,
}

/// A parsed layer plus its statistics.
#[derive(Debug)]
pub struct Parsed {
    /// The layer, with apertures and primitives.
    pub layer: Layer,
    /// Counters for what was kept and what was skipped.
    pub stats: ParseStats,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Format {
    pub(crate) x_int: u32,
    pub(crate) x_dec: u32,
    pub(crate) y_int: u32,
    pub(crate) y_dec: u32,
    pub(crate) trailing: bool,
}

impl Default for Format {
    fn default() -> Self {
        Self {
            x_int: 4,
            x_dec: 6,
            y_int: 4,
            y_dec: 6,
            trailing: false,
        }
    }
}

/// Parses one Gerber file into a layer.
///
/// # Errors
///
/// Returns [`GerberError::Empty`] for a zero-length input. Everything else is
/// handled by skipping the offending command and counting it.
pub fn parse(name: &str, bytes: &[u8]) -> Result<Parsed, GerberError> {
    if bytes.is_empty() {
        return Err(GerberError::Empty(name.to_owned()));
    }
    let mut parser = Parser::new(name, bytes);
    parser.run();
    if let Some(error) = parser.limit.take() {
        return Err(error);
    }
    Ok(parser.finish())
}

pub(crate) struct Parser<'a> {
    bytes: &'a [u8],
    /// The name the error names; `%LN*%` may change the layer's own name.
    name: String,
    /// The first limit the file broke, reported after the lenient pass.
    pub(crate) limit: Option<GerberError>,
    index: usize,
    format: Format,
    scale: i64,
    region: bool,
    /// Arcs the contour being read followed, by the edge they start.
    contour_arcs: Vec<etcharion_model::ArcEdge>,
    interpolation: u8,
    x: i64,
    y: i64,
    aperture: u32,
    modal_op: u8,
    clear: bool,
    pub(crate) apertures: HashMap<u32, Aperture>,
    macros: HashMap<String, MacroDef>,
    contour: Vec<Point>,
    object_attributes: BTreeMap<String, String>,
    /// The id `object_attributes` was interned as, while it stays unchanged.
    ///
    /// A run of primitives under one `%TO` set shares a single attribute set,
    /// so the map is interned once per run instead of per object.
    pub(crate) attribute_code: Option<u32>,
    pub(crate) layer: Layer,
    pub(crate) stats: ParseStats,
    /// `G91` in force: coordinates are steps from the current point.
    incremental: bool,
    /// `LM`, `LR` and `LS` in force for the objects that follow.
    pub(crate) transform: crate::transform::Transform,
    /// The open `%SR…%` block, if any.
    repeat: Option<crate::transform::Repeat>,
    /// Apertures rebuilt under the transform, keyed by the original code and
    /// the transform that produced them, so a repeated flash shares one shape.
    turned: HashMap<(u32, u64), u32>,
    /// Block apertures as the objects they draw, by the D-code that flashes them.
    pub(crate) blocks: HashMap<u32, Vec<BlockObject>>,
    /// The block being read: what to restore when `%AB*%` closes it.
    pub(crate) block: Option<BlockOpen>,
    /// Next code for a transformed aperture.
    pub(crate) next_turned: u32,
}

impl<'a> Parser<'a> {
    pub(super) fn new(name: &str, bytes: &'a [u8]) -> Self {
        let (kind, side) = crate::classify(name);
        Self {
            bytes,
            name: name.to_owned(),
            limit: None,
            index: 0,
            format: Format::default(),
            scale: NM_PER_MM,
            region: false,
            contour_arcs: Vec::new(),
            interpolation: 1,
            x: 0,
            y: 0,
            aperture: 0,
            modal_op: 2,
            clear: false,
            apertures: HashMap::new(),
            macros: HashMap::new(),
            contour: Vec::new(),
            object_attributes: BTreeMap::new(),
            attribute_code: None,
            incremental: false,
            transform: crate::transform::Transform::default(),
            repeat: None,
            turned: HashMap::new(),
            blocks: HashMap::new(),
            block: None,
            next_turned: 100_000,
            layer: Layer::new(name, kind, side),
            stats: ParseStats::default(),
        }
    }

    pub(super) fn finish(mut self) -> Parsed {
        self.commit_contour();
        self.close_repeat();
        self.layer.apertures = self.apertures.into_iter().collect();
        let resolved = crate::polarity::resolve(&mut self.layer);
        self.stats.clear_cut = resolved.cut;
        self.stats.clear_over_artwork = resolved.over_artwork;
        self.stats.apertures = self.layer.apertures.len();
        self.stats.objects = self.layer.len();

        Parsed {
            layer: self.layer,
            stats: self.stats,
        }
    }

    /// Records the first count that is above a declared maximum.
    ///
    /// The pass continues so that the rest of the file is still read, but
    /// [`crate::parse`] turns the record into an error: a file above a limit is
    /// refused, not silently truncated.
    pub(super) fn refuse(&mut self, what: &'static str, value: u64, max: u64) {
        if self.limit.is_none() {
            self.limit = Some(GerberError::Limit {
                file: self.name.clone(),
                what,
                value,
                max,
            });
        }
    }

    /// Records a value the reader cannot represent, the first one only.
    pub(super) fn refuse_value(&mut self, what: &'static str) {
        if self.limit.is_none() {
            self.limit = Some(GerberError::InvalidValue {
                file: self.name.clone(),
                what,
            });
        }
    }

    /// Whether `additional` more objects still fit the object budget.
    ///
    /// Records the projected count and the cap when they do not, so [`parse`]
    /// refuses before the copies are allocated.
    pub(super) fn within_object_budget(&mut self, additional: u64) -> bool {
        let projected = (self.layer.objects.len() as u64).saturating_add(additional);
        if projected > crate::MAX_OBJECTS {
            self.refuse("objects", projected, crate::MAX_OBJECTS);
            return false;
        }
        true
    }

    /// Closes an open `%SR…%`, copying its block only when it fits the budget.
    pub(super) fn close_repeat(&mut self) {
        let Some(repeat) = self.repeat.take() else {
            return;
        };
        let block = self.layer.objects.len().saturating_sub(repeat.from) as u64;
        let copies = u64::from(repeat.across) * u64::from(repeat.down);
        let additional = block.saturating_mul(copies.saturating_sub(1));
        if !self.within_object_budget(additional) {
            return;
        }
        self.stats.repeated += repeat.apply(&mut self.layer);
    }

    pub(super) fn run(&mut self) {
        while self.index < self.bytes.len() {
            match self.bytes[self.index] {
                b'%' => self.extended_command(),
                b'\n' | b'\r' | b' ' | b'\t' => self.index += 1,
                _ => self.normal_command(),
            }
        }
    }

    pub(super) fn extended_command(&mut self) {
        let start = self.index + 1;
        let end = self.bytes[start..]
            .iter()
            .position(|&byte| byte == b'%')
            .map_or(self.bytes.len(), |offset| start + offset);
        self.index = (end + 1).min(self.bytes.len());

        let mut content = &self.bytes[start..end];
        if content.last() == Some(&b'*') {
            content = &content[..content.len() - 1];
        }

        if content.starts_with(b"FS") {
            self.parse_format(content);
        } else if content.starts_with(b"MO") {
            self.scale = if contains(content, b"IN") {
                NM_PER_INCH
            } else {
                NM_PER_MM
            };
        } else if content.starts_with(b"AD") {
            self.parse_aperture(content);
        } else if content.starts_with(b"AM") {
            self.parse_macro(content);
        } else if content.starts_with(b"TO") || content.starts_with(b"TD") {
            self.object_attribute_command(content);
        } else if let Some(body) = content.strip_prefix(b"TF.") {
            // `%TF.<key>,<value>*%` is a file attribute; the writer has to put
            // it back byte for byte, so it is kept verbatim.
            if let Some(comma) = body.iter().position(|&byte| byte == b',') {
                let (key, value) = (&body[..comma], &body[comma + 1..]);
                let key = format!(".{}", String::from_utf8_lossy(key).trim());
                let value = String::from_utf8_lossy(value).trim().to_owned();
                if !key.is_empty() && !value.is_empty() {
                    if key == ".FilePolarity" {
                        self.layer.polarity = if value == "Negative" {
                            Polarity::Negative
                        } else {
                            Polarity::Positive
                        };
                    }
                    self.layer.attributes.insert(key, value);
                }
            }
        } else if content.starts_with(b"LP") {
            self.clear = contains(content, b"C");
        } else if let Some(body) = content.strip_prefix(b"SR") {
            self.step_and_repeat(body);
        } else if let Some(body) = content.strip_prefix(b"LM") {
            self.mirror(body);
        } else if let Some(body) = content.strip_prefix(b"LR") {
            self.turn(body);
        } else if let Some(body) = content.strip_prefix(b"LS") {
            self.scale_by(body);
        } else if let Some(body) = content.strip_prefix(b"AB") {
            self.block_command(body);
        } else if let Some(body) = content.strip_prefix(b"IO") {
            // `%IO*%` is the deprecated twin of `%OF*%`: an image offset.
            self.transform.offset_x =
                command::measure(body, b'A', self.format, self.scale).unwrap_or(0);
            self.transform.offset_y =
                command::measure(body, b'B', self.format, self.scale).unwrap_or(0);
        } else if let Some(body) = content.strip_prefix(b"LN") {
            // A layer name the file states itself, which is better than the one
            // its extension suggests.
            let name = String::from_utf8_lossy(body).trim().to_owned();
            if !name.is_empty() {
                self.layer.name = name;
            }
        } else if let Some(body) = content.strip_prefix(b"IP") {
            // `%IPNEG*%` makes the whole image a negative: the data is what is
            // taken away. The layer carries that word for the renderer.
            self.layer.polarity = if contains(body, b"NEG") {
                Polarity::Negative
            } else {
                Polarity::Positive
            };
        } else if let Some(body) = content.strip_prefix(b"OF") {
            self.transform.offset_x =
                command::measure(body, b'A', self.format, self.scale).unwrap_or(0);
            self.transform.offset_y =
                command::measure(body, b'B', self.format, self.scale).unwrap_or(0);
        } else if let Some(body) = content.strip_prefix(b"SF") {
            let x = command::number(body, b'A').unwrap_or(1.0);
            let y = command::number(body, b'B').unwrap_or(1.0);
            if !x.is_finite() || !y.is_finite() || x <= 0.0 || y <= 0.0 {
                self.refuse_value("a scale factor that is not positive and finite");
            } else {
                self.transform.scale = x;
                self.transform.scale_y = y;
            }
        } else if let Some(body) = content.strip_prefix(b"MI") {
            self.transform.mirror_x = command::number(body, b'A').unwrap_or(0.0) != 0.0;
            self.transform.mirror_y = command::number(body, b'B').unwrap_or(0.0) != 0.0;
        } else if let Some(body) = content.strip_prefix(b"AS") {
            // `%ASAYBX*%` swaps the axes; `%ASAXBY*%` is the way back.
            self.transform.swap_axes = body.windows(2).any(|pair| pair == b"BX")
                && body.windows(4).any(|window| window == b"AYBX");
        } else if let Some(body) = content.strip_prefix(b"IR") {
            self.transform.rotation = command::number(body, b'R')
                .or_else(|| {
                    std::str::from_utf8(body)
                        .ok()
                        .and_then(|text| text.trim().parse::<f64>().ok())
                })
                .unwrap_or(0.0);
        }
        // TF, TA, TO and TD are X2 metadata; geometry does not depend on them.
    }
}

/// The centre an arc turns about: the start plus the I/J offsets.
///
/// The sampler and the hint must agree on it, so both call this.
fn arc_centre(x1: i64, y1: i64, i_offset: Option<i64>, j_offset: Option<i64>) -> Point {
    // Two coordinates at the `i64` limits are a hostile file, not a board; the
    // centre saturates so the hint is wrong rather than the process dead.
    Point::new(
        Nm::new(x1.saturating_add(i_offset.unwrap_or(0))),
        Nm::new(y1.saturating_add(j_offset.unwrap_or(0))),
    )
}

fn arc_polyline(
    x1: i64,
    y1: i64,
    x2: i64,
    y2: i64,
    i_offset: Option<i64>,
    j_offset: Option<i64>,
    interpolation: u8,
) -> Vec<Point> {
    let start = Point::new(Nm::new(x1), Nm::new(y1));
    let end = Point::new(Nm::new(x2), Nm::new(y2));

    // Trigonometry happens in millimetres and is rounded once at the end, so
    // the sampled points match the reference implementation.
    let x1_mm = Nm::new(x1).to_mm();
    let y1_mm = Nm::new(y1).to_mm();
    let x2_mm = Nm::new(x2).to_mm();
    let y2_mm = Nm::new(y2).to_mm();
    let centre_x = x1_mm + Nm::new(i_offset.unwrap_or(0)).to_mm();
    let centre_y = y1_mm + Nm::new(j_offset.unwrap_or(0)).to_mm();
    let radius = ((x1_mm - centre_x).powi(2) + (y1_mm - centre_y).powi(2)).sqrt();
    if radius < 1e-6 {
        return vec![start, end];
    }

    let start_angle = (y1_mm - centre_y).atan2(x1_mm - centre_x);
    let end_angle = (y2_mm - centre_y).atan2(x2_mm - centre_x);
    let tau = std::f64::consts::TAU;
    let mut sweep = if interpolation == 2 {
        (start_angle - end_angle) % tau
    } else {
        (end_angle - start_angle) % tau
    };
    if sweep.is_sign_negative() {
        sweep += tau;
    }
    if sweep.abs() < 1e-12 {
        sweep = tau;
    }

    let steps = ((sweep / (tau / 64.0)).ceil() as usize).clamp(8, 128);
    let mut points = Vec::with_capacity(steps + 1);
    points.push(start);
    for step in 1..steps {
        let angle = if interpolation == 2 {
            start_angle - sweep * step as f64 / steps as f64
        } else {
            start_angle + sweep * step as f64 / steps as f64
        };
        points.push(Point::new(
            Nm::new(round_mm(centre_x + radius * angle.cos())),
            Nm::new(round_mm(centre_y + radius * angle.sin())),
        ));
    }
    points.push(end);
    points
}
