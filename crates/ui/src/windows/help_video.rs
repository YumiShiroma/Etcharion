//! Recorded Help clips embedded as animated WebP files.
//!
//! The standalone MP4/WebM recordings live in the private design repository;
//! the window carries the same interface animations at 1280 × 744 (the native
//! capture size) and 60 fps so the enlarged modal stays crisp and smooth
//! without a platform video codec. One or more animated WebP parts per clip
//! store only changed rectangles between frames and stay under the public
//! per-file size limit.

use super::help_clips::HelpClip;

/// Width of every embedded Help clip frame.
pub(crate) const FRAME_WIDTH: u16 = 1280;
/// Height of every embedded Help clip frame.
pub(crate) const FRAME_HEIGHT: u16 = 744;
/// Frames per second of every recorded Help clip.
pub(crate) const FRAME_FPS: u16 = 60;

include!("help_video_assets.rs");

/// One embedded clip: one or more animated WebP parts and their timing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VideoAsset {
    parts: &'static [&'static [u8]],
    duration_ms: u32,
}

impl VideoAsset {
    fn new(parts: &'static [&'static [u8]]) -> Option<Self> {
        if parts.is_empty() {
            return None;
        }
        let mut duration_ms = 0u32;
        for part in parts {
            let info = inspect(part)?;
            if info.width != FRAME_WIDTH || info.height != FRAME_HEIGHT || info.frames == 0 {
                return None;
            }
            duration_ms = duration_ms.saturating_add(info.duration_ms);
        }
        if duration_ms == 0 {
            return None;
        }
        Some(Self { parts, duration_ms })
    }

    pub(crate) fn parts(self) -> &'static [&'static [u8]] {
        self.parts
    }

    #[cfg(test)]
    pub(crate) fn width(self) -> u16 {
        inspect(self.parts[0]).map_or(0, |info| info.width)
    }

    #[cfg(test)]
    pub(crate) fn height(self) -> u16 {
        inspect(self.parts[0]).map_or(0, |info| info.height)
    }

    pub(crate) fn fps(self) -> u16 {
        FRAME_FPS
    }

    #[cfg(test)]
    pub(crate) fn frame_count(self) -> u16 {
        self.parts
            .iter()
            .filter_map(|part| inspect(part).map(|info| info.frames))
            .fold(0u16, u16::saturating_add)
    }

    /// Seconds for one loop of the clip, from the WebP frame delays.
    pub(crate) fn duration(self) -> f32 {
        self.duration_ms as f32 / 1000.0
    }

    /// The `(part, frame)` that covers `phase` (0..1), following merged frame
    /// delays so a still hold is one long frame at the right moment.
    pub(crate) fn locate(self, phase: f32) -> Option<(usize, usize)> {
        let elapsed = (phase.clamp(0.0, 1.0) * self.duration_ms as f32) as u32;
        let elapsed = elapsed.min(self.duration_ms.saturating_sub(1));
        let mut remaining = elapsed;
        for (part_index, bytes) in self.parts.iter().enumerate() {
            let info = inspect(bytes)?;
            if remaining < info.duration_ms {
                let frame = locate_in_part(bytes, remaining, info.frames);
                return Some((part_index, frame));
            }
            remaining = remaining.saturating_sub(info.duration_ms);
        }
        let last = self.parts.len().saturating_sub(1);
        Some((last, 0))
    }
}

fn locate_in_part(bytes: &[u8], elapsed: u32, frames: u16) -> usize {
    let mut index = 0usize;
    let mut acc = 0u32;
    let mut chosen = 0usize;
    let mut found = false;
    let _ = visit_chunks(bytes, |tag, payload| {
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
        usize::from(frames.saturating_sub(1))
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
    let parts: &'static [&'static [u8]] = match clip {
        HelpClip::Pan => PAN_PARTS,
        HelpClip::ZoomAt => ZOOM_AT_PARTS,
        HelpClip::Fit => FIT_PARTS,
        HelpClip::LayersHide => LAYERS_HIDE_PARTS,
        HelpClip::LayersReorder => LAYERS_REORDER_PARTS,
        HelpClip::Pick => PICK_PARTS,
        HelpClip::Box => BOX_PARTS,
        HelpClip::Measure => MEASURE_PARTS,
        HelpClip::TraceDraw => TRACE_DRAW_PARTS,
        HelpClip::TracePlace => TRACE_PLACE_PARTS,
        HelpClip::TrimLine => TRIM_LINE_PARTS,
        HelpClip::TrimCut => TRIM_CUT_PARTS,
        HelpClip::Move => MOVE_PARTS,
        HelpClip::QuickPartPick => QUICK_PART_PICK_PARTS,
        HelpClip::QuickPartApply => QUICK_PART_APPLY_PARTS,
        HelpClip::ApertureEdit => APERTURE_EDIT_PARTS,
        HelpClip::ApertureApply => APERTURE_APPLY_PARTS,
        HelpClip::Panel => PANEL_PARTS,
        HelpClip::Dfm => DFM_PARTS,
        HelpClip::DfmFilter => DFM_FILTER_PARTS,
        HelpClip::Export => EXPORT_PARTS,
        HelpClip::StencilPaste => STENCIL_PASTE_PARTS,
        HelpClip::StencilAperture => STENCIL_APERTURE_PARTS,
        HelpClip::RibbonDrag => RIBBON_DRAG_PARTS,
        HelpClip::PreferencesApply => PREFERENCES_APPLY_PARTS,
        HelpClip::DatumStencil => DATUM_STENCIL_PARTS,
        HelpClip::StartImport => START_IMPORT_PARTS,
        HelpClip::WindowPanels => WINDOW_PANELS_PARTS,
        HelpClip::SelectFilter => SELECT_FILTER_PARTS,
        HelpClip::PanelSetup => PANEL_SETUP_PARTS,
        HelpClip::StencilFiducial => STENCIL_FIDUCIAL_PARTS,
        HelpClip::ReportsTabs => REPORTS_TABS_PARTS,
        HelpClip::ReportsSave => REPORTS_SAVE_PARTS,
        HelpClip::ShortcutsOpen => SHORTCUTS_OPEN_PARTS,
        HelpClip::LimitNcMill => LIMIT_NC_MILL_PARTS,
        HelpClip::HiddenLayer => HIDDEN_LAYER_PARTS,
        HelpClip::ReportProblem => REPORT_PROBLEM_PARTS,
        HelpClip::SaveProject => SAVE_PROJECT_PARTS,
    };
    VideoAsset::new(parts)
}

/// The clip's loop length: the recording's own length when one exists.
pub(crate) fn duration(clip: HelpClip) -> f32 {
    asset(clip).map_or_else(|| clip.duration(), VideoAsset::duration)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recorded_clip_is_small_animated_webp_with_a_nine_second_loop() {
        for clip in HelpClip::ALL {
            let asset = asset(clip).unwrap_or_else(|| panic!("{clip:?} has no recording"));
            for part in asset.parts() {
                assert!(
                    part.len() < 1_048_576,
                    "{clip:?} has a {} byte part",
                    part.len()
                );
            }
            assert_eq!(asset.width(), FRAME_WIDTH);
            assert_eq!(asset.height(), FRAME_HEIGHT);
            assert_eq!(asset.fps(), FRAME_FPS);
            assert_eq!(asset.fps(), 60);
            assert!(asset.frame_count() > 1, "{clip:?} has one frame");
            assert!(
                (asset.duration() - 9.0).abs() < 0.05,
                "{clip:?} lasts {} s",
                asset.duration()
            );
            for phase in [0.0f32, 0.25, 0.5, 0.75, 0.999] {
                let (part, frame) = asset.locate(phase).expect("location");
                assert!(part < asset.parts().len(), "{clip:?} part {part}");
                let info = inspect(asset.parts()[part]).expect("part metadata");
                assert!(frame < usize::from(info.frames), "{clip:?} frame {frame}");
            }
        }
    }

    #[test]
    fn every_recorded_part_decodes_its_opening_frames() {
        use image::AnimationDecoder;
        use std::io::Cursor;
        for clip in HelpClip::ALL {
            let asset = asset(clip).unwrap();
            for (part_index, part) in asset.parts().iter().enumerate() {
                let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(*part))
                    .unwrap_or_else(|e| panic!("{clip:?} part {part_index}: {e}"));
                let mut frames = decoder.into_frames();
                let frame = frames
                    .next()
                    .unwrap_or_else(|| panic!("{clip:?} part {part_index} has no frame"))
                    .unwrap_or_else(|e| panic!("{clip:?} part {part_index}: {e}"));
                assert_eq!(
                    frame.buffer().dimensions(),
                    (u32::from(FRAME_WIDTH), u32::from(FRAME_HEIGHT))
                );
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
