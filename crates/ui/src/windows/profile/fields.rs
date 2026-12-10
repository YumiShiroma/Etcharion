//! The limits the profile editor exposes, one row each.
//!
//! The table is shared by the summary column and the identity column: the
//! template hint counts how many of these rows a table fills, and the effect
//! column groups every one of them by the source its value carries. A parameter
//! with no editor row (`aspect_max`, `paste_area_ratio_min`,
//! `microvia_aspect_max`) is checked by a rule but is not listed here.

/// What kind of control a row needs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// One length in nanometres.
    Length,
    /// A width and height pair.
    Pair,
    /// A parameter the model cannot measure.
    Text,
}

/// One row of the summary.
pub(super) struct Field {
    /// Name in the profile's source map.
    pub(super) key: &'static str,
    /// Fluent key of the label.
    pub(super) label: &'static str,
    /// Kind of control.
    pub(super) kind: Kind,
    /// Lower end of the drag range, in millimetres.
    pub(super) min: f64,
    /// Upper end of the drag range, in millimetres.
    pub(super) max: f64,
}

/// Every limit the editor exposes, in the reference's order.
pub(super) const FIELDS: &[Field] = &[
    Field {
        key: "trace_width_nm",
        label: "dfm-trace-width",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "spacing_nm",
        label: "dfm-spacing",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "copper_to_edge_nm",
        label: "dfm-copper-edge",
        kind: Kind::Length,
        min: 0.0,
        max: 5.0,
    },
    Field {
        key: "scored_edge_clearance_nm",
        label: "dfm-scored-edge",
        kind: Kind::Length,
        min: 0.0,
        max: 5.0,
    },
    Field {
        key: "drill_min_nm",
        label: "dfm-drill-min",
        kind: Kind::Length,
        min: 0.0,
        max: 6.0,
    },
    Field {
        key: "drill_max_nm",
        label: "dfm-drill-max",
        kind: Kind::Length,
        min: 0.0,
        max: 10.0,
    },
    Field {
        key: "dielectric_min_nm",
        label: "dfm-dielectric-min",
        kind: Kind::Length,
        min: 0.0,
        max: 1.0,
    },
    Field {
        key: "microvia_capture_min_nm",
        label: "dfm-microvia-capture",
        kind: Kind::Length,
        min: 0.0,
        max: 1.0,
    },
    Field {
        key: "microvia_target_min_nm",
        label: "dfm-microvia-target",
        kind: Kind::Length,
        min: 0.0,
        max: 1.0,
    },
    Field {
        key: "microvia_diameter_min_nm",
        label: "dfm-microvia-diameter-min",
        kind: Kind::Length,
        min: 0.0,
        max: 1.0,
    },
    Field {
        key: "microvia_diameter_max_nm",
        label: "dfm-microvia-diameter-max",
        kind: Kind::Length,
        min: 0.0,
        max: 1.0,
    },
    Field {
        key: "via_min_nm",
        label: "dfm-via-min",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "via_max_nm",
        label: "dfm-via-max",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "annular_nm",
        label: "dfm-annular",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "annular_via_nm",
        label: "dfm-annular-via",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "pth_clearance_inner_nm",
        label: "dfm-pth-inner",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "npth_clearance_nm",
        label: "dfm-npth",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "mask_expansion_min_nm",
        label: "dfm-mask-expansion",
        kind: Kind::Length,
        min: -0.5,
        max: 2.0,
    },
    Field {
        key: "mask_web_nm",
        label: "dfm-mask-web",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "mask_trace_clearance_nm",
        label: "dfm-mask-trace",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "silkscreen_width_nm",
        label: "dfm-silk-width",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "silkscreen_clearance_nm",
        label: "dfm-silk-clearance",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "paste_wall_nm",
        label: "dfm-paste-wall",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "hole_spacing_nm",
        label: "dfm-hole-spacing",
        kind: Kind::Length,
        min: 0.0,
        max: 2.0,
    },
    Field {
        key: "board_min_nm",
        label: "dfm-board-min",
        kind: Kind::Pair,
        min: 0.0,
        max: 1000.0,
    },
    Field {
        key: "board_max_nm",
        label: "dfm-board-max",
        kind: Kind::Pair,
        min: 0.0,
        max: 2000.0,
    },
    Field {
        key: "silk_text_height_nm",
        label: "dfm-text-height",
        kind: Kind::Text,
        min: 0.0,
        max: 0.0,
    },
    Field {
        key: "silk_text_stroke_nm",
        label: "dfm-text-stroke",
        kind: Kind::Text,
        min: 0.0,
        max: 0.0,
    },
    Field {
        key: "mask_text_laminate_nm",
        label: "dfm-mask-text-laminate",
        kind: Kind::Text,
        min: 0.0,
        max: 0.0,
    },
    Field {
        key: "mask_text_copper_nm",
        label: "dfm-mask-text-copper",
        kind: Kind::Text,
        min: 0.0,
        max: 0.0,
    },
];
