//! Every string a P-CAD design carries, with the rule that places it.
//!
//! Text is the one part of the format where three sources meet: a footprint's
//! own records, the design's captions, and a part's reference designator kept as
//! an attribute. A calibration tool needs them in one list, each with what the
//! file states and what this reader would draw, so the rule can be checked
//! against an export instead of argued about.

use etcharion_model::Nm;

/// Where a string comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A caption the design draws on a layer.
    Design,
    /// A footprint's own text, on the part `refdes` at layer `layer`.
    Footprint {
        /// Reference designator of the part.
        refdes: String,
        /// The layer number the record sits on.
        layer: u32,
    },
    /// A part's reference designator.
    RefDes {
        /// Reference designator of the part.
        refdes: String,
    },
}

/// One string, as stated and as this reader draws it.
#[derive(Clone, Debug)]
pub struct TextRecord {
    /// Where it comes from.
    pub source: Source,
    /// The characters.
    pub text: String,
    /// The anchor, in millimetres: absolute for a caption, local for a part.
    pub at: [f64; 2],
    /// The angle the record states, in degrees.
    pub rotation: f64,
    /// The justification word, empty when the record states none.
    pub justify: String,
    /// Whether the record is mirrored.
    pub mirror: bool,
    /// Whether the owning part is flipped.
    pub flipped: bool,
    /// The owning part's own turn, in degrees.
    pub part_rotation: f64,
    /// Cap height from the text style.
    pub height: Nm,
    /// Stroke width from the text style.
    pub stroke: Nm,
    /// The stroke face the style names.
    pub face: etcharion_model::stroke_font::Face,
    /// The anchor in board millimetres, after the part's placement.
    pub anchor: [f64; 2],
    /// The angle this reader draws with, in degrees.
    pub drawn_angle: f64,
    /// The box the record states, in millimetres, when it states one.
    pub extent: Option<[f64; 2]>,
}

/// Reads every string of the design.
#[must_use]
pub fn read_texts(tree: &crate::Tree) -> Vec<TextRecord> {
    let styles = crate::styles::read_text_styles(tree);
    let mut records = design_texts(tree, &styles);
    records.extend(refdes_texts(tree, &styles));
    records.extend(footprint_texts(tree, &styles));
    records
}

/// Captions the design draws on its layers.
fn design_texts(
    tree: &crate::Tree,
    styles: &std::collections::BTreeMap<String, crate::TextStyle>,
) -> Vec<TextRecord> {
    let metrics_of = |style: &str| {
        styles.get(style).copied().unwrap_or(crate::TextStyle {
            height: Nm::new(1_000_000),
            stroke: Nm::new(150_000),
            face: etcharion_model::stroke_font::Face::Sharp,
        })
    };
    let mut records = Vec::new();
    // A caption belongs to the design's own layer contents; a `text` inside a
    // footprint is in the part's frame and is listed with the footprint.
    let Some(design) = tree.find("pcbDesign") else {
        return records;
    };
    let Some(items) = design.items() else {
        return records;
    };
    for contents in items
        .iter()
        .filter(|item| crate::head_of(item) == Some("layerContents"))
    {
        for node in contents
            .items()
            .unwrap_or_default()
            .iter()
            .filter(|item| crate::head_of(item) == Some("text"))
        {
            let Some(fields) = node.items() else {
                continue;
            };
            let mut at = [0.0, 0.0];
            let mut content = String::new();
            let mut style = String::new();
            let mut rotation = 0.0;
            let mut justify = String::new();
            let mut mirror = false;
            let mut stated: Option<[f64; 2]> = None;
            for field in fields.iter().skip(1) {
                match crate::head_of(field) {
                    Some("pt") => {
                        at = [
                            field.number(1).unwrap_or(0.0),
                            field.number(2).unwrap_or(0.0),
                        ];
                    }
                    Some("textStyleRef") => style = crate::text_of(field),
                    Some("rotation") => rotation = field.number(1).unwrap_or(0.0),
                    Some("justify") => justify = crate::text_of(field),
                    Some("isFlipped") => {
                        mirror = crate::text_of(field).eq_ignore_ascii_case("true")
                    }
                    Some("extent") => {
                        stated = Some([
                            field.number(1).unwrap_or(0.0),
                            field.number(2).unwrap_or(0.0),
                        ])
                    }
                    None => {
                        if let Some(atom) = field.atom() {
                            content = atom.to_owned();
                        }
                    }
                    _ => {}
                }
            }
            if content.is_empty() {
                continue;
            }
            records.push(TextRecord {
                source: Source::Design,
                text: content,
                at,
                rotation,
                justify,
                mirror,
                flipped: false,
                part_rotation: 0.0,
                height: crate::text::caption_height(metrics_of(&style).height, stated),
                stroke: metrics_of(&style).stroke,
                face: metrics_of(&style).face,
                anchor: at,
                drawn_angle: if mirror { 360.0 + rotation } else { -rotation },
                extent: stated,
            });
        }
    }

    records
}

/// Reference designators, kept as attributes of the placement.
fn refdes_texts(
    tree: &crate::Tree,
    styles: &std::collections::BTreeMap<String, crate::TextStyle>,
) -> Vec<TextRecord> {
    let metrics_of = |style: &str| {
        styles.get(style).copied().unwrap_or(crate::TextStyle {
            height: Nm::new(1_000_000),
            stroke: Nm::new(150_000),
            face: etcharion_model::stroke_font::Face::Sharp,
        })
    };
    let mut records = Vec::new();
    for pattern in crate::read_patterns(tree) {
        if let Some(at) = pattern.refdes_at {
            records.push(TextRecord {
                source: Source::RefDes {
                    refdes: pattern.refdes.clone(),
                },
                text: pattern.refdes.clone(),
                at,
                rotation: pattern.refdes_rotation,
                justify: pattern.refdes_justify.clone(),
                mirror: pattern.flipped,
                flipped: pattern.flipped,
                part_rotation: pattern.rotation,
                height: metrics_of(&pattern.refdes_style).height,
                stroke: metrics_of(&pattern.refdes_style).stroke,
                face: metrics_of(&pattern.refdes_style).face,
                anchor: pattern.refdes_anchor().unwrap_or(pattern.at),
                // The designator's angle is stated against the board and turns
                // clockwise; the placement's turn moves the anchor only.
                drawn_angle: if pattern.flipped {
                    360.0 + pattern.refdes_rotation
                } else {
                    -pattern.refdes_rotation
                },
                extent: None,
            });
        }
    }

    records
}

/// A footprint's own text, moved by its placement.
fn footprint_texts(
    tree: &crate::Tree,
    styles: &std::collections::BTreeMap<String, crate::TextStyle>,
) -> Vec<TextRecord> {
    let metrics_of = |style: &str| {
        styles.get(style).copied().unwrap_or(crate::TextStyle {
            height: Nm::new(1_000_000),
            stroke: Nm::new(150_000),
            face: etcharion_model::stroke_font::Face::Sharp,
        })
    };
    let placement_of = |pattern: &crate::Pattern| etcharion_model::import::Placement {
        at: pattern.at,
        rotation: pattern.rotation,
        flipped: pattern.flipped,
    };
    let mut records = Vec::new();
    let footprints = crate::read_footprints(tree);
    for pattern in crate::read_patterns(tree) {
        let Some(footprint) = footprints.get(&pattern.footprint) else {
            continue;
        };
        let Some(graphic) = footprint
            .get(&pattern.graphics)
            .or_else(|| footprint.values().next())
        else {
            continue;
        };
        for (layer, shapes) in graphic {
            for shape in shapes {
                let crate::Shape::Text {
                    text,
                    at,
                    style,
                    rotation,
                    justify,
                    mirror,
                } = shape
                else {
                    continue;
                };
                records.push(TextRecord {
                    source: Source::Footprint {
                        refdes: pattern.refdes.clone(),
                        layer: *layer,
                    },
                    text: text.clone(),
                    at: *at,
                    rotation: *rotation,
                    justify: format!("{justify:?}"),
                    mirror: *mirror,
                    flipped: pattern.flipped,
                    part_rotation: pattern.rotation,
                    height: metrics_of(style).height,
                    stroke: metrics_of(style).stroke,
                    face: metrics_of(style).face,
                    anchor: placement_of(&pattern).local(*at),
                    drawn_angle: if *mirror || pattern.flipped {
                        360.0 + rotation
                    } else {
                        -rotation
                    },
                    // A footprint's own text states an extent measured by the
                    // library it came from, which its style no longer agrees
                    // with; the style is the better witness.
                    extent: None,
                });
            }
        }
    }
    records
}

/// The box the string covers once drawn, in millimetres.
///
/// It is measured by drawing the record with the same call the reader uses, so
/// the tool cannot disagree with the picture.
#[must_use]
pub fn extent(record: &TextRecord) -> Option<[f64; 4]> {
    let mut layer = etcharion_model::Layer::new(
        "t",
        etcharion_model::LayerKind::Silkscreen,
        etcharion_model::LayerSide::None,
    );
    crate::text::draw(
        &mut layer,
        &record.text,
        crate::text::Style {
            at: crate::text::anchor(record.anchor),
            degrees: record.drawn_angle,
            height: record.height,
            stroke: record.stroke,
            face: record.face,
            mirror: record.mirror,
            justify: crate::text::Justify::parse(&record.justify),
            anchoring: match record.extent {
                Some([width, height])
                    if matches!(record.source, Source::Design) && width > 0.0 && height > 0.0 =>
                {
                    crate::text::Anchoring::Extent {
                        width: crate::text::millimetres(width),
                        height: crate::text::millimetres(height),
                    }
                }
                _ if matches!(record.source, Source::Design) => crate::text::Anchoring::Ink,
                _ => crate::text::Anchoring::Pen,
            },
        },
    );
    let bounds = layer.bounds()?;
    Some([
        bounds.min().x.get() as f64 / 1_000_000.0,
        bounds.min().y.get() as f64 / 1_000_000.0,
        bounds.max().x.get() as f64 / 1_000_000.0,
        bounds.max().y.get() as f64 / 1_000_000.0,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(rotation: f64, mirror: bool) -> TextRecord {
        TextRecord {
            source: Source::Design,
            text: "PD".to_owned(),
            at: [10.0, 20.0],
            rotation,
            justify: String::new(),
            mirror,
            flipped: false,
            part_rotation: 0.0,
            height: Nm::new(2_000_000),
            stroke: Nm::new(200_000),
            face: etcharion_model::stroke_font::Face::Sharp,
            anchor: [10.0, 20.0],
            drawn_angle: if mirror { 360.0 + rotation } else { -rotation },
            extent: None,
        }
    }

    #[test]
    fn a_ninety_degree_caption_runs_up_from_its_anchor() {
        // P-CAD states the angle clockwise, the canvas turns counter-clockwise:
        // a right angle must climb, not hang below the anchor.
        let box_ = extent(&record(90.0, false)).expect("a box");
        assert!(box_[1] >= 19.9, "{box_:?}");
        assert!(box_[3] > 22.0, "{box_:?}");
    }

    #[test]
    fn a_caption_hangs_from_the_box_it_states() {
        // The original P-CAD 2006 file states its units, a style name with a
        // variant suffix, what the anchor means and the string's own extent.
        // Altium's re-export drops the last two, so a reader that only ever saw
        // that one would never exercise them.
        let text = r#"ACCEL_ASCII "test.pcb"

(asciiHeader
  (asciiVersion 3 0)
  (program "P-CAD 2006 PCB" "19.02.9589")
  (fileUnits mm)
)
(textStyleDef "T:H120W12 [1]"
  (font (fontType Stroke) (fontHeight 120mil) (strokeWidth 12mil) )
)
(pcbDesign
  (layerContents (layerNumRef 6)
    (text (pt 251.252 184.125) "sample" (textStyleRef "T:H120W12 [1]") (rotation 90.0) (justify Center) (extent 16.1163 4.1148) )
  )
)
"#;
        let tree = crate::parse_board(text).expect("a tree");
        let records = read_texts(&tree);
        assert_eq!(records.len(), 1);
        let caption = &records[0];
        assert_eq!(caption.text, "sample");
        assert_eq!(caption.justify, "Center");
        assert_eq!(caption.at, [251.252, 184.125]);
        // The record states a box 16.1163 by 4.1148. The exporter draws the
        // capitals at half the box's height, so a 120 mil line through the `[1]`
        // suffix draws a 2.057 mm cap, and the box is centred on the anchor:
        // a right angle starts the string half its length below the anchor and
        // puts the baseline half its height to the right of it.
        assert_eq!(caption.height.get(), 2_057_400);
        let box_ = extent(caption).expect("a box");
        assert!(
            (box_[1] - (184.125 - 16.1163 / 2.0)).abs() < 0.05,
            "{box_:?}"
        );
        assert!(
            (box_[2] - (251.252 + 4.1148 / 2.0)).abs() < 0.05,
            "{box_:?}"
        );
        assert!(box_[3] - box_[1] > 12.0, "{box_:?}");
    }

    #[test]
    fn a_designator_turns_with_the_board_not_the_part() {
        // A varistor stands turned 90 and its designator is stored at 270: the
        // two do not cancel. The export and the made board both show the
        // string running up the board, so the stored angle is the whole angle.
        let mut text = record(270.0, false);
        text.part_rotation = 90.0;
        text.drawn_angle = -text.rotation;
        let box_ = extent(&text).expect("a box");
        assert!(box_[3] - box_[1] > box_[2] - box_[0], "{box_:?}");
    }

    #[test]
    fn a_mirrored_caption_runs_the_other_way() {
        let straight = extent(&record(0.0, false)).expect("a box");
        let mirrored = extent(&record(0.0, true)).expect("a box");
        assert!(straight[2] > 10.0);
        assert!(mirrored[0] < 10.0, "{mirrored:?}");
    }
}
