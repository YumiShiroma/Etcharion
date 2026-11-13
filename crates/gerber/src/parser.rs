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

const NM_PER_MM: i64 = 1_000_000;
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
    Ok(parser.finish())
}

pub(crate) struct Parser<'a> {
    bytes: &'a [u8],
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
    fn new(name: &str, bytes: &'a [u8]) -> Self {
        let (kind, side) = crate::classify(name);
        Self {
            bytes,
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

    fn finish(mut self) -> Parsed {
        self.commit_contour();
        if let Some(repeat) = self.repeat.take() {
            self.stats.repeated += repeat.apply(&mut self.layer);
        }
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

    fn run(&mut self) {
        while self.index < self.bytes.len() {
            match self.bytes[self.index] {
                b'%' => self.extended_command(),
                b'\n' | b'\r' | b' ' | b'\t' => self.index += 1,
                _ => self.normal_command(),
            }
        }
    }

    fn extended_command(&mut self) {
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
        } else if let Some(body) = content.strip_prefix(b"TO.") {
            // `%TO.<key>,<value>*%` attaches to every following object until
            // `%TD*%`. The writer has to reproduce them, so they are kept.
            if let Some(comma) = body.iter().position(|&byte| byte == b',') {
                let key = format!(".{}", String::from_utf8_lossy(&body[..comma]).trim());
                let value = String::from_utf8_lossy(&body[comma + 1..])
                    .trim()
                    .to_owned();
                // An empty value is meaningful: `%TO.N,*%` means "no net".
                if !key.is_empty() {
                    self.object_attributes.insert(key, value);
                }
            }
        } else if content == b"TD" || content.starts_with(b"TD*") {
            self.object_attributes.clear();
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
            self.transform.scale = if x == 0.0 { 1.0 } else { x };
            self.transform.scale_y = if y == 0.0 { 1.0 } else { y };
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

    /// `%SRX2Y3I5J4*%` opens a repeat; a bare `%SR*%` closes it.
    fn step_and_repeat(&mut self, body: &[u8]) {
        if self.repeat.is_some() {
            let closed = self.repeat.take();
            if let Some(repeat) = closed {
                self.stats.repeated += repeat.apply(&mut self.layer);
            }
        }
        if body.is_empty() {
            return;
        }
        let across = command::integer(body, b'X').unwrap_or(1).max(1);
        let down = command::integer(body, b'Y').unwrap_or(1).max(1);
        let step_x = command::measure(body, b'I', self.format, self.scale).unwrap_or(0);
        let step_y = command::measure(body, b'J', self.format, self.scale).unwrap_or(0);
        self.repeat = Some(crate::transform::Repeat {
            from: self.layer.objects.len(),
            across,
            down,
            step_x: Nm::new(step_x),
            step_y: Nm::new(step_y),
        });
    }

    /// `%LMN*%`, `%LMX*%`, `%LMY*%` or `%LMXY*%`.
    fn mirror(&mut self, body: &[u8]) {
        self.transform.mirror_x = contains(body, b"X");
        self.transform.mirror_y = contains(body, b"Y");
    }

    /// `%LR90*%` turns the following data about the origin.
    fn turn(&mut self, body: &[u8]) {
        self.transform.rotation = std::str::from_utf8(body)
            .ok()
            .and_then(|text| text.trim().parse::<f64>().ok())
            .unwrap_or(0.0);
    }

    /// `%LS0.5*%` scales the following data; `%LS0*%` restores the scale.
    fn scale_by(&mut self, body: &[u8]) {
        let scale = std::str::from_utf8(body)
            .ok()
            .and_then(|text| text.trim().parse::<f64>().ok())
            .unwrap_or(1.0);
        let scale = if scale == 0.0 { 1.0 } else { scale };
        self.transform.scale = scale;
        self.transform.scale_y = scale;
    }

    /// The aperture a flash draws with, rebuilt when a transform is in force.
    fn flash_aperture(&mut self) -> u32 {
        if self.transform.is_identity() {
            return self.aperture;
        }
        let Some(shape) = self.apertures.get(&self.aperture).map(|a| a.shape.clone()) else {
            return self.aperture;
        };
        let key = (self.aperture, self.transform.key());
        if let Some(code) = self.turned.get(&key) {
            return *code;
        }
        let Some(turned) = self.transform.shape(&shape) else {
            self.stats.unsupported_commands += 1;
            return self.aperture;
        };
        let code = self.next_turned;
        self.next_turned += 1;
        self.turned.insert(key, code);
        self.apertures.insert(
            code,
            Aperture {
                code,
                shape: turned,
            },
        );
        code
    }

    fn parse_format(&mut self, content: &[u8]) {
        self.format.trailing = contains(content, b"T");
        let mut index = 2;
        while index < content.len() {
            match content[index] {
                b'X' => {
                    index += 1;
                    let (integer, decimal, next) = read_format_digits(content, index);
                    self.format.x_int = integer;
                    self.format.x_dec = decimal;
                    index = next;
                }
                b'Y' => {
                    index += 1;
                    let (integer, decimal, next) = read_format_digits(content, index);
                    self.format.y_int = integer;
                    self.format.y_dec = decimal;
                    index = next;
                }
                _ => index += 1,
            }
        }
    }

    fn parse_macro(&mut self, content: &[u8]) {
        let body = &content[2..];
        let name_end = body
            .iter()
            .position(|&byte| byte == b'*')
            .unwrap_or(body.len());
        let name = String::from_utf8_lossy(&body[..name_end]).trim().to_owned();
        if name.is_empty() {
            return;
        }
        let definition = aperture_macro::parse_macro(body);
        self.macros.insert(name, definition);
    }

    fn parse_aperture(&mut self, content: &[u8]) {
        let mut index = 2;
        while content.get(index) == Some(&b'D') {
            index += 1;
        }
        let Some(code) = read_uint(content, &mut index) else {
            return;
        };
        if index >= content.len() {
            return;
        }

        let name_start = index;
        while index < content.len() && content[index] != b',' && content[index] != b'*' {
            index += 1;
        }
        let name = &content[name_start..index];

        let shape = if let [shape] = name {
            let raw = split_params(&content[index.min(content.len())..]);
            match *shape {
                b'C' => ApertureShape::Circle {
                    diameter: length(&raw, 0, self.scale),
                },
                b'R' => ApertureShape::Rectangle {
                    width: length(&raw, 0, self.scale),
                    height: length(&raw, 1, self.scale),
                    rotation: etcharion_model::Deg::ZERO,
                    corner: etcharion_model::CornerStyle::Square,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: etcharion_model::Nm::ZERO,
                },
                b'O' => ApertureShape::Obround {
                    width: length(&raw, 0, self.scale),
                    height: length(&raw, 1, self.scale),
                    rotation: etcharion_model::Deg::ZERO,
                },
                b'P' => ApertureShape::Polygon {
                    diameter: length(&raw, 0, self.scale),
                    vertices: raw
                        .get(1)
                        .and_then(|field| parse_f64(field))
                        .map_or(0, |value| value.max(0.0) as u32),
                    rotation: Deg::new(
                        raw.get(2).and_then(|field| parse_f64(field)).unwrap_or(0.0),
                    ),
                },
                _ => ApertureShape::Unsupported,
            }
        } else {
            let macro_name = String::from_utf8_lossy(name).trim().to_owned();
            match self.macros.get(&macro_name) {
                Some(definition) => {
                    let params = split_params(&content[index.min(content.len())..])
                        .iter()
                        .map(|field| parse_f64(field).unwrap_or(0.0))
                        .collect::<Vec<_>>();
                    let shapes = aperture_macro::evaluate(definition, &params, self.scale);
                    let folded =
                        crate::macro_outline::normalize(&macro_name, &params, self.scale, &shapes)
                            .or_else(|| {
                                let folded = crate::macro_outline::outline(&shapes);
                                if folded.is_some() {
                                    self.stats.macro_outlines += 1;
                                }
                                folded
                            });
                    folded.unwrap_or(ApertureShape::Macro { shapes })
                }
                None => {
                    self.stats.unknown_macros += 1;
                    ApertureShape::Unsupported
                }
            }
        };

        self.apertures.insert(code, Aperture { code, shape });
    }

    fn normal_command(&mut self) {
        let start = self.index;
        let end = self.bytes[start..]
            .iter()
            .position(|&byte| byte == b'*')
            .map_or(self.bytes.len(), |offset| start + offset);
        self.index = (end + 1).min(self.bytes.len());
        let command = &self.bytes[start..end];

        if command.starts_with(b"G04") || command.is_empty() {
            return;
        }
        if command.starts_with(b"M02") || command.starts_with(b"M00") {
            self.index = self.bytes.len();
            return;
        }

        let mut x: Option<i64> = None;
        let mut y: Option<i64> = None;
        let mut i_offset: Option<i64> = None;
        let mut j_offset: Option<i64> = None;
        let mut operation: Option<u8> = None;
        let mut start_region = false;
        let mut end_region = false;
        let mut index = 0;

        while index < command.len() {
            match command[index] {
                b'G' => {
                    index += 1;
                    let Some(code) = read_uint(command, &mut index) else {
                        continue;
                    };
                    match code {
                        1..=3 => self.interpolation = code as u8,
                        36 => start_region = true,
                        37 => end_region = true,
                        // Legacy unit words: a file may say millimetres or
                        // inches here instead of in `%MO*%`.
                        70 => self.scale = NM_PER_INCH,
                        71 => self.scale = NM_PER_MM,
                        // Absolute and incremental coordinates.
                        90 => self.incremental = false,
                        91 => self.incremental = true,
                        // `G54D10` selects an aperture; the `D` branch below
                        // reads the code itself.
                        _ => {}
                    }
                }
                b'D' => {
                    index += 1;
                    let Some(code) = read_uint(command, &mut index) else {
                        continue;
                    };
                    if code >= 10 {
                        self.aperture = code;
                    } else if (1..=3).contains(&code) {
                        operation = Some(code as u8);
                    }
                }
                b'X' => {
                    index += 1;
                    let slice = read_number_slice(command, &mut index);
                    x = self.parse_coord(slice, self.format.x_int, self.format.x_dec);
                }
                b'Y' => {
                    index += 1;
                    let slice = read_number_slice(command, &mut index);
                    y = self.parse_coord(slice, self.format.y_int, self.format.y_dec);
                }
                b'I' => {
                    index += 1;
                    let slice = read_number_slice(command, &mut index);
                    i_offset = self.parse_coord(slice, self.format.x_int, self.format.x_dec);
                }
                b'J' => {
                    index += 1;
                    let slice = read_number_slice(command, &mut index);
                    j_offset = self.parse_coord(slice, self.format.y_int, self.format.y_dec);
                }
                _ => index += 1,
            }
        }

        if start_region {
            self.commit_contour();
            self.stats.regions += 1;
            self.region = true;
        }

        let op = operation.or_else(|| {
            if x.is_some() || y.is_some() {
                Some(self.modal_op)
            } else {
                None
            }
        });

        if let Some(op) = op {
            self.execute(op, x, y, i_offset, j_offset);
        }

        if end_region {
            self.commit_contour();
            self.region = false;
        }
    }

    /// Draws one flash, replaying a block aperture when the code names one.
    fn flash(&mut self, x: i64, y: i64) {
        let point = self.transform.point(Point::new(Nm::new(x), Nm::new(y)));
        if self.blocks.contains_key(&self.aperture) {
            self.replay_block(self.aperture, point);
            self.bind_attributes();
            return;
        }
        let aperture = self.flash_aperture();
        let object = self.layer.add_object_with_polarity(
            ObjectKind::Flash,
            aperture,
            Nm::ZERO,
            &[point],
            &[],
            self.clear,
        );
        if object.clear {
            self.stats.clear_objects += 1;
        }
        self.bind_attributes();
    }

    fn execute(
        &mut self,
        operation: u8,
        x: Option<i64>,
        y: Option<i64>,
        i_offset: Option<i64>,
        j_offset: Option<i64>,
    ) {
        let x1 = self.x;
        let y1 = self.y;
        // Under `G91` every coordinate is a step from the current point.
        let step = |value: Option<i64>, from: i64| {
            value.map_or(from, |value| {
                if self.incremental {
                    from + value
                } else {
                    value
                }
            })
        };
        let x2 = step(x, x1);
        let y2 = step(y, y1);

        match operation {
            2 => {
                if self.region {
                    // A contour is drawn, so the transform applies to it; the
                    // modal position stays in file coordinates.
                    let point = self.transform.point(Point::new(Nm::new(x2), Nm::new(y2)));
                    self.contour.push(point);
                }
                self.x = x2;
                self.y = y2;
                self.modal_op = 2;
            }
            3 => {
                self.stats.flashes += 1;
                self.x = x2;
                self.y = y2;
                self.modal_op = 3;
                self.flash(x2, y2);
            }
            _ => {
                let arc = self.interpolation != 1;
                if self.region {
                    if self.contour.is_empty() {
                        let point = self.transform.point(Point::new(Nm::new(x1), Nm::new(y1)));
                        self.contour.push(point);
                    }
                    if arc {
                        self.sample_arc(x1, y1, x2, y2, i_offset, j_offset);
                    } else {
                        let point = self.transform.point(Point::new(Nm::new(x2), Nm::new(y2)));
                        self.contour.push(point);
                    }
                } else {
                    if arc {
                        self.stats.arcs += 1;
                    } else {
                        self.stats.draws += 1;
                    }
                    let width = self.stroke_width();
                    let points = if arc {
                        arc_polyline(x1, y1, x2, y2, i_offset, j_offset, self.interpolation)
                    } else {
                        vec![
                            Point::new(Nm::new(x1), Nm::new(y1)),
                            Point::new(Nm::new(x2), Nm::new(y2)),
                        ]
                    };
                    let kind = if arc {
                        ObjectKind::Arc
                    } else {
                        ObjectKind::Trace
                    };
                    let points = points
                        .into_iter()
                        .map(|point| self.transform.point(point))
                        .collect::<Vec<_>>();
                    let aperture = self.aperture;
                    let object = self.layer.add_object_with_polarity(
                        kind,
                        aperture,
                        width,
                        &points,
                        &[],
                        self.clear,
                    );
                    if arc {
                        // The samples cannot say where the centre was; the hint
                        // carries it so the arc can be written out as an arc.
                        let index = self.layer.objects.len() - 1;
                        self.layer.set_arc(
                            index,
                            Some(etcharion_model::ArcSpec {
                                centre: self
                                    .transform
                                    .point(arc_centre(x1, y1, i_offset, j_offset)),
                                clockwise: self.interpolation == 2,
                            }),
                        );
                    }
                    if object.clear {
                        self.stats.clear_objects += 1;
                    }
                    self.bind_attributes();
                }
                self.x = x2;
                self.y = y2;
                self.modal_op = 1;
            }
        }
    }

    /// Interns the pending object attributes and attaches them to the object
    /// that was just added.
    fn bind_attributes(&mut self) {
        if self.object_attributes.is_empty() {
            return;
        }
        let attributes = self.object_attributes.clone();
        let id = self.layer.intern_attributes(&attributes);
        let index = self.layer.objects.len();
        self.layer.assign_attributes(index.saturating_sub(1), id);
    }

    fn stroke_width(&self) -> Nm {
        self.apertures
            .get(&self.aperture)
            .map_or(Nm::ZERO, |aperture| aperture.shape.stroke_width())
    }

    fn sample_arc(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        i_offset: Option<i64>,
        j_offset: Option<i64>,
    ) {
        // The arc starts at the point the contour has already reached, so that
        // point's index is the edge the samples belong to.
        let edge = self.contour.len() as u32 - 1;
        let points = arc_polyline(x1, y1, x2, y2, i_offset, j_offset, self.interpolation);
        self.contour.extend(points.into_iter().skip(1));
        self.contour_arcs.push(etcharion_model::ArcEdge {
            edge,
            to: self.contour.len() as u32 - 1,
            spec: etcharion_model::ArcSpec {
                centre: arc_centre(x1, y1, i_offset, j_offset),
                clockwise: self.interpolation == 2,
            },
        });
    }

    fn commit_contour(&mut self) {
        let arcs = std::mem::take(&mut self.contour_arcs);
        if self.contour.len() >= 3 {
            let points = std::mem::take(&mut self.contour);
            let object = self.layer.add_object_with_polarity(
                ObjectKind::Region,
                0,
                Nm::ZERO,
                &points,
                &[],
                self.clear,
            );
            if object.clear {
                self.stats.clear_objects += 1;
            }
            // The contour is a ring of samples; the arcs say which edges came
            // from a `G02`/`G03`, so the writer can put them back.
            self.layer
                .set_region_arcs(self.layer.objects.len() - 1, arcs);
            // Region attributes are deliberately not attached: the reference
            // reader drops X2 attributes on region contours, so keeping them
            // would make the two writers disagree on layers that mix pours and
            // pads.
        } else {
            self.contour.clear();
        }
    }

    fn parse_coord(&self, raw: &[u8], integer_digits: u32, decimal_digits: u32) -> Option<i64> {
        command::parse_coord(
            raw,
            integer_digits,
            decimal_digits,
            self.format.trailing,
            self.scale,
        )
    }
}

/// The centre an arc turns about: the start plus the I/J offsets.
///
/// The sampler and the hint must agree on it, so both call this.
fn arc_centre(x1: i64, y1: i64, i_offset: Option<i64>, j_offset: Option<i64>) -> Point {
    Point::new(
        Nm::new(x1 + i_offset.unwrap_or(0)),
        Nm::new(y1 + j_offset.unwrap_or(0)),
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
    let x1_mm = x1 as f64 / NM_PER_MM as f64;
    let y1_mm = y1 as f64 / NM_PER_MM as f64;
    let x2_mm = x2 as f64 / NM_PER_MM as f64;
    let y2_mm = y2 as f64 / NM_PER_MM as f64;
    let centre_x = x1_mm + i_offset.unwrap_or(0) as f64 / NM_PER_MM as f64;
    let centre_y = y1_mm + j_offset.unwrap_or(0) as f64 / NM_PER_MM as f64;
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

fn round_mm(x_mm: f64) -> i64 {
    let scaled = x_mm * NM_PER_MM as f64;
    if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn read_uint(bytes: &[u8], index: &mut usize) -> Option<u32> {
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

fn read_number_slice<'a>(bytes: &'a [u8], index: &mut usize) -> &'a [u8] {
    let start = *index;
    if *index < bytes.len() && bytes[*index] == b'-' {
        *index += 1;
    }
    while *index < bytes.len() && bytes[*index].is_ascii_digit() {
        *index += 1;
    }
    &bytes[start..*index]
}

fn read_format_digits(bytes: &[u8], mut index: usize) -> (u32, u32, usize) {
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

fn split_params(bytes: &[u8]) -> Vec<&[u8]> {
    bytes
        .split(|&byte| byte == b'X' || byte == b',')
        .filter(|part| !part.is_empty())
        .collect()
}

fn parse_f64(raw: &[u8]) -> Option<f64> {
    std::str::from_utf8(raw).ok()?.trim().parse().ok()
}

fn length(fields: &[&[u8]], index: usize, scale: i64) -> Nm {
    let value = fields
        .get(index)
        .and_then(|field| parse_f64(field))
        .unwrap_or(0.0);
    let scaled = value * scale as f64;
    Nm::new(if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    })
}
