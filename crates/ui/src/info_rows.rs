//! The rows of Info Selected, built as data.
//!
//! A part and a region are the same table with different values: the row kinds
//! are shared, so changing the selection never moves the layout. The builder is
//! free of `Shell` and egui, which is what makes the order testable.

use etcharion_i18n::Localizer;
use etcharion_model::LayerSide;

use crate::object_info::side_name;

/// One row of the Info Selected table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InfoRowKind {
    Type,
    At,
    Net,
    Layer,
    Side,
    Reference,
    Value,
    Footprint,
    Rotation,
    Pins,
}

impl InfoRowKind {
    /// The Fluent key naming the row.
    pub(crate) fn label_key(self) -> &'static str {
        match self {
            Self::Type => "panel-kind",
            Self::At => "panel-at",
            Self::Net => "panel-net",
            Self::Layer => "panel-layer",
            Self::Side => "panel-side",
            Self::Reference => "panel-reference",
            Self::Value => "panel-value",
            Self::Footprint => "panel-footprint",
            Self::Rotation => "panel-rotation",
            Self::Pins => "panel-pins",
        }
    }
}

/// A row: its kind and the value it shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InfoRow {
    pub(crate) kind: InfoRowKind,
    pub(crate) value: String,
}

impl InfoRow {
    fn new(kind: InfoRowKind, value: String) -> Self {
        Self { kind, value }
    }

    /// The localised row label.
    pub(crate) fn label(&self, localizer: &Localizer) -> String {
        localizer.tr(self.kind.label_key())
    }
}

/// What the part rows need from a placed component.
pub(crate) struct PartFacts<'a> {
    pub(crate) reference: &'a str,
    pub(crate) value: &'a str,
    pub(crate) footprint: &'a str,
    pub(crate) side: LayerSide,
    /// The centroid in millimetres from the space origin.
    pub(crate) at: Option<(f32, f32)>,
    pub(crate) rotation: f64,
    pub(crate) pins: usize,
}

/// What the region rows need from a selected object.
pub(crate) struct RegionFacts<'a> {
    pub(crate) net: &'a str,
    pub(crate) layer: &'a str,
    pub(crate) side: LayerSide,
    /// The centroid in millimetres from the space origin.
    pub(crate) at: Option<(f32, f32)>,
}

/// A value that does not apply to this selection.
const NONE: &str = "—";

/// The part reads as an object: what it is, where, then its fields.
pub(crate) fn part_rows(localizer: &Localizer, part: &PartFacts<'_>) -> Vec<InfoRow> {
    vec![
        InfoRow::new(InfoRowKind::Type, localizer.tr("object-part")),
        InfoRow::new(InfoRowKind::At, at_text(part.at)),
        InfoRow::new(InfoRowKind::Net, NONE.to_owned()),
        InfoRow::new(InfoRowKind::Layer, NONE.to_owned()),
        InfoRow::new(InfoRowKind::Side, side_name(localizer, part.side)),
        InfoRow::new(InfoRowKind::Reference, part.reference.to_owned()),
        InfoRow::new(InfoRowKind::Value, part.value.to_owned()),
        InfoRow::new(InfoRowKind::Footprint, part.footprint.to_owned()),
        InfoRow::new(InfoRowKind::Rotation, format!("{:.1}°", part.rotation)),
        InfoRow::new(InfoRowKind::Pins, format!("{}", part.pins)),
    ]
}

/// A region fills the same rows; only the values that do not apply are blank.
pub(crate) fn region_rows(localizer: &Localizer, region: &RegionFacts<'_>) -> Vec<InfoRow> {
    let net = if region.net.is_empty() {
        NONE
    } else {
        region.net
    };
    vec![
        InfoRow::new(InfoRowKind::Type, localizer.tr("object-region")),
        InfoRow::new(InfoRowKind::At, at_text(region.at)),
        InfoRow::new(InfoRowKind::Net, net.to_owned()),
        InfoRow::new(InfoRowKind::Layer, region.layer.to_owned()),
        InfoRow::new(InfoRowKind::Side, side_name(localizer, region.side)),
        InfoRow::new(InfoRowKind::Reference, NONE.to_owned()),
        InfoRow::new(InfoRowKind::Value, NONE.to_owned()),
        InfoRow::new(InfoRowKind::Footprint, NONE.to_owned()),
        InfoRow::new(InfoRowKind::Rotation, NONE.to_owned()),
        InfoRow::new(InfoRowKind::Pins, NONE.to_owned()),
    ]
}

/// One coordinate pair, or a dash when the object has no point.
fn at_text(at: Option<(f32, f32)>) -> String {
    at.map_or_else(|| NONE.to_owned(), |(x, y)| format!("{x:.4} · {y:.4} mm"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn localizer() -> Localizer {
        Localizer::new("en").expect("the test locale loads")
    }

    fn kinds(rows: &[InfoRow]) -> Vec<InfoRowKind> {
        rows.iter().map(|row| row.kind).collect()
    }

    fn values(rows: &[InfoRow]) -> Vec<&str> {
        rows.iter().map(|row| row.value.as_str()).collect()
    }

    const ORDER: [InfoRowKind; 10] = [
        InfoRowKind::Type,
        InfoRowKind::At,
        InfoRowKind::Net,
        InfoRowKind::Layer,
        InfoRowKind::Side,
        InfoRowKind::Reference,
        InfoRowKind::Value,
        InfoRowKind::Footprint,
        InfoRowKind::Rotation,
        InfoRowKind::Pins,
    ];

    #[test]
    fn a_part_row_list_reads_in_the_object_order() {
        let localizer = localizer();
        let rows = part_rows(
            &localizer,
            &PartFacts {
                reference: "R24",
                value: "10k",
                footprint: "0603",
                side: LayerSide::Top,
                at: Some((1.0, 2.0)),
                rotation: 90.0,
                pins: 2,
            },
        );
        assert_eq!(kinds(&rows), ORDER);
        assert_eq!(
            values(&rows),
            [
                "Part",
                "1.0000 · 2.0000 mm",
                "—",
                "—",
                "Top",
                "R24",
                "10k",
                "0603",
                "90.0°",
                "2",
            ]
        );
        assert_eq!(rows[0].label(&localizer), "Type");
        assert_eq!(rows[9].label(&localizer), "Pins");
    }

    #[test]
    fn a_region_row_list_reads_in_the_same_order() {
        let localizer = localizer();
        let rows = region_rows(
            &localizer,
            &RegionFacts {
                net: "GND",
                layer: "F.CU",
                side: LayerSide::Top,
                at: Some((-3.5, 0.25)),
            },
        );
        assert_eq!(kinds(&rows), ORDER);
        assert_eq!(
            values(&rows),
            [
                "Region",
                "-3.5000 · 0.2500 mm",
                "GND",
                "F.CU",
                "Top",
                "—",
                "—",
                "—",
                "—",
                "—",
            ]
        );
    }

    /// The measurement behind `docs/metrics-log.md` 0.0.948.
    ///
    /// The nine summary rows of a part were copied into a `Vec<(String,
    /// String)>` before the grid could draw them: one cloned value per row and
    /// one growing vector per frame. The old copy is reproduced beside the
    /// borrowed iteration so the saving can be re-timed.
    #[test]
    #[ignore]
    fn nine_info_rows_measure_their_borrowed_pairs() {
        let localizer = localizer();
        let rows = part_rows(
            &localizer,
            &PartFacts {
                reference: "R24",
                value: "10k",
                footprint: "0603",
                side: LayerSide::Top,
                at: Some((1.0, 2.0)),
                rotation: 90.0,
                pins: 2,
            },
        );
        let summary = &rows[..9];
        const FRAMES: usize = 10_000;
        let mut before = Vec::new();
        let mut after = Vec::new();
        // Interleaved, so a slow patch of the machine hits both halves alike.
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let mut seen = 0;
            for _ in 0..FRAMES {
                let pairs = summary
                    .iter()
                    .map(|row| (row.label(&localizer), row.value.clone()))
                    .collect::<Vec<_>>();
                seen += pairs.len();
                std::hint::black_box(pairs);
            }
            before.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(seen);

            let start = std::time::Instant::now();
            let mut seen = 0;
            for _ in 0..FRAMES {
                for (label, value) in summary
                    .iter()
                    .map(|row| (row.label(&localizer), row.value.as_str()))
                {
                    seen += usize::from(!label.is_empty() && !value.is_empty());
                    std::hint::black_box((label, value));
                }
            }
            after.push(start.elapsed().as_secs_f64() * 1e3);
            std::hint::black_box(seen);
        }
        before.sort_by(f64::total_cmp);
        after.sort_by(f64::total_cmp);
        let frame = |samples: &[f64]| samples[5] / FRAMES as f64 * 1e3;
        println!(
            "info grid, 9 rows: {:.3} µs per frame before, {:.3} µs after",
            frame(&before),
            frame(&after)
        );
    }

    #[test]
    fn a_part_and_a_region_share_the_row_kinds() {
        let localizer = localizer();
        let part = part_rows(
            &localizer,
            &PartFacts {
                reference: "R1",
                value: "1k",
                footprint: "0402",
                side: LayerSide::Bottom,
                at: None,
                rotation: 0.0,
                pins: 0,
            },
        );
        let region = region_rows(
            &localizer,
            &RegionFacts {
                net: "",
                layer: "B.CU",
                side: LayerSide::Bottom,
                at: None,
            },
        );
        assert_eq!(kinds(&part), kinds(&region));
        // A missing point and an empty net fall back to the same dash.
        assert_eq!(part[1].value, "—");
        assert_eq!(region[1].value, "—");
        assert_eq!(region[2].value, "—");
    }
}
