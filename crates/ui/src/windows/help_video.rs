//! Recorded Help clips embedded as animated WebP files.
//!
//! The standalone MP4/WebM recordings live in the private design repository;
//! the window carries the same interface animations at 1280 × 744 (the native
//! capture size) and 25 fps so the enlarged modal stays crisp without a
//! platform video codec. One animated WebP per clip stores only changed
//! rectangles between frames, so all 38 clips together fit well under the
//! public file limit instead of hundreds of megabytes of independent frames.

use super::help_clips::HelpClip;

/// Width of every embedded Help clip frame.
pub(crate) const FRAME_WIDTH: u16 = 1280;
/// Height of every embedded Help clip frame.
pub(crate) const FRAME_HEIGHT: u16 = 744;
/// Frames per second of every recorded Help clip.
pub(crate) const FRAME_FPS: u16 = 25;

static PAN: &[u8] = include_bytes!("../../assets/help/pan.webp");
static ZOOMAT: &[u8] = include_bytes!("../../assets/help/zoom_at.webp");
static FIT: &[u8] = include_bytes!("../../assets/help/fit.webp");
static LAYERSHIDE: &[u8] = include_bytes!("../../assets/help/layers_hide.webp");
static LAYERSREORDER: &[u8] = include_bytes!("../../assets/help/layers_reorder.webp");
static PICK: &[u8] = include_bytes!("../../assets/help/pick.webp");
static BOX: &[u8] = include_bytes!("../../assets/help/box.webp");
static MEASURE: &[u8] = include_bytes!("../../assets/help/measure.webp");
static TRACEDRAW: &[u8] = include_bytes!("../../assets/help/trace_draw.webp");
static TRACEPLACE: &[u8] = include_bytes!("../../assets/help/trace_place.webp");
static TRIMLINE: &[u8] = include_bytes!("../../assets/help/trim_line.webp");
static TRIMCUT: &[u8] = include_bytes!("../../assets/help/trim_cut.webp");
static MOVE: &[u8] = include_bytes!("../../assets/help/move.webp");
static QUICKPARTPICK: &[u8] = include_bytes!("../../assets/help/quick_part_pick.webp");
static QUICKPARTAPPLY: &[u8] = include_bytes!("../../assets/help/quick_part_apply.webp");
static APERTUREEDIT: &[u8] = include_bytes!("../../assets/help/aperture_edit.webp");
static APERTUREAPPLY: &[u8] = include_bytes!("../../assets/help/aperture_apply.webp");
static PANEL: &[u8] = include_bytes!("../../assets/help/panel.webp");
static DFM: &[u8] = include_bytes!("../../assets/help/dfm.webp");
static DFMFILTER: &[u8] = include_bytes!("../../assets/help/dfm_filter.webp");
static EXPORT: &[u8] = include_bytes!("../../assets/help/export.webp");
static STENCILPASTE: &[u8] = include_bytes!("../../assets/help/stencil_paste.webp");
static STENCILAPERTURE: &[u8] = include_bytes!("../../assets/help/stencil_aperture.webp");
static RIBBONDRAG: &[u8] = include_bytes!("../../assets/help/ribbon_drag.webp");
static PREFERENCESAPPLY: &[u8] = include_bytes!("../../assets/help/preferences_apply.webp");
static DATUMSTENCIL: &[u8] = include_bytes!("../../assets/help/datum_stencil.webp");
static STARTIMPORT: &[u8] = include_bytes!("../../assets/help/start_import.webp");
static WINDOWPANELS: &[u8] = include_bytes!("../../assets/help/window_panels.webp");
static SELECTFILTER: &[u8] = include_bytes!("../../assets/help/select_filter.webp");
static PANELSETUP: &[u8] = include_bytes!("../../assets/help/panel_setup.webp");
static STENCILFIDUCIAL: &[u8] = include_bytes!("../../assets/help/stencil_fiducial.webp");
static REPORTSTABS: &[u8] = include_bytes!("../../assets/help/reports_tabs.webp");
static REPORTSSAVE: &[u8] = include_bytes!("../../assets/help/reports_save.webp");
static SHORTCUTSOPEN: &[u8] = include_bytes!("../../assets/help/shortcuts_open.webp");
static LIMITNCMILL: &[u8] = include_bytes!("../../assets/help/limit_nc_mill.webp");
static HIDDENLAYER: &[u8] = include_bytes!("../../assets/help/hidden_layer.webp");
static REPORTPROBLEM: &[u8] = include_bytes!("../../assets/help/report_problem.webp");
static SAVEPROJECT: &[u8] = include_bytes!("../../assets/help/save_project.webp");

/// One embedded animated WebP clip and its parsed timing metadata.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VideoAsset {
    bytes: &'static [u8],
    duration_ms: u32,
}

impl VideoAsset {
    fn new(bytes: &'static [u8]) -> Option<Self> {
        let info = inspect(bytes)?;
        if info.width != FRAME_WIDTH || info.height != FRAME_HEIGHT || info.frames == 0 {
            return None;
        }
        Some(Self {
            bytes,
            duration_ms: info.duration_ms,
        })
    }

    pub(crate) fn bytes(self) -> &'static [u8] {
        self.bytes
    }

    #[cfg(test)]
    pub(crate) fn width(self) -> u16 {
        inspect(self.bytes).map_or(0, |info| info.width)
    }

    #[cfg(test)]
    pub(crate) fn height(self) -> u16 {
        inspect(self.bytes).map_or(0, |info| info.height)
    }

    pub(crate) fn fps(self) -> u16 {
        FRAME_FPS
    }

    #[cfg(test)]
    pub(crate) fn frame_count(self) -> u16 {
        inspect(self.bytes).map_or(0, |info| info.frames)
    }

    /// Seconds for one loop of the clip, from the WebP frame delays.
    pub(crate) fn duration(self) -> f32 {
        self.duration_ms as f32 / 1000.0
    }

    /// The WebP frame that covers `phase` (0..1), following merged frame
    /// delays so a still hold is one long frame at the right moment.
    pub(crate) fn frame_index(self, phase: f32) -> usize {
        let elapsed = (phase.clamp(0.0, 1.0) * self.duration_ms as f32) as u32;
        let elapsed = elapsed.min(self.duration_ms.saturating_sub(1));
        let mut index = 0usize;
        let mut acc = 0u32;
        let mut chosen = 0usize;
        let mut found = false;
        let _ = visit_chunks(self.bytes, |tag, payload| {
            if tag == b"ANMF" && payload.len() >= 16 {
                if !found {
                    acc = acc.saturating_add(u24(&payload[12..15]));
                    if elapsed < acc {
                        chosen = index;
                        found = true;
                    }
                }
                index += 1;
            }
            true
        });
        if found {
            chosen
        } else {
            usize::from(
                inspect(self.bytes)
                    .map_or(1, |info| info.frames)
                    .saturating_sub(1),
            )
        }
    }
}

struct ClipInfo {
    width: u16,
    height: u16,
    frames: u16,
    duration_ms: u32,
}

fn inspect(bytes: &[u8]) -> Option<ClipInfo> {
    let mut width = 0u32;
    let mut height = 0u32;
    let mut frames = 0u16;
    let mut duration_ms = 0u32;
    let mut has_vp8x = false;
    visit_chunks(bytes, |tag, payload| {
        if tag == b"VP8X" && payload.len() >= 10 {
            width = 1 + u24(&payload[4..7]);
            height = 1 + u24(&payload[7..10]);
            has_vp8x = true;
        } else if tag == b"ANMF" && payload.len() >= 16 {
            frames = frames.saturating_add(1);
            duration_ms = duration_ms.saturating_add(u24(&payload[12..15]));
        }
        true
    })?;
    if !has_vp8x || width == 0 || height == 0 || width > 65_535 || height > 65_535 {
        return None;
    }
    Some(ClipInfo {
        width: width as u16,
        height: height as u16,
        frames,
        duration_ms,
    })
}

fn visit_chunks(bytes: &[u8], mut visit: impl FnMut(&[u8], &[u8]) -> bool) -> Option<()> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    let declared = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if declared.checked_add(8)? != bytes.len() {
        return None;
    }
    let mut offset = 12usize;
    while offset + 8 <= bytes.len() {
        let tag = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let start = offset + 8;
        let end = start.checked_add(size)?;
        if end > bytes.len() || !visit(tag, &bytes[start..end]) {
            return None;
        }
        offset = end + (size & 1);
        if offset > bytes.len() {
            return None;
        }
    }
    Some(())
}

fn u24(bytes: &[u8]) -> u32 {
    u32::from(bytes[0]) | (u32::from(bytes[1]) << 8) | (u32::from(bytes[2]) << 16)
}

/// The recorded clip that replaces a drawn animation, if one has been captured.
pub(crate) fn asset(clip: HelpClip) -> Option<VideoAsset> {
    let bytes: &'static [u8] = match clip {
        HelpClip::Pan => PAN,
        HelpClip::ZoomAt => ZOOMAT,
        HelpClip::Fit => FIT,
        HelpClip::LayersHide => LAYERSHIDE,
        HelpClip::LayersReorder => LAYERSREORDER,
        HelpClip::Pick => PICK,
        HelpClip::Box => BOX,
        HelpClip::Measure => MEASURE,
        HelpClip::TraceDraw => TRACEDRAW,
        HelpClip::TracePlace => TRACEPLACE,
        HelpClip::TrimLine => TRIMLINE,
        HelpClip::TrimCut => TRIMCUT,
        HelpClip::Move => MOVE,
        HelpClip::QuickPartPick => QUICKPARTPICK,
        HelpClip::QuickPartApply => QUICKPARTAPPLY,
        HelpClip::ApertureEdit => APERTUREEDIT,
        HelpClip::ApertureApply => APERTUREAPPLY,
        HelpClip::Panel => PANEL,
        HelpClip::Dfm => DFM,
        HelpClip::DfmFilter => DFMFILTER,
        HelpClip::Export => EXPORT,
        HelpClip::StencilPaste => STENCILPASTE,
        HelpClip::StencilAperture => STENCILAPERTURE,
        HelpClip::RibbonDrag => RIBBONDRAG,
        HelpClip::PreferencesApply => PREFERENCESAPPLY,
        HelpClip::DatumStencil => DATUMSTENCIL,
        HelpClip::StartImport => STARTIMPORT,
        HelpClip::WindowPanels => WINDOWPANELS,
        HelpClip::SelectFilter => SELECTFILTER,
        HelpClip::PanelSetup => PANELSETUP,
        HelpClip::StencilFiducial => STENCILFIDUCIAL,
        HelpClip::ReportsTabs => REPORTSTABS,
        HelpClip::ReportsSave => REPORTSSAVE,
        HelpClip::ShortcutsOpen => SHORTCUTSOPEN,
        HelpClip::LimitNcMill => LIMITNCMILL,
        HelpClip::HiddenLayer => HIDDENLAYER,
        HelpClip::ReportProblem => REPORTPROBLEM,
        HelpClip::SaveProject => SAVEPROJECT,
    };
    VideoAsset::new(bytes)
}

/// The clip's loop length: the recording's own length when one exists.
pub(crate) fn duration(clip: HelpClip) -> f32 {
    asset(clip).map_or_else(|| clip.duration(), VideoAsset::duration)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recorded_clip_is_a_small_animated_webp_with_a_nine_second_loop() {
        for clip in HelpClip::ALL {
            let asset = asset(clip).unwrap_or_else(|| panic!("{clip:?} has no recording"));
            assert!(
                asset.bytes().len() < 1_048_576,
                "{clip:?} is {} bytes",
                asset.bytes().len()
            );
            assert_eq!(asset.width(), FRAME_WIDTH);
            assert_eq!(asset.height(), FRAME_HEIGHT);
            assert_eq!(asset.fps(), FRAME_FPS);
            assert!(asset.frame_count() > 1, "{clip:?} has one frame");
            assert!(
                (asset.duration() - 9.0).abs() < 0.05,
                "{clip:?} lasts {} s",
                asset.duration()
            );
            for phase in [0.0f32, 0.25, 0.5, 0.75, 0.999] {
                assert!(asset.frame_index(phase) < usize::from(asset.frame_count()));
            }
        }
    }

    #[test]
    fn every_recorded_clip_decodes_its_opening_frames() {
        use image::AnimationDecoder;
        use std::io::Cursor;
        for clip in HelpClip::ALL {
            let asset = asset(clip).unwrap();
            let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(asset.bytes()))
                .unwrap_or_else(|e| panic!("{clip:?}: {e}"));
            let mut frames = decoder.into_frames();
            for index in 0..2 {
                let frame = frames
                    .next()
                    .unwrap_or_else(|| panic!("{clip:?} frame {index} missing"))
                    .unwrap_or_else(|e| panic!("{clip:?}: {e}"));
                assert_eq!(
                    frame.buffer().dimensions(),
                    (u32::from(FRAME_WIDTH), u32::from(FRAME_HEIGHT))
                );
                let (numer, denom) = frame.delay().numer_denom_ms();
                assert!(denom > 0 && numer / denom > 0, "{clip:?} frame delay");
            }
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
