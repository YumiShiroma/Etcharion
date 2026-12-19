//! Recorded Help clips embedded as compact WebP frame sequences.
//!
//! The standalone MP4/WebM recordings live in the private design repository;
//! the window carries the same interface frames at 1280 × 744 (the native
//! capture size) and 25 fps so the enlarged modal stays crisp without a
//! platform video codec. Each clip is split into eighteen `.ecv` parts to stay
//! under the public per-file size limit; [`VideoAsset`] presents them as one
//! frame sequence.

use super::help_clips::HelpClip;

/// Width of every embedded Help clip frame.
pub(crate) const FRAME_WIDTH: u16 = 1280;
/// Height of every embedded Help clip frame.
pub(crate) const FRAME_HEIGHT: u16 = 744;
/// Number of parts every recorded clip is split into.
pub(crate) const PART_COUNT: usize = 18;

macro_rules! parts {
    ($base:literal) => {
        [
            include_bytes!(concat!("../../assets/help/", $base, "_0.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_1.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_2.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_3.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_4.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_5.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_6.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_7.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_8.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_9.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_10.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_11.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_12.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_13.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_14.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_15.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_16.ecv")),
            include_bytes!(concat!("../../assets/help/", $base, "_17.ecv")),
        ]
    };
}

static PAN_PARTS: [&[u8]; PART_COUNT] = parts!("pan");
static ZOOM_AT_PARTS: [&[u8]; PART_COUNT] = parts!("zoom_at");
static FIT_PARTS: [&[u8]; PART_COUNT] = parts!("fit");
static LAYERS_HIDE_PARTS: [&[u8]; PART_COUNT] = parts!("layers_hide");
static LAYERS_REORDER_PARTS: [&[u8]; PART_COUNT] = parts!("layers_reorder");
static PICK_PARTS: [&[u8]; PART_COUNT] = parts!("pick");
static BOX_PARTS: [&[u8]; PART_COUNT] = parts!("box");
static MEASURE_PARTS: [&[u8]; PART_COUNT] = parts!("measure");
static TRACE_DRAW_PARTS: [&[u8]; PART_COUNT] = parts!("trace_draw");
static TRACE_PLACE_PARTS: [&[u8]; PART_COUNT] = parts!("trace_place");
static TRIM_LINE_PARTS: [&[u8]; PART_COUNT] = parts!("trim_line");
static TRIM_CUT_PARTS: [&[u8]; PART_COUNT] = parts!("trim_cut");
static MOVE_PARTS: [&[u8]; PART_COUNT] = parts!("move");
static QUICK_PART_PICK_PARTS: [&[u8]; PART_COUNT] = parts!("quick_part_pick");
static QUICK_PART_APPLY_PARTS: [&[u8]; PART_COUNT] = parts!("quick_part_apply");
static APERTURE_EDIT_PARTS: [&[u8]; PART_COUNT] = parts!("aperture_edit");
static APERTURE_APPLY_PARTS: [&[u8]; PART_COUNT] = parts!("aperture_apply");
static PANEL_PARTS: [&[u8]; PART_COUNT] = parts!("panel");
static DFM_PARTS: [&[u8]; PART_COUNT] = parts!("dfm");
static DFM_FILTER_PARTS: [&[u8]; PART_COUNT] = parts!("dfm_filter");
static EXPORT_PARTS: [&[u8]; PART_COUNT] = parts!("export");
static STENCIL_PASTE_PARTS: [&[u8]; PART_COUNT] = parts!("stencil_paste");
static STENCIL_APERTURE_PARTS: [&[u8]; PART_COUNT] = parts!("stencil_aperture");
static RIBBON_DRAG_PARTS: [&[u8]; PART_COUNT] = parts!("ribbon_drag");
static PREFERENCES_APPLY_PARTS: [&[u8]; PART_COUNT] = parts!("preferences_apply");
static DATUM_STENCIL_PARTS: [&[u8]; PART_COUNT] = parts!("datum_stencil");
static START_IMPORT_PARTS: [&[u8]; PART_COUNT] = parts!("start_import");
static WINDOW_PANELS_PARTS: [&[u8]; PART_COUNT] = parts!("window_panels");
static SELECT_FILTER_PARTS: [&[u8]; PART_COUNT] = parts!("select_filter");
static PANEL_SETUP_PARTS: [&[u8]; PART_COUNT] = parts!("panel_setup");
static STENCIL_FIDUCIAL_PARTS: [&[u8]; PART_COUNT] = parts!("stencil_fiducial");
static REPORTS_TABS_PARTS: [&[u8]; PART_COUNT] = parts!("reports_tabs");
static REPORTS_SAVE_PARTS: [&[u8]; PART_COUNT] = parts!("reports_save");
static SHORTCUTS_OPEN_PARTS: [&[u8]; PART_COUNT] = parts!("shortcuts_open");
static LIMIT_NC_MILL_PARTS: [&[u8]; PART_COUNT] = parts!("limit_nc_mill");
static HIDDEN_LAYER_PARTS: [&[u8]; PART_COUNT] = parts!("hidden_layer");
static REPORT_PROBLEM_PARTS: [&[u8]; PART_COUNT] = parts!("report_problem");
static SAVE_PROJECT_PARTS: [&[u8]; PART_COUNT] = parts!("save_project");

/// One embedded clip, presented as a single ordered frame sequence.
#[derive(Clone, Copy)]
pub(crate) struct VideoAsset {
    parts: &'static [&'static [u8]],
}

impl VideoAsset {
    const fn new(parts: &'static [&'static [u8]]) -> Self {
        Self { parts }
    }

    pub(crate) fn width(self) -> u16 {
        self.parts.first().map_or(0, |part| u16_at(part, 4))
    }

    pub(crate) fn height(self) -> u16 {
        self.parts.first().map_or(0, |part| u16_at(part, 6))
    }

    pub(crate) fn fps(self) -> u16 {
        self.parts.first().map_or(1, |part| u16_at(part, 8)).max(1)
    }

    pub(crate) fn frame_count(self) -> u16 {
        self.parts
            .iter()
            .map(|part| u16_at(part, 10))
            .fold(0u16, u16::saturating_add)
    }

    /// Seconds for one loop of the clip.
    pub(crate) fn duration(self) -> f32 {
        f32::from(self.frame_count()) / f32::from(self.fps())
    }

    /// The WebP bytes of one frame across the clip's parts.
    pub(crate) fn frame(self, index: usize) -> Option<&'static [u8]> {
        if index >= usize::from(self.frame_count()) {
            return None;
        }
        let mut left = index;
        for &part in self.parts {
            if !valid_part(part) {
                return None;
            }
            let count = usize::from(u16_at(part, 10));
            if left < count {
                return frame_in_part(part, left);
            }
            left -= count;
        }
        None
    }

    fn is_valid(self) -> bool {
        if self.parts.is_empty() {
            return false;
        }
        let width = self.width();
        let height = self.height();
        let fps = self.fps();
        self.parts.iter().all(|part| valid_part(part))
            && self.parts.iter().all(|part| {
                u16_at(part, 4) == width && u16_at(part, 6) == height && u16_at(part, 8) == fps
            })
    }
}

/// Whether one `.ecv` part has a complete header, table and frame payload.
fn valid_part(bytes: &[u8]) -> bool {
    if bytes.len() < 12 || &bytes[0..4] != b"ECV2" {
        return false;
    }
    let count = usize::from(u16_at(bytes, 10));
    if count == 0 || u16_at(bytes, 4) != FRAME_WIDTH || u16_at(bytes, 6) != FRAME_HEIGHT {
        return false;
    }
    if u16_at(bytes, 8) == 0 {
        return false;
    }
    let table_end = 12 + count * 4;
    if bytes.len() < table_end {
        return false;
    }
    let total = bytes[table_end..].len();
    let mut lengths = 0usize;
    for current in 0..count {
        let at = 12 + current * 4;
        lengths = lengths.saturating_add(u32::from_le_bytes([
            bytes[at],
            bytes[at + 1],
            bytes[at + 2],
            bytes[at + 3],
        ]) as usize);
    }
    lengths == total
}

fn frame_in_part(bytes: &'static [u8], index: usize) -> Option<&'static [u8]> {
    let count = usize::from(u16_at(bytes, 10));
    if index >= count {
        return None;
    }
    let table = 12usize;
    let mut offset = table + count * 4;
    for current in 0..count {
        let at = table + current * 4;
        let len =
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize;
        if current == index {
            return bytes.get(offset..offset + len);
        }
        offset += len;
    }
    None
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    if bytes.len() < at + 2 {
        return 0;
    }
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

/// The recorded clip that replaces a drawn animation, if one has been captured.
pub(crate) fn asset(clip: HelpClip) -> Option<VideoAsset> {
    let parts: &'static [&'static [u8]] = match clip {
        HelpClip::Pan => &PAN_PARTS,
        HelpClip::ZoomAt => &ZOOM_AT_PARTS,
        HelpClip::Fit => &FIT_PARTS,
        HelpClip::LayersHide => &LAYERS_HIDE_PARTS,
        HelpClip::LayersReorder => &LAYERS_REORDER_PARTS,
        HelpClip::Pick => &PICK_PARTS,
        HelpClip::Box => &BOX_PARTS,
        HelpClip::Measure => &MEASURE_PARTS,
        HelpClip::TraceDraw => &TRACE_DRAW_PARTS,
        HelpClip::TracePlace => &TRACE_PLACE_PARTS,
        HelpClip::TrimLine => &TRIM_LINE_PARTS,
        HelpClip::TrimCut => &TRIM_CUT_PARTS,
        HelpClip::Move => &MOVE_PARTS,
        HelpClip::QuickPartPick => &QUICK_PART_PICK_PARTS,
        HelpClip::QuickPartApply => &QUICK_PART_APPLY_PARTS,
        HelpClip::ApertureEdit => &APERTURE_EDIT_PARTS,
        HelpClip::ApertureApply => &APERTURE_APPLY_PARTS,
        HelpClip::Panel => &PANEL_PARTS,
        HelpClip::Dfm => &DFM_PARTS,
        HelpClip::DfmFilter => &DFM_FILTER_PARTS,
        HelpClip::Export => &EXPORT_PARTS,
        HelpClip::StencilPaste => &STENCIL_PASTE_PARTS,
        HelpClip::StencilAperture => &STENCIL_APERTURE_PARTS,
        HelpClip::RibbonDrag => &RIBBON_DRAG_PARTS,
        HelpClip::PreferencesApply => &PREFERENCES_APPLY_PARTS,
        HelpClip::DatumStencil => &DATUM_STENCIL_PARTS,
        HelpClip::StartImport => &START_IMPORT_PARTS,
        HelpClip::WindowPanels => &WINDOW_PANELS_PARTS,
        HelpClip::SelectFilter => &SELECT_FILTER_PARTS,
        HelpClip::PanelSetup => &PANEL_SETUP_PARTS,
        HelpClip::StencilFiducial => &STENCIL_FIDUCIAL_PARTS,
        HelpClip::ReportsTabs => &REPORTS_TABS_PARTS,
        HelpClip::ReportsSave => &REPORTS_SAVE_PARTS,
        HelpClip::ShortcutsOpen => &SHORTCUTS_OPEN_PARTS,
        HelpClip::LimitNcMill => &LIMIT_NC_MILL_PARTS,
        HelpClip::HiddenLayer => &HIDDEN_LAYER_PARTS,
        HelpClip::ReportProblem => &REPORT_PROBLEM_PARTS,
        HelpClip::SaveProject => &SAVE_PROJECT_PARTS,
    };
    let asset = VideoAsset::new(parts);
    asset.is_valid().then_some(asset)
}

/// The clip's loop length: the recording's own length when one exists.
pub(crate) fn duration(clip: HelpClip) -> f32 {
    asset(clip).map_or_else(|| clip.duration(), VideoAsset::duration)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recorded_clip_has_valid_frames_and_an_eight_to_ten_second_loop() {
        for clip in HelpClip::ALL {
            let asset = asset(clip).unwrap_or_else(|| panic!("{clip:?} has no recording"));
            assert_eq!(asset.parts.len(), PART_COUNT);
            for part in asset.parts {
                assert!(
                    part.len() < 1_048_576,
                    "{clip:?} has a part of {} bytes",
                    part.len()
                );
            }
            assert_eq!(asset.width(), FRAME_WIDTH);
            assert_eq!(asset.height(), FRAME_HEIGHT);
            assert_eq!(asset.fps(), 25);
            assert_eq!(asset.frame_count(), 225);
            assert!((asset.duration() - 9.0).abs() < 0.01);
            for index in 0..usize::from(asset.frame_count()) {
                let frame = asset
                    .frame(index)
                    .unwrap_or_else(|| panic!("{clip:?} frame {index} missing"));
                assert!(
                    frame.starts_with(b"RIFF") && frame.get(8..12) == Some(b"WEBP"),
                    "frame {index} is not WebP"
                );
                let declared =
                    u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]) as usize + 8;
                assert_eq!(frame.len(), declared, "frame {index} is truncated");
            }
            assert!(asset.frame(usize::from(asset.frame_count())).is_none());
        }
    }

    #[test]
    fn every_help_clip_now_plays_a_recording() {
        for clip in HelpClip::ALL {
            assert!(
                asset(clip).is_some(),
                "{clip:?} still falls back to drawing"
            );
            assert!(
                (8.0..=10.0).contains(&duration(clip)),
                "{clip:?} is not 8-10 seconds"
            );
        }
    }
}
