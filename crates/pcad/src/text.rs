//! Drawing a P-CAD string with the model's stroke font.
//!
//! A P-CAD text record names a style, and the style names a cap height and a
//! stroke width; the glyphs themselves are strokes, which is what the model's
//! font draws. Three things come from the record itself: the angle, which is
//! stated against the board and clockwise; a mirror flag; and the justification,
//! which says which corner of the text box the point names.

use etcharion_model::{Layer, Nm, ObjectKind, Point};

/// How a string sits on its anchor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    /// The anchor is the run's left end, on its baseline.
    #[default]
    LowerLeft,
    /// Left end, vertically centred.
    Left,
    /// Centred in both directions.
    Center,
    /// Right end, vertically centred.
    Right,
    /// Left end, hanging below the anchor.
    UpperLeft,
    /// Centred horizontally, hanging below.
    UpperCenter,
    /// Right end, hanging below.
    UpperRight,
    /// Left end of a bottom-aligned run.
    LowerCenter,
    /// Right end of a bottom-aligned run.
    LowerRight,
}

impl Justify {
    /// Reads the word a record writes.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        match text {
            "Left" => Self::Left,
            "Center" => Self::Center,
            "Right" => Self::Right,
            "UpperLeft" => Self::UpperLeft,
            "UpperCenter" => Self::UpperCenter,
            "UpperRight" => Self::UpperRight,
            "LowerCenter" => Self::LowerCenter,
            "LowerRight" => Self::LowerRight,
            _ => Self::LowerLeft,
        }
    }

    /// Where the anchor sits relative to the run: `(x, y)` in nanometres.
    fn offset(self, width: f64, cap: f64) -> (f64, f64) {
        match self {
            Self::LowerLeft => (0.0, 0.0),
            Self::LowerCenter => (-width / 2.0, 0.0),
            Self::LowerRight => (-width, 0.0),
            Self::Left => (0.0, -cap / 2.0),
            Self::Center => (-width / 2.0, -cap / 2.0),
            Self::Right => (-width, -cap / 2.0),
            Self::UpperLeft => (0.0, -cap),
            Self::UpperCenter => (-width / 2.0, -cap),
            Self::UpperRight => (-width, -cap),
        }
    }
}

/// Everything a text record says besides the string.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Style {
    /// The anchor point, in nanometres.
    pub at: Point,
    /// The stated angle, clockwise.
    pub degrees: f64,
    /// Cap height.
    pub height: Nm,
    /// Stroke width.
    pub stroke: Nm,
    /// Which stroke face the style names.
    pub face: etcharion_model::stroke_font::Face,
    /// Whether the run is mirrored.
    pub mirror: bool,
    /// Which corner of the run the anchor names.
    pub justify: Justify,
    /// Whether the exporter measures the string's box with the pen in it.
    ///
    /// A designator has no box of its own, so the exporter gives it one: the
    /// ink grown by one pen on every side, and that box is what the anchor
    /// names. A caption states its own extent and is placed by that instead.
    pub pen_box: bool,
}

/// How tall a caption's capitals are drawn, as a part of the height its style
/// states.
///
/// A designator reaches 0.95 of its style; a caption of the same board reaches
/// 0.78 - `SAP223P` and `sample` at a 2.438 mm style draw 1.905 mm of ink, and
/// a laser cut number at 0.95 draws 0.75. The exporter draws everything that is
/// not a designator smaller, and this is that share of the face's ink.
pub(crate) const CAPTION: f64 = 0.78;

/// The angle a string is drawn at, never upside down.
///
/// P-CAD states a turn clockwise, and a turn past a right angle would print the
/// string inverted. The exporter turns those back by half a circle: of the test
/// board's designators, one stated at 270 is drawn at 90 and reads up the board,
/// while a caption of the same board stated at 90 is drawn at 90 as it stands.
pub(crate) fn upright(clockwise: f64) -> f64 {
    let turn = clockwise.rem_euclid(360.0);
    if turn > 90.0 && turn <= 270.0 {
        turn - 180.0
    } else {
        turn
    }
}

/// Draws `text` on `layer`, anchored at `at` and turned by `degrees`.
///
/// P-CAD states the angle clockwise, which is the way the canvas turns it too
/// once the sign is flipped; a mirrored string turns by `360 - angle` and its
/// glyphs are flipped, as the reference importer does it.
pub(crate) fn draw(layer: &mut Layer, text: &str, style: Style) {
    let Style {
        at,
        degrees,
        height,
        stroke,
        mirror,
        justify,
        face,
        pen_box,
    } = style;
    let width = etcharion_model::stroke_font::text_width(text, height, face).get() as f64;
    let (dx, dy) = justify.offset(width, height.get() as f64);
    // A designator's box is its ink grown by one pen on every side, and the
    // corner of that box goes on the anchor: the string sits one pen down and,
    // in its own frame, one pen to the left of the ink.
    let (dx, dy) = if pen_box {
        let pen = stroke.get() as f64;
        (dx - pen, dy - pen)
    } else {
        (dx, dy)
    };
    let degrees = if mirror { 360.0 - degrees } else { degrees };
    let (sin, cos) = (-degrees).to_radians().sin_cos();
    let turn = |point: Point| {
        let mut x = point.x.get() as f64 + dx;
        let y = point.y.get() as f64 + dy;
        if mirror {
            x = -x;
        }
        Point::new(
            Nm::new(at.x.get() + (x * cos - y * sin).round() as i64),
            Nm::new(at.y.get() + (x * sin + y * cos).round() as i64),
        )
    };
    for (from, to) in etcharion_model::stroke_font::text_segments(text, height, face) {
        layer.add_object(ObjectKind::Trace, 0, stroke, &[turn(from), turn(to)], &[]);
    }
}

/// A millimetre pair moved into place as a point in nanometres.
pub(crate) fn anchor(at: [f64; 2]) -> Point {
    Point::new(
        Nm::new((at[0] * 1_000_000.0).round() as i64),
        Nm::new((at[1] * 1_000_000.0).round() as i64),
    )
}
