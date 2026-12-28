//! The object state machine: commands, flashes and contours.

use super::*;

impl<'a> Parser<'a> {
    /// `%SRX2Y3I5J4*%` opens a repeat; a bare `%SR*%` closes it.
    pub(super) fn step_and_repeat(&mut self, body: &[u8]) {
        if self.repeat.is_some() {
            self.close_repeat();
        }
        if body.is_empty() {
            return;
        }
        let across = command::integer(body, b'X').unwrap_or(1).max(1);
        let down = command::integer(body, b'Y').unwrap_or(1).max(1);
        let copies = u64::from(across) * u64::from(down);
        if across > crate::MAX_REPEAT_AXIS
            || down > crate::MAX_REPEAT_AXIS
            || copies > crate::MAX_REPEAT_COPIES
        {
            self.refuse("step-and-repeat copies", copies, crate::MAX_REPEAT_COPIES);
            return;
        }
        let step_x =
            command::measure(body, b'I', self.format, command::Axis::X, self.scale).unwrap_or(0);
        let step_y =
            command::measure(body, b'J', self.format, command::Axis::Y, self.scale).unwrap_or(0);
        self.repeat = Some(crate::transform::Repeat {
            from: self.layer.objects.len(),
            across,
            down,
            step_x: Nm::new(step_x),
            step_y: Nm::new(step_y),
        });
    }

    /// `%LMN*%`, `%LMX*%`, `%LMY*%` or `%LMXY*%`.
    pub(super) fn mirror(&mut self, body: &[u8]) {
        self.aperture_transform.mirror_x = contains(body, b"X");
        self.aperture_transform.mirror_y = contains(body, b"Y");
    }

    /// `%LR90*%` turns the following data about the origin.
    pub(super) fn turn(&mut self, body: &[u8]) {
        self.aperture_transform.rotation = std::str::from_utf8(body)
            .ok()
            .and_then(|text| text.trim().parse::<f64>().ok())
            .unwrap_or(0.0);
    }

    /// `%LS0.5*%` scales the following data; `%LS0*%` restores the scale.
    pub(super) fn scale_by(&mut self, body: &[u8]) {
        let scale = std::str::from_utf8(body)
            .ok()
            .and_then(|text| text.trim().parse::<f64>().ok())
            .unwrap_or(1.0);
        // `LS` is a positive factor; zero, a negative value, NaN or infinity
        // would mirror or place the image at an absurd coordinate and still
        // report success, so the file is refused instead.
        if !scale.is_finite() || scale <= 0.0 {
            self.refuse_value("a scale factor that is not positive and finite");
            return;
        }
        self.aperture_transform.scale = scale;
        self.aperture_transform.scale_y = scale;
    }

    pub(super) fn normal_command(&mut self) {
        let start = self.index;
        let end = self.bytes[start..]
            .iter()
            .position(|&byte| byte == b'*')
            .map_or(self.bytes.len(), |offset| start + offset);
        self.index = (end + 1).min(self.bytes.len());
        let command = &self.bytes[start..end];

        if let Some(comment) = command.strip_prefix(b"G04") {
            self.file_comment(comment);
            return;
        }
        if command.is_empty() {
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

    /// Reads the exporter comment that names a layer's copper stack position.
    fn file_comment(&mut self, body: &[u8]) {
        let text = String::from_utf8_lossy(body);
        if let Some(value) = text
            .split_whitespace()
            .find_map(|token| token.strip_prefix("Layer_Physical_Order="))
            && let Ok(order) = value.parse::<u16>()
        {
            self.layer.physical_order = Some(order);
        }
    }

    /// Draws one flash, replaying a block aperture when the code names one.
    pub(super) fn flash(&mut self, x: i64, y: i64) {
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

    pub(super) fn execute(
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
                    from.saturating_add(value)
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
                    let draw = Draw {
                        arc,
                        x1,
                        y1,
                        x2,
                        y2,
                        i_offset,
                        j_offset,
                    };
                    if !self.swept_region(draw) {
                        self.trace_object(draw);
                    }
                }
                self.x = x2;
                self.y = y2;
                self.modal_op = 1;
            }
        }
    }

    pub(super) fn stroke_width(&self) -> Nm {
        let base = self
            .apertures
            .get(&self.aperture)
            .map_or(Nm::ZERO, |aperture| aperture.shape.stroke_width());
        let factor = self.aperture_transform.scale * self.transform.scale;
        if !factor.is_finite() || factor <= 0.0 {
            return Nm::ZERO;
        }
        Nm::new((base.get() as f64 * factor).round() as i64)
    }

    /// Emits the region a non-circular aperture sweeps along a draw.
    ///
    /// A rectangle, rounded rectangle, obround, polygon or outline aperture
    /// dragged from one point to another covers the convex hull of its ring at
    /// both ends. A circle keeps the trace path: its width says the same thing
    /// without expanding the object into a polygon. An arc is sampled along its
    /// path and hulled with the ring at each sample, an approximation that
    /// leans outward of the curve.
    fn swept_region(&mut self, draw: Draw) -> bool {
        let Draw {
            arc,
            x1,
            y1,
            x2,
            y2,
            i_offset,
            j_offset,
        } = draw;
        let Some(shape) = self
            .apertures
            .get(&self.aperture)
            .map(|aperture| &aperture.shape)
        else {
            return false;
        };
        if matches!(shape, ApertureShape::Circle { .. }) {
            return false;
        }
        let oriented = if self.aperture_transform.is_identity() {
            shape.clone()
        } else {
            let Some(oriented) = self.aperture_transform.shape(shape) else {
                return false;
            };
            oriented
        };
        let Some(rings) = oriented.outline() else {
            return false;
        };
        let path = if arc {
            arc_polyline(x1, y1, x2, y2, i_offset, j_offset, self.interpolation)
        } else if x1 == x2 && y1 == y2 {
            vec![Point::new(Nm::new(x1), Nm::new(y1))]
        } else {
            vec![
                Point::new(Nm::new(x1), Nm::new(y1)),
                Point::new(Nm::new(x2), Nm::new(y2)),
            ]
        };
        let mut cloud = Vec::new();
        for at in &path {
            for ring in &rings {
                for point in ring {
                    cloud.push(Point::new(
                        Nm::new(at.x.get().saturating_add(point.x.get())),
                        Nm::new(at.y.get().saturating_add(point.y.get())),
                    ));
                }
            }
        }
        let hull = convex_hull(&cloud);
        if hull.len() < 3 {
            return false;
        }
        let points = hull
            .into_iter()
            .map(|point| self.transform.point(point))
            .collect::<Vec<_>>();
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
        self.bind_attributes();
        true
    }

    /// Emits the trace or arc a circular or unsupported aperture draws.
    fn trace_object(&mut self, draw: Draw) {
        let Draw {
            arc,
            x1,
            y1,
            x2,
            y2,
            i_offset,
            j_offset,
        } = draw;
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
        let object =
            self.layer
                .add_object_with_polarity(kind, aperture, width, &points, &[], self.clear);
        if arc {
            // The samples cannot say where the centre was; the hint carries it
            // so the arc can be written out as an arc.
            let index = self.layer.objects.len() - 1;
            self.layer.set_arc(
                index,
                Some(etcharion_model::ArcSpec {
                    centre: self.transform.point(arc_centre(x1, y1, i_offset, j_offset)),
                    clockwise: self.interpolation == 2,
                }),
            );
        }
        if object.clear {
            self.stats.clear_objects += 1;
        }
        self.bind_attributes();
    }

    pub(super) fn sample_arc(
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

    pub(super) fn commit_contour(&mut self) {
        let mut arcs = std::mem::take(&mut self.contour_arcs);
        if self.contour.len() >= 3 {
            let points = std::mem::take(&mut self.contour);
            let (points, holes) = match etcharion_model::geometry::split_fractured_ring(&points) {
                Some((outer, holes)) => {
                    // The split dropped the slit vertices and moved the holes
                    // to their own rings; old sample indices no longer fit.
                    arcs.clear();
                    (outer, holes)
                }
                None => (points, Vec::new()),
            };
            let hole_refs = holes.iter().map(Vec::as_slice).collect::<Vec<_>>();
            let object = self.layer.add_object_with_polarity(
                ObjectKind::Region,
                0,
                Nm::ZERO,
                &points,
                &hole_refs,
                self.clear,
            );
            if object.clear {
                self.stats.clear_objects += 1;
            }
            // The contour is a ring of samples; the arcs say which edges came
            // from a `G02`/`G03`, so the writer can put them back.
            self.layer
                .set_region_arcs(self.layer.objects.len() - 1, arcs);
            // A region is an object like any other, and the spec attaches the
            // object attributes in force at `G36` to it. Keeping a `%TO.N` here
            // is what lets a pour carry a file-stated net.
            self.bind_attributes();
        } else {
            self.contour.clear();
        }
    }

    pub(super) fn parse_coord(
        &self,
        raw: &[u8],
        integer_digits: u32,
        decimal_digits: u32,
    ) -> Option<i64> {
        command::parse_coord(
            raw,
            integer_digits,
            decimal_digits,
            self.format.trailing,
            self.scale,
        )
    }
}

/// The convex hull of a point cloud, counter-clockwise without a repeated
/// first point. Collinear points along an edge are dropped.
fn convex_hull(points: &[Point]) -> Vec<Point> {
    let mut sorted = points.to_vec();
    sorted.sort_unstable_by_key(|point| (point.x.get(), point.y.get()));
    sorted.dedup_by(|left, right| left.x == right.x && left.y == right.y);
    if sorted.len() < 3 {
        return sorted;
    }
    let cross = |origin: Point, a: Point, b: Point| -> i128 {
        (i128::from(a.x.get()) - i128::from(origin.x.get()))
            * (i128::from(b.y.get()) - i128::from(origin.y.get()))
            - (i128::from(a.y.get()) - i128::from(origin.y.get()))
                * (i128::from(b.x.get()) - i128::from(origin.x.get()))
    };
    let mut lower: Vec<Point> = Vec::new();
    for &point in &sorted {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], point) <= 0
        {
            lower.pop();
        }
        lower.push(point);
    }
    let mut upper: Vec<Point> = Vec::new();
    for &point in sorted.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], point) <= 0
        {
            upper.pop();
        }
        upper.push(point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// One draw operation, in file coordinates before the image transform.
#[derive(Clone, Copy)]
pub(super) struct Draw {
    arc: bool,
    x1: i64,
    y1: i64,
    x2: i64,
    y2: i64,
    i_offset: Option<i64>,
    j_offset: Option<i64>,
}
