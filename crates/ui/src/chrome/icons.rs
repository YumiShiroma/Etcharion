//! SVG icons for the DFM toolbar.
//!
//! The assets are line drawings on a 24 × 24 canvas with a white stroke; the
//! toolbar tints them with the theme, so the same file works on both palettes.
//! Select and Pan are not here: selecting is the default click and panning lives
//! on the keyboard and the middle button, so neither needs a button.

use eframe::egui;

/// Fit the board.
pub(crate) const FIT: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/fit.svg");
/// Shield with a check: run DFM.
pub(crate) const RUN: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/run.svg");
/// Checklist.
pub(crate) const CHECKLIST: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/checklist.svg");
/// Netlist page with links.
pub(crate) const NETLIST: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/netlist.svg");
/// Net nodes.
pub(crate) const NET: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/net.svg");
/// Two chain links.
pub(crate) const CONNECT: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/connect.svg");
/// Scissors.
pub(crate) const CUT: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/cut.svg");
/// Via with a drill.
pub(crate) const VIA: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/via.svg");
/// Copper stack.
pub(crate) const COPPER: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/copper.svg");
/// Silk spool.
pub(crate) const SILK: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/silk.svg");
/// Mask shield.
pub(crate) const MASK: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/mask.svg");
/// Four-way move.
pub(crate) const MOVE: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/move.svg");
/// A polyline with its ends marked: draw a trace.
pub(crate) const DRAW: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/draw.svg");
/// Trash.
pub(crate) const DELETE: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/delete.svg");
/// A stencil sheet with openings and a squeegee.
pub(crate) const GENERATE: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/stencil/generate.svg");
/// An aperture outline with a plus.
pub(crate) const APERTURE: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/stencil/aperture.svg");
/// A stack of stored apertures.
pub(crate) const LIBRARY: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/stencil/library.svg");
/// An arrow into a tray: collect from the board.
pub(crate) const COLLECT: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/stencil/collect.svg");
/// A stamp pressing onto the layer.
pub(crate) const APPLY: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/stencil/apply.svg");
/// A saved recipe sheet.
pub(crate) const RECIPE: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/stencil/recipe.svg");
/// A tag: per-object labels.
pub(crate) const LABELS: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/stencil/labels.svg");
/// Undo arrow.
pub(crate) const UNDO: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/undo.svg");
/// Redo arrow.
pub(crate) const REDO: egui::ImageSource<'static> =
    egui::include_image!("../../assets/icons/dfm/redo.svg");
