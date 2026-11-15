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
    /// The box the anchor names.
    pub anchoring: Anchoring,
}

/// The box the anchor names, measured along the string and across it.
///
/// A designator has no box of its own, so the exporter gives it one: the ink
/// grown by one pen on every side. A caption states its own extent, and that
/// extent is the box - which is why a caption's capitals hang from the bottom
/// of a box much taller than they are.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) enum Anchoring {
    /// The string's own ink.
    #[default]
    Ink,
    /// The ink grown by one pen on every side.
    Pen,
    /// A box the record states.
    Extent {
        /// The box's length along the string.
        width: Nm,
        /// The box's height across it.
        height: Nm,
    },
}

impl Anchoring {
    /// The box a record states, or `absent` when it states none.
    ///
    /// A box needs both sides: a record that states a height and no width has
    /// no box to anchor by, and the fallback keeps the height from being used
    /// for one.
    pub(crate) fn from_extent(stated: Option<[f64; 2]>, absent: Self) -> Self {
        match stated {
            Some([width, height]) if width > 0.0 && height > 0.0 => Self::Extent {
                width: millimetres(width),
                height: millimetres(height),
            },
            _ => absent,
        }
    }
}

/// How tall a caption's capitals are drawn, as a part of the height its style
/// states, when the record states no extent of its own.
///
/// The styles share a face but not a scale: a designator reaches 0.95 of its
/// style, and a string inside a footprint reaches about 0.7.
pub(crate) const CAPTION: f64 = 0.66;

/// How tall a caption's capitals are drawn.
///
/// A caption states the box it occupies, and the exporter draws the capitals
/// at half the box's height: `SAP223P` states 4.115 mm and is drawn with a
/// 2.057 mm cap, `Maxicom` states 4.522 mm and with 2.261 mm.
pub(crate) fn caption_height(style: Nm, stated: Option<[f64; 2]>) -> Nm {
    match Anchoring::from_extent(stated, Anchoring::Ink) {
        Anchoring::Extent { height, .. } => Nm::new((height.get() as f64 / 2.0).round() as i64),
        _ => Nm::new((style.get() as f64 * CAPTION).round() as i64),
    }
}

/// A millimetre length in nanometres.
pub(crate) fn millimetres(value: f64) -> Nm {
    Nm::new((value * 1_000_000.0).round() as i64)
}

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
        anchoring,
    } = style;
    let ink = etcharion_model::stroke_font::text_width(text, height, face).get() as f64;
    // The exporter sets a designator's anchor one pen outside its ink: drawn in
    // its own frame, the string sits one pen down and one pen to the left of
    // the point the record names. Measured from the export, not argued: see
    // `a_designator_sits_one_pen_from_its_anchor`.
    let (width, cap, shift) = match anchoring {
        Anchoring::Ink => (ink, height.get() as f64, 0.0),
        Anchoring::Pen => (ink, height.get() as f64, stroke.get() as f64),
        Anchoring::Extent { width, height } => (width.get() as f64, height.get() as f64, 0.0),
    };
    let (dx, dy) = justify.offset(width, cap);
    let (dx, dy) = (dx - shift, dy - shift);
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

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Layer, LayerKind, LayerSide};

    fn drawn(text: &str, anchoring: Anchoring) -> [f64; 4] {
        let mut layer = Layer::new("t", LayerKind::Silkscreen, LayerSide::None);
        draw(
            &mut layer,
            text,
            Style {
                at: Point::new(Nm::new(0), Nm::new(0)),
                degrees: 0.0,
                height: Nm::new(1_000_000),
                stroke: Nm::new(254_000),
                face: etcharion_model::stroke_font::Face::Sharp,
                mirror: false,
                justify: Justify::Center,
                anchoring,
            },
        );
        let bounds = layer.bounds().expect("a box");
        [
            bounds.min().x.get() as f64 / 1e6,
            bounds.min().y.get() as f64 / 1e6,
            bounds.max().x.get() as f64 / 1e6,
            bounds.max().y.get() as f64 / 1e6,
        ]
    }

    #[test]
    fn a_designator_sits_one_pen_from_its_anchor() {
        // The exporter sets a designator's anchor one pen outside its ink, so
        // a centred string is centred a pen down and to the left of the point.
        let box_ = drawn("4R1", Anchoring::Pen);
        let (cx, cy) = ((box_[0] + box_[2]) / 2.0, (box_[1] + box_[3]) / 2.0);
        assert!((cx + 0.254).abs() < 0.05, "{cx}");
        assert!((cy + 0.254).abs() < 0.05, "{cy}");
    }

    #[test]
    fn a_caption_height_is_half_its_box() {
        assert_eq!(
            caption_height(Nm::new(1_000_000), Some([10.0, 4.0])).get(),
            2_000_000
        );
        // Without a box the style's share is used.
        assert_eq!(caption_height(Nm::new(1_000_000), None).get(), 660_000);
        // A box needs both sides: a height alone is not a box.
        assert_eq!(
            caption_height(Nm::new(1_000_000), Some([0.0, 4.0])).get(),
            660_000
        );
        assert_eq!(
            caption_height(Nm::new(1_000_000), Some([10.0, -1.0])).get(),
            660_000
        );
    }

    #[test]
    fn a_caption_is_anchored_by_the_box_it_states() {
        // A box twice as long as the string: the ink starts at the box's start,
        // which is half the box left of the anchor.
        let box_ = drawn(
            "4",
            Anchoring::Extent {
                width: Nm::new(10_000_000),
                height: Nm::new(4_000_000),
            },
        );
        assert!((box_[0] + 5.0).abs() < 0.05, "{box_:?}");
        assert!((box_[1] + 2.0).abs() < 0.05, "{box_:?}");
    }
}
