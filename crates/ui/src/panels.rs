//! Panel bodies, one module per surface.
//!
//! `Shell` is still the shared state, but a panel is a self-contained block of
//! UI code. Keeping them out of `lib.rs` is what makes the event loop readable;
//! keeping each panel out of its neighbour is what makes the files readable.

mod coords;
mod dfm_panel;
mod dfm_waivers;
mod drill;
mod fields;
mod inspector;
pub(crate) mod layers;
mod left_column;
mod modes;
mod net;
pub(crate) mod panel_mode;
mod parts_table;
mod sections;
mod status;
mod table_cache;
mod table_rows;
mod tables;

pub(crate) use coords::{COORD_LABEL_SIZE, card_min_height};
pub(crate) use drill::{DrillRows, DrillUi};
pub(crate) use fields::{FIELD_HEIGHT, FIELD_VALUE_H, INPUT_FIELD_PAD_X, field_area, field_box};
pub(crate) use inspector::{BoardSizes, inspector_field_row};
pub(crate) use modes::StencilApertures;
pub(crate) use net::NetVoltageUi;
pub(crate) use panel_mode::{PanelBuild, PanelSteps, PanelTool, TabTool};
pub(crate) use parts_table::PartSearch;
pub(crate) use status::{HINT_MAX_LINES, hint_band_height};
pub(crate) use table_cache::{ApertureRows, FindingCounts, FindingGroups, TopRule, TopRules};
pub(crate) use table_rows::{band, cell, list_band, row_height, search_row, striped_row};
