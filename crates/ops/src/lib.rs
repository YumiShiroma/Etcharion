//! Операции над моделью: команды правок, булевы, панелизация, трафареты, теардропы.
//!
//! Инварианты и разрешённые зависимости описаны в `README.md` этого крейта и в
//! `docs/architecture.md`. Нарушение границ ловит `cargo xtask check-arch`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod aperture_json;
pub mod datum;
pub mod edit;
mod fiducial;
pub mod film;
mod growth;
pub mod library;
pub mod panel;
pub mod pour;
pub mod recognition;
pub mod reports;
pub mod shapes;
pub mod stencil;

pub use datum::read_from;
pub use edit::{
    Added, AlignShift, Change, Commit, ComponentEdit, EditError, FilmNoteEdit, History,
    LayerColourEdit, LayerEdit, LayerMeta, LayerMetaState, NetVoltagesEdit, Snapshot, TrimReport,
    add_aperture_definition, add_arc, add_circle, add_ellipse, add_layer, add_polygon, add_regions,
    add_trace, align_layer, copy_many_to, cut_region, cut_trace, delete, delete_component,
    delete_components, delete_layer, delete_many, draw_to_flash, duplicate, duplicate_many, mirror,
    mirror_many, move_layer, oversize, oversize_to_new_layer, place_flash, place_via, quick_part,
    rotate, rotate_many, set_aperture_shape, set_layer_colors, set_layer_properties,
    set_layer_type, set_net, set_net_voltage, set_object_aperture, set_object_polarity, set_width,
    translate, translate_many, trim_line, trim_line_on, trim_span_on, widen_many,
};
pub use fiducial::{
    FIDUCIAL_LAYER_NAME, FiducialReport, collect_fiducials, collect_fiducials_from_panel,
    ensure_fiducial_layer, fiducial_layer,
};
pub use film::{
    Datum, FilmError, FilmLayerPlan, FilmNote, FilmSpec, FilmSummary, compensate, film_growth,
    film_plan,
};
pub use library::{
    ApertureFileError, FootprintPad, FootprintPin, FootprintPlacement, ImportReport, LibraryError,
    add_aperture, add_footprint, add_footprint_with, add_stencil, add_symbol, aperture_shape_of,
    apply_aperture, collect_apertures, delete_library_item, export_apertures_file,
    export_apertures_to, export_apertures_zip, footprint_pins_of, footprint_symbol_of,
    import_apertures_file, import_apertures_from, import_apertures_zip, import_library,
    import_library_report, is_archive, place_footprint, place_footprint_part, symbol_pins_of,
};
pub use panel::{
    BridgeLayout, CHANNEL_SNAP_MM, Cell, CellTab, CellTabCopy, Channel, ChannelAxis, CutLine,
    ExtraCut, FIDUCIAL_CLEAR_MM, FiducialSides, FrameAttachment, GeneratedTab, InnerRails,
    MAX_INNER_RAIL_MM, MAX_PANEL_CELLS, OUTLINE_SNAP_MM, PANEL_RATIO, PanelError, PanelMetrics,
    PanelSpec, PanelSummary, PanelWarning, RailSides, TAB_EDGE_MARGIN_MM, TAB_FILLET_MM,
    TAB_HOLE_MM, TAB_KEEPOUT_MM, TAB_LIGAMENT_MM, TAB_MIN_LIGAMENT_MM, TAB_PITCH_MM, TAB_WIDTH_MM,
    Tab, TabContour, TabEdge, TabKey, TabRows, bridge_layout, cell_local, cell_tab_copies,
    channels, expand_cell_tab, fiducial_points, generated_tabs, generated_tabs_for, measure_panel,
    nearest_cell, panel_aperture_to_source, panel_cells, panel_to_source, panel_warnings, panelize,
    scribe_lines, snap_tab, snap_tab_to_outline, tab_contains, tab_contour, tab_contour_arcs,
    tab_corners, tab_hole_centres, tab_template, vcut_lines,
};
pub use pour::{PourError, PourSummary, pour_layer};
pub use recognition::{
    RecognisedAperture, Recognition, TOLERANCE_NM, all_layers, apply as apply_recognition,
    recognise, scan as scan_recognition,
};
pub use reports::{
    Report, bom_report, centroid_report, d_code_report, nc_tools_report, netlist_count,
    netlist_report,
};
pub use shapes::object_rings;
pub use stencil::{
    MIN_AREA_RATIO, MIN_ASPECT_RATIO, StencilError, StencilIssue, StencilSummary, area_ratio,
    aspect_ratio, generate_paste, generate_paste_with, summarize_paste,
};
