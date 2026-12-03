//! Aperture macro parsing and evaluation.
//!
//! KiCad emits every rounded-rectangle pad as an aperture macro, so a parser
//! that treats `%AM` as opaque loses most of the copper on a modern board. This
//! module evaluates the four primitives KiCad and most other exporters use:
//! circle, outline, polygon, and the two line forms.

use etcharion_model::{Deg, MacroShape, Nm, Point};

/// One primitive line of a macro, with unevaluated expressions.
#[derive(Clone, Debug)]
pub struct Primitive {
    /// Primitive code: 1 circle, 4 outline, 5 polygon, 6 moiré, 7 thermal,
    /// 20 vector line, 21 centre line, 22 lower-left line.
    pub code: u32,
    /// Exposure expression; `0` means the primitive clears instead of adds.
    pub exposure: Expr,
    /// Parameter expressions, in file order after exposure.
    pub params: Vec<Expr>,
}

/// A macro definition: an ordered list of primitives.
#[derive(Clone, Debug, Default)]
pub struct MacroDef {
    /// Primitives in definition order.
    pub primitives: Vec<Primitive>,
    /// Primitives the evaluator does not model (anything outside the supported
    /// 1/2/4/5/6/7/20/21/22 set).
    ///
    /// Counted so the importer can report a pad that lost a primitive instead
    /// of returning a quietly smaller shape.
    pub dropped: usize,
    /// The expression budget the file broke while this macro was read, if any.
    limit: Option<Limit>,
}

/// A count above a declared maximum.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limit {
    pub(crate) what: &'static str,
    pub(crate) value: u64,
    pub(crate) max: u64,
}

/// A macro arithmetic expression.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A literal.
    Number(f64),
    /// A parameter reference, 1-based, written `$n`.
    Variable(u32),
    /// Addition.
    Add(Box<Self>, Box<Self>),
    /// Subtraction.
    Sub(Box<Self>, Box<Self>),
    /// Multiplication.
    Mul(Box<Self>, Box<Self>),
    /// Division.
    Div(Box<Self>, Box<Self>),
}

impl Expr {
    /// Evaluates the expression against a parameter list.
    #[must_use]
    pub fn eval(&self, params: &[f64]) -> f64 {
        match self {
            Self::Number(value) => *value,
            Self::Variable(index) => params
                .get(index.saturating_sub(1) as usize)
                .copied()
                .unwrap_or(0.0),
            Self::Add(left, right) => left.eval(params) + right.eval(params),
            Self::Sub(left, right) => left.eval(params) - right.eval(params),
            Self::Mul(left, right) => left.eval(params) * right.eval(params),
            Self::Div(left, right) => {
                let divisor = right.eval(params);
                if divisor.abs() < f64::EPSILON {
                    0.0
                } else {
                    left.eval(params) / divisor
                }
            }
        }
    }
}

/// Parses one `%AM<name>*<primitive>*...%` body into a definition.
///
/// The body is everything between the percent signs with the trailing `*`
/// removed. Comment lines start with `0`.
#[must_use]
pub fn parse_macro(body: &[u8]) -> MacroDef {
    // Exporters hard-wrap macro blocks, sometimes in the middle of a number.
    // Every primitive ends with `*`, so the line breaks carry no meaning and
    // are removed before the body is split.
    let mut joined = Vec::with_capacity(body.len());
    joined.extend(
        body.iter()
            .copied()
            .filter(|byte| !matches!(byte, b'\r' | b'\n')),
    );
    let mut primitives = Vec::new();
    let mut dropped = 0usize;
    let mut limit = None;
    for line in joined.split(|&byte| byte == b'*').skip(1) {
        let line = trim(line);
        if line.is_empty() || line.first() == Some(&b'0') {
            continue;
        }
        let fields = split_fields(line);
        let Some((code, rest)) = fields.split_first() else {
            continue;
        };
        let Some(code) = parse_u32(code) else {
            continue;
        };
        // Only the primitives this module evaluates are kept; anything else is
        // counted, so the importer can say a pad lost a primitive it cannot
        // draw rather than returning the rest in silence.
        if !matches!(code, 1 | 2 | 4 | 5 | 6 | 7 | 20 | 21 | 22) {
            dropped += 1;
            continue;
        }
        let Some((exposure, params)) = rest.split_first() else {
            continue;
        };
        let (exposure, mut broken) = parse_expr(exposure);
        let params = params
            .iter()
            .map(|field| {
                let (expr, field_limit) = parse_expr(field);
                if broken.is_none() {
                    broken = field_limit;
                }
                expr
            })
            .collect();
        if limit.is_none() {
            limit = broken;
        }
        primitives.push(Primitive {
            code,
            exposure,
            params,
        });
    }
    MacroDef {
        primitives,
        dropped,
        limit,
    }
}

/// Evaluates a macro into shapes relative to the flash origin.
///
/// `params` are the raw parameters from the `ADD` command, in file units.
/// `scale` converts a file unit into nanometres. Angles stay in degrees.
#[must_use]
pub fn evaluate(def: &MacroDef, params: &[f64], scale: i64) -> Vec<MacroShape> {
    // The unchecked form keeps the old signature for callers that already
    // bounded their macro; a limit yields no shapes rather than a panic.
    evaluate_checked(def, params, scale).unwrap_or_default()
}

/// Evaluates a macro, refusing a count above the reader's maximum.
pub(crate) fn evaluate_checked(
    def: &MacroDef,
    params: &[f64],
    scale: i64,
) -> Result<Vec<MacroShape>, Limit> {
    if let Some(limit) = def.limit {
        return Err(limit);
    }
    let mut shapes = Vec::new();

    for primitive in &def.primitives {
        if primitive.exposure.eval(params) == 0.0 {
            // Clear primitives inside a macro would need per-shape subtraction.
            // KiCad pads are additive; anything else is left out deliberately.
            continue;
        }

        let value = |index: usize| -> f64 {
            primitive
                .params
                .get(index)
                .map_or(0.0, |expr| expr.eval(params))
        };
        let length = |value: f64| Nm::new(to_nm(value, scale));
        let point = |x: f64, y: f64| Point::new(length(x), length(y));

        match primitive.code {
            1 => {
                shapes.push(MacroShape::Circle {
                    centre: point(value(1), value(2)),
                    diameter: length(value(0)),
                });
            }
            4 => {
                let count = macro_count(value(0))?;
                if count < 3 {
                    continue;
                }
                let mut points = Vec::with_capacity(count);
                for index in 0..count {
                    points.push(point(value(1 + index * 2), value(2 + index * 2)));
                }
                // The outline turns around the macro origin; KiCad writes a
                // free polygon's angle as the last parameter. Some exporters
                // repeat the first vertex before the angle, so the angle is
                // taken from the tail rather than from `count`.
                if primitive.params.len() > 1 + count * 2 {
                    let rotation = primitive
                        .params
                        .last()
                        .map_or(0.0, |expr| expr.eval(params));
                    rotate_point_ring(&mut points, rotation);
                }
                shapes.push(MacroShape::Polygon { points });
            }
            5 => {
                let count = macro_count(value(0))?;
                let rotation = value(4);
                shapes.push(MacroShape::Polygon {
                    points: regular_polygon(
                        point(value(1), value(2)),
                        length(value(3)),
                        count,
                        Deg::new(rotation),
                    ),
                });
            }
            20 | 2 => {
                let width = value(0);
                let start = (value(1), value(2));
                let end = (value(3), value(4));
                let dx = end.0 - start.0;
                let dy = end.1 - start.1;
                let length_units = dx.hypot(dy);
                let rotation = value(5);
                // A vector line turns around the macro origin, so its centre
                // moves with the line.
                let (centre_x, centre_y) =
                    rotate_point((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0, rotation);
                let angle = dy.atan2(dx).to_degrees() + rotation;
                shapes.push(MacroShape::Rectangle {
                    centre: point(centre_x, centre_y),
                    width: length(length_units),
                    height: length(width),
                    rotation: Deg::new(angle),
                });
            }
            21 => {
                shapes.push(MacroShape::Rectangle {
                    centre: point(value(2), value(3)),
                    width: length(value(0)),
                    height: length(value(1)),
                    rotation: Deg::new(value(4)),
                });
            }
            6 => shapes.extend(moire_shapes(primitive, params, scale)),
            7 => shapes.extend(thermal_shapes(primitive, params, scale)),
            22 => shapes.push(lower_left_shape(primitive, params, scale)),
            _ => {}
        }
    }

    Ok(shapes)
}

/// Evaluated parameters of one primitive, in file order after exposure.
fn primitive_values<'a>(primitive: &'a Primitive, params: &'a [f64]) -> impl Fn(usize) -> f64 + 'a {
    move |index| {
        primitive
            .params
            .get(index)
            .map_or(0.0, |expr| expr.eval(params))
    }
}

/// Primitive 6: concentric rings and a crosshair, both around its centre.
fn moire_shapes(primitive: &Primitive, params: &[f64], scale: i64) -> Vec<MacroShape> {
    let value = primitive_values(primitive, params);
    let length = |value: f64| Nm::new(to_nm(value, scale));
    let centre = Point::new(length(value(0)), length(value(1)));
    let rotation = value(8);
    let outer = value(2);
    let thickness = value(3);
    let gap = value(4);
    let max_rings = value(5).max(0.0).min(MAX_MOIRE_RINGS as f64) as usize;
    let ring_step = 2.0 * (gap + thickness);
    let mut shapes = Vec::new();
    for ring in 0..max_rings {
        // A ring is a stroked circle: its centre line is one thickness inside
        // the previous ring's outside.
        let diameter = outer - thickness - ring_step * ring as f64;
        if diameter <= 0.0 {
            break;
        }
        let outer_radius = (diameter + thickness) / 2.0;
        let inner_radius = (diameter - thickness) / 2.0;
        if inner_radius <= 0.0 {
            shapes.push(MacroShape::Circle {
                centre,
                diameter: length(outer_radius * 2.0),
            });
        } else {
            shapes.push(MacroShape::Polygon {
                points: centred_ring(centre, outer_radius, inner_radius, scale),
            });
        }
    }
    let cross_thickness = value(6);
    let cross_length = value(7);
    if cross_thickness > 0.0 && cross_length > 0.0 {
        for (width, height) in [
            (cross_length, cross_thickness),
            (cross_thickness, cross_length),
        ] {
            shapes.push(MacroShape::Rectangle {
                centre,
                width: length(width),
                height: length(height),
                rotation: Deg::new(rotation),
            });
        }
    }
    shapes
}

/// Primitive 7: four filled wedges, separated by the gap the file states.
fn thermal_shapes(primitive: &Primitive, params: &[f64], scale: i64) -> Vec<MacroShape> {
    let value = primitive_values(primitive, params);
    let length = |value: f64| Nm::new(to_nm(value, scale));
    let centre = Point::new(length(value(0)), length(value(1)));
    let outer = value(2);
    let inner = value(3);
    let thickness = value(4);
    if !(outer > inner && inner > 0.0 && thickness > 0.0 && thickness < inner) {
        return Vec::new();
    }
    thermal_spokes(centre, outer, inner, thickness, value(5), scale)
}

/// Primitive 22: a rectangle that starts at its lower-left corner and turns
/// about the macro origin.
fn lower_left_shape(primitive: &Primitive, params: &[f64], scale: i64) -> MacroShape {
    let value = primitive_values(primitive, params);
    let length = |value: f64| Nm::new(to_nm(value, scale));
    let width = value(0);
    let height = value(1);
    let (centre_x, centre_y) =
        rotate_point(value(2) + width / 2.0, value(3) + height / 2.0, value(4));
    MacroShape::Rectangle {
        centre: Point::new(length(centre_x), length(centre_y)),
        width: length(width),
        height: length(height),
        rotation: Deg::new(value(4)),
    }
}

/// The most rings a moiré may draw, so a hostile ring count cannot explode.
const MAX_MOIRE_RINGS: usize = 64;

/// A point at `radius` and `angle` around the macro origin, in file units.
fn point_on(radius: f64, angle: f64, scale: i64) -> Point {
    Point::new(
        Nm::new(to_nm(radius * angle.cos(), scale)),
        Nm::new(to_nm(radius * angle.sin(), scale)),
    )
}

/// Samples an arc around the macro origin with the shared sampler.
fn arc_points(radius: f64, start: f64, end: f64, clockwise: bool, scale: i64) -> Vec<Point> {
    etcharion_model::arc_geometry::sample(
        Point::ORIGIN,
        point_on(radius, start, scale),
        point_on(radius, end, scale),
        clockwise,
    )
}

/// A ring as one polygon: the outer circle and the inner circle walked back.
///
/// A macro shape has no hole of its own, so the band is a single contour that
/// turns around the outside, steps in at the same angle and turns back around
/// the inside. The seam is zero-width, and the filled area is the ring.
fn centred_ring(centre: Point, outer: f64, inner: f64, scale: i64) -> Vec<Point> {
    let mut points = arc_points(outer, 0.0, std::f64::consts::TAU, false, scale);
    // The full-circle sample repeats its first point at the end; the seam is
    // made by the inner contour instead.
    points.pop();
    points.extend(arc_points(inner, 0.0, std::f64::consts::TAU, true, scale));
    for point in &mut points {
        *point = Point::new(point.x + centre.x, point.y + centre.y);
    }
    points
}

/// The four filled wedges of a thermal: an inner arc, the matching outer arc,
/// and the gap between spokes left by the narrower inner arc.
fn thermal_spokes(
    centre: Point,
    outer: f64,
    inner: f64,
    thickness: f64,
    rotation: f64,
    scale: i64,
) -> Vec<MacroShape> {
    let inner_radius = inner / 2.0;
    let outer_radius = outer / 2.0;
    let inner_angle = (thickness / inner).clamp(-1.0, 1.0).asin();
    let outer_angle = (thickness / outer).clamp(-1.0, 1.0).asin();
    let quarter = std::f64::consts::FRAC_PI_2;
    let rotation = rotation.to_radians();
    let mut shapes = Vec::new();
    for quadrant in 0..4 {
        let base = rotation + quarter * quadrant as f64;
        let mut points = arc_points(
            inner_radius,
            base + inner_angle,
            base + quarter - inner_angle,
            false,
            scale,
        );
        points.extend(arc_points(
            outer_radius,
            base + quarter - outer_angle,
            base + outer_angle,
            true,
            scale,
        ));
        for point in &mut points {
            *point = Point::new(point.x + centre.x, point.y + centre.y);
        }
        shapes.push(MacroShape::Polygon { points });
    }
    shapes
}

/// A polygon vertex count, refused above [`crate::MAX_POLYGON_VERTICES`].
fn macro_count(value: f64) -> Result<usize, Limit> {
    let count = value.max(0.0);
    if !count.is_finite() || count > crate::MAX_POLYGON_VERTICES as f64 {
        return Err(Limit {
            what: "macro polygon vertices",
            value: if count.is_finite() {
                count as u64
            } else {
                u64::MAX
            },
            max: crate::MAX_POLYGON_VERTICES,
        });
    }
    Ok(count as usize)
}

/// Turns a point around the macro origin, in degrees.
fn rotate_point(x: f64, y: f64, degrees: f64) -> (f64, f64) {
    if degrees == 0.0 {
        return (x, y);
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

/// Turns a point ring around the macro origin.
fn rotate_point_ring(points: &mut [Point], degrees: f64) {
    if degrees == 0.0 {
        return;
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    for point in points {
        let x = point.x.get() as f64;
        let y = point.y.get() as f64;
        *point = Point::new(
            Nm::new((x * cos - y * sin).round() as i64),
            Nm::new((x * sin + y * cos).round() as i64),
        );
    }
}

fn regular_polygon(centre: Point, diameter: Nm, count: usize, rotation: Deg) -> Vec<Point> {
    if count < 3 {
        return Vec::new();
    }
    let radius = diameter.get() as f64 / 2.0;
    let start = rotation.get().to_radians();
    (0..count)
        .map(|index| {
            let angle = start + std::f64::consts::TAU * index as f64 / count as f64;
            Point::new(
                Nm::new(centre.x.get() + (radius * angle.cos()).round() as i64),
                Nm::new(centre.y.get() + (radius * angle.sin()).round() as i64),
            )
        })
        .collect()
}

fn to_nm(value: f64, scale: i64) -> i64 {
    let scaled = value * scale as f64;
    if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    }
}

fn trim(bytes: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    &bytes[start..end]
}

fn split_fields(line: &[u8]) -> Vec<&[u8]> {
    line.split(|&byte| byte == b',')
        .map(trim)
        .filter(|field| !field.is_empty())
        .collect()
}

fn parse_u32(raw: &[u8]) -> Option<u32> {
    std::str::from_utf8(raw).ok()?.trim().parse().ok()
}

fn parse_expr(raw: &[u8]) -> (Expr, Option<Limit>) {
    let mut parser = ExprParser {
        bytes: raw,
        index: 0,
        depth: 0,
        nodes: 0,
        limit: None,
    };
    let expr = parser.expression();
    (expr, parser.limit)
}

struct ExprParser<'a> {
    bytes: &'a [u8],
    index: usize,
    depth: usize,
    nodes: usize,
    limit: Option<Limit>,
}

impl ExprParser<'_> {
    fn expression(&mut self) -> Expr {
        let mut left = self.term();
        loop {
            if self.limit.is_some() {
                return left;
            }
            self.skip_space();
            match self.peek() {
                Some(b'+') => {
                    self.index += 1;
                    let right = self.term();
                    left = self.node(Expr::Add(Box::new(left), Box::new(right)));
                }
                Some(b'-') => {
                    self.index += 1;
                    let right = self.term();
                    left = self.node(Expr::Sub(Box::new(left), Box::new(right)));
                }
                _ => return left,
            }
        }
    }

    fn term(&mut self) -> Expr {
        let mut left = self.factor();
        loop {
            if self.limit.is_some() {
                return left;
            }
            self.skip_space();
            match self.peek() {
                // Gerber writes multiplication as `x`, and exporters also use `*`.
                Some(b'x' | b'X' | b'*') => {
                    self.index += 1;
                    let right = self.factor();
                    left = self.node(Expr::Mul(Box::new(left), Box::new(right)));
                }
                Some(b'/') => {
                    self.index += 1;
                    let right = self.factor();
                    left = self.node(Expr::Div(Box::new(left), Box::new(right)));
                }
                _ => return left,
            }
        }
    }

    fn factor(&mut self) -> Expr {
        self.skip_space();
        match self.peek() {
            Some(b'-') => {
                if self.depth >= crate::MAX_EXPR_DEPTH {
                    self.refuse("macro expression depth", crate::MAX_EXPR_DEPTH);
                    self.index += 1;
                    return Expr::Number(0.0);
                }
                self.depth += 1;
                self.index += 1;
                let inner = self.factor();
                self.depth -= 1;
                self.node(Expr::Sub(Box::new(Expr::Number(0.0)), Box::new(inner)))
            }
            Some(b'+') => {
                if self.depth >= crate::MAX_EXPR_DEPTH {
                    self.refuse("macro expression depth", crate::MAX_EXPR_DEPTH);
                    self.index += 1;
                    return Expr::Number(0.0);
                }
                self.depth += 1;
                self.index += 1;
                let inner = self.factor();
                self.depth -= 1;
                inner
            }
            Some(b'(') => {
                if self.depth >= crate::MAX_EXPR_DEPTH {
                    self.refuse("macro expression depth", crate::MAX_EXPR_DEPTH);
                    self.index += 1;
                    return Expr::Number(0.0);
                }
                self.depth += 1;
                self.index += 1;
                let inner = self.expression();
                self.depth -= 1;
                self.skip_space();
                if self.peek() == Some(b')') {
                    self.index += 1;
                }
                inner
            }
            Some(b'$') => {
                self.index += 1;
                let start = self.index;
                while matches!(self.peek(), Some(byte) if byte.is_ascii_digit()) {
                    self.index += 1;
                }
                let index = std::str::from_utf8(&self.bytes[start..self.index])
                    .ok()
                    .and_then(|text| text.parse::<u32>().ok())
                    .unwrap_or(0);
                Expr::Variable(index)
            }
            _ => {
                let start = self.index;
                while matches!(self.peek(), Some(byte) if byte.is_ascii_digit() || byte == b'.') {
                    self.index += 1;
                }
                let text = std::str::from_utf8(&self.bytes[start..self.index]).unwrap_or("0");
                Expr::Number(text.parse().unwrap_or(0.0))
            }
        }
    }

    /// Counts one operator node; past the budget it stops building the tree so
    /// that evaluation cannot recurse further than the budget allows.
    fn node(&mut self, expr: Expr) -> Expr {
        self.nodes += 1;
        if self.nodes > crate::MAX_EXPR_NODES {
            self.refuse("macro expression nodes", crate::MAX_EXPR_NODES);
            return Expr::Number(0.0);
        }
        expr
    }

    fn refuse(&mut self, what: &'static str, max: usize) {
        if self.limit.is_none() {
            self.limit = Some(Limit {
                what,
                value: (self.depth + 1).max(self.nodes) as u64,
                max: max as u64,
            });
        }
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(byte) if byte.is_ascii_whitespace()) {
            self.index += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.index).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROUND_RECT: &[u8] = b"RoundRect*0 Rectangle with rounded corners*0 $1 Rounding radius*\
1,1,$1+$1,$2,$3*4,1,4,$2,$3,$4,$5,$6,$7,$8,$9,$2,$3,0*";

    #[test]
    fn round_rect_evaluates_to_a_body_and_corners() {
        let definition = parse_macro(ROUND_RECT);
        assert_eq!(definition.primitives.len(), 2);

        let params = [0.3, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0];
        let shapes = evaluate(&definition, &params, 1_000_000);
        assert_eq!(shapes.len(), 2);
        match &shapes[0] {
            MacroShape::Circle { diameter, .. } => {
                assert_eq!(diameter.get(), 600_000);
            }
            other => panic!("expected a circle, got {other:?}"),
        }
        match &shapes[1] {
            MacroShape::Polygon { points } => assert_eq!(points.len(), 4),
            other => panic!("expected a polygon, got {other:?}"),
        }
    }

    #[test]
    fn expressions_respect_precedence() {
        let expr = parse_expr(b"$1+$2x3").0;
        assert_eq!(expr.eval(&[1.0, 2.0]), 7.0);

        let expr = parse_expr(b"($1+$2)x2").0;
        assert_eq!(expr.eval(&[1.0, 2.0]), 6.0);

        let expr = parse_expr(b"-1.5").0;
        assert_eq!(expr.eval(&[]), -1.5);
    }

    #[test]
    fn division_by_zero_is_not_a_panic() {
        assert_eq!(parse_expr(b"1/0").0.eval(&[]), 0.0);
    }

    #[test]
    fn an_outline_turns_around_the_macro_origin() {
        // A diamond pointing right; 90 degrees puts it at the top.
        let body = b"Poly*4,1,4,1,0,0,1,-1,0,0,-1,90*";
        let definition = parse_macro(body);
        let shapes = evaluate(&definition, &[], 1_000_000);
        let MacroShape::Polygon { points } = &shapes[0] else {
            panic!("expected a polygon, got {shapes:?}");
        };
        assert_eq!(points[0], Point::new(Nm::new(0), Nm::new(1_000_000)));
        assert_eq!(points[1], Point::new(Nm::new(-1_000_000), Nm::new(0)));
    }

    #[test]
    fn a_free_polygon_angle_is_the_last_parameter() {
        // KiCad repeats the first vertex before the angle, so the angle sits
        // one pair past the declared vertex count.
        let body = b"Free*4,1,4,1,0,0,1,-1,0,0,-1,1,0,90*";
        let definition = parse_macro(body);
        let shapes = evaluate(&definition, &[], 1_000_000);
        let MacroShape::Polygon { points } = &shapes[0] else {
            panic!("expected a polygon, got {shapes:?}");
        };
        assert_eq!(points[0], Point::new(Nm::new(0), Nm::new(1_000_000)));
        assert_eq!(points[1], Point::new(Nm::new(-1_000_000), Nm::new(0)));
    }

    #[test]
    fn a_hard_wrapped_outline_keeps_every_point() {
        let body = b"Poly*4,1,4,1,\n0,0,1,-1,\n0,0,-1,0*";
        let definition = parse_macro(body);
        let shapes = evaluate(&definition, &[], 1_000_000);
        let MacroShape::Polygon { points } = &shapes[0] else {
            panic!("expected a polygon, got {shapes:?}");
        };
        assert_eq!(points.len(), 4);
        assert_eq!(points[3], Point::new(Nm::new(0), Nm::new(-1_000_000)));
    }

    #[test]
    fn a_vector_line_turns_around_the_macro_origin() {
        let body = b"Line*20,1,0.1,1,0,3,0,90*";
        let definition = parse_macro(body);
        let shapes = evaluate(&definition, &[], 1_000_000);
        let MacroShape::Rectangle {
            centre,
            rotation,
            width,
            ..
        } = &shapes[0]
        else {
            panic!("expected a rectangle, got {shapes:?}");
        };
        // The centre (2, 0) moves to (0, 2), the direction turns with it.
        assert_eq!(*centre, Point::new(Nm::new(0), Nm::new(2_000_000)));
        assert_eq!(rotation.get(), 90.0);
        assert_eq!(width.get(), 2_000_000);
    }

    #[test]
    fn a_nine_parameter_round_rect_is_not_rotated_by_its_last_corner() {
        use etcharion_model::ApertureShape;
        // The fixture is a radius and four corners; the ninth number is the
        // fourth corner's y. Reading it as an angle turned every KiCad rounded
        // pad by about a degree.
        let definition = parse_macro(ROUND_RECT);
        let params = [0.3, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0];
        let shapes = evaluate(&definition, &params, 1_000_000);
        let folded = crate::macro_outline::normalize("RoundRect", &params, 1_000_000, &shapes)
            .expect("the macro reduces to a rounded rectangle");
        let ApertureShape::RoundedRectangle {
            width,
            height,
            rotation,
            ..
        } = folded
        else {
            panic!("expected a rounded rectangle, got {folded:?}");
        };
        assert_eq!(rotation.get(), 0.0, "a corner is not an angle");
        assert_eq!(width.get(), 2_600_000);
        assert_eq!(height.get(), 2_600_000);
        let ring = ApertureShape::RoundedRectangle {
            width,
            height,
            radius: Nm::new(300_000),
            rotation,
        }
        .outline()
        .expect("the rounded rectangle has an outline");
        for point in &ring[0] {
            assert!(point.x.get().abs() <= 1_300_000);
            assert!(point.y.get().abs() <= 1_300_000);
        }
        let widest = ring[0].iter().map(|point| point.x.get()).max().unwrap();
        assert!(
            (widest - 1_300_000).abs() <= 1_000,
            "the corner is at 1.3 mm, not turned away: {widest}"
        );
    }

    #[test]
    fn comments_and_unknown_primitives_are_skipped() {
        let definition = parse_macro(b"M*0 comment*3,1,1*1,1,1,0,0*");
        assert_eq!(definition.primitives.len(), 1);
        assert_eq!(definition.primitives[0].code, 1);
        assert_eq!(definition.dropped, 1, "the unknown primitive is counted");
    }

    #[test]
    fn a_moire_has_its_rings_and_a_crosshair() {
        // outer 4, ring 0.2, gap 0.2, two rings, crosshair 0.1 by 2.
        let definition = parse_macro(b"M*6,1,0,0,4,0.2,0.2,2,0.1,2,0*");
        assert_eq!(definition.dropped, 0);
        let shapes = evaluate(&definition, &[], 1_000_000);
        let rings = shapes
            .iter()
            .filter(|shape| matches!(shape, MacroShape::Polygon { .. }))
            .count();
        let lines = shapes
            .iter()
            .filter(|shape| matches!(shape, MacroShape::Rectangle { .. }))
            .count();
        assert_eq!(rings, 2, "one band per ring");
        assert_eq!(lines, 2, "the crosshair has two arms");
    }

    #[test]
    fn a_thermal_has_its_four_spokes() {
        // outer 2, inner 1, gap 0.2, no rotation.
        let definition = parse_macro(b"M*7,1,0,0,2,1,0.2,0*");
        assert_eq!(definition.dropped, 0);
        let shapes = evaluate(&definition, &[], 1_000_000);
        assert_eq!(shapes.len(), 4, "one wedge per quadrant");
        for shape in &shapes {
            let MacroShape::Polygon { points } = shape else {
                panic!("a spoke is a polygon, got {shape:?}");
            };
            assert!(points.len() > 4, "the arcs are sampled");
        }
    }

    #[test]
    fn a_lower_left_line_starts_at_its_lower_left_corner() {
        // width 1, height 0.5 from (2,3), no rotation.
        let definition = parse_macro(b"M*22,1,1,0.5,2,3,0*");
        assert_eq!(definition.dropped, 0);
        let shapes = evaluate(&definition, &[], 1_000_000);
        let MacroShape::Rectangle {
            centre,
            width,
            height,
            rotation,
        } = &shapes[0]
        else {
            panic!("expected a rectangle, got {shapes:?}");
        };
        assert_eq!(*centre, Point::new(Nm::new(2_500_000), Nm::new(3_250_000)));
        assert_eq!(width.get(), 1_000_000);
        assert_eq!(height.get(), 500_000);
        assert_eq!(rotation.get(), 0.0);
    }
}
