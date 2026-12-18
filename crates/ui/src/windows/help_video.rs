//! Recorded Help clips embedded as compact JPEG frame sequences.
//!
//! The standalone MP4/WebM recordings live in the private design repository;
//! the window carries the same frames in a small `.ecv` container so playback
//! needs no platform video codec. A clip is a sequence of 480 × 279 JPEG frames
//! at a fixed frame rate; the player loops them on the existing Help clock and
//! caches only the last frame of each visible clip.

use super::help_clips::HelpClip;

/// Width of every embedded Help clip frame.
pub(crate) const FRAME_WIDTH: u16 = 480;
/// Height of every embedded Help clip frame.
pub(crate) const FRAME_HEIGHT: u16 = 279;

/// One embedded clip file, parsed from its static bytes.
#[derive(Clone, Copy)]
pub(crate) struct VideoAsset {
    bytes: &'static [u8],
}

impl VideoAsset {
    const fn new(bytes: &'static [u8]) -> Self {
        Self { bytes }
    }

    pub(crate) fn width(self) -> u16 {
        u16_at(self.bytes, 4)
    }

    pub(crate) fn height(self) -> u16 {
        u16_at(self.bytes, 6)
    }

    pub(crate) fn fps(self) -> u16 {
        u16_at(self.bytes, 8).max(1)
    }

    pub(crate) fn frame_count(self) -> u16 {
        u16_at(self.bytes, 10)
    }

    /// Seconds for one loop of the clip.
    pub(crate) fn duration(self) -> f32 {
        f32::from(self.frame_count()) / f32::from(self.fps())
    }

    /// The JPEG bytes of one frame, if the index is inside the clip.
    pub(crate) fn frame(self, index: usize) -> Option<&'static [u8]> {
        if !self.is_valid() || index >= usize::from(self.frame_count()) {
            return None;
        }
        let count = usize::from(self.frame_count());
        let table = 12usize;
        let mut offset = table + count * 4;
        for current in 0..count {
            let at = table + current * 4;
            let len = u32::from_le_bytes([
                self.bytes[at],
                self.bytes[at + 1],
                self.bytes[at + 2],
                self.bytes[at + 3],
            ]) as usize;
            if current == index {
                return self.bytes.get(offset..offset + len);
            }
            offset += len;
        }
        None
    }

    fn is_valid(self) -> bool {
        if self.bytes.len() < 12 || &self.bytes[0..4] != b"ECV1" {
            return false;
        }
        let count = usize::from(self.frame_count());
        if count == 0 || self.width() != FRAME_WIDTH || self.height() != FRAME_HEIGHT {
            return false;
        }
        let table_end = 12 + count * 4;
        if self.bytes.len() < table_end {
            return false;
        }
        let total = self.bytes[table_end..].len();
        let mut lengths = 0usize;
        for current in 0..count {
            let at = 12 + current * 4;
            lengths = lengths.saturating_add(u32::from_le_bytes([
                self.bytes[at],
                self.bytes[at + 1],
                self.bytes[at + 2],
                self.bytes[at + 3],
            ]) as usize);
        }
        lengths == total
    }
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    if bytes.len() < at + 2 {
        return 0;
    }
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

/// The recorded clip that replaces a drawn animation, if one has been captured.
pub(crate) fn asset(clip: HelpClip) -> Option<VideoAsset> {
    let bytes = match clip {
        HelpClip::Pan => include_bytes!("../../assets/help/pan.ecv").as_slice(),
        HelpClip::ZoomAt => include_bytes!("../../assets/help/zoom_at.ecv").as_slice(),
        HelpClip::Fit => include_bytes!("../../assets/help/fit.ecv").as_slice(),
        HelpClip::LayersHide => include_bytes!("../../assets/help/layers_hide.ecv").as_slice(),
        HelpClip::LayersReorder => {
            include_bytes!("../../assets/help/layers_reorder.ecv").as_slice()
        }
        HelpClip::Pick => include_bytes!("../../assets/help/pick.ecv").as_slice(),
        HelpClip::Box => include_bytes!("../../assets/help/box.ecv").as_slice(),
        HelpClip::Measure => include_bytes!("../../assets/help/measure.ecv").as_slice(),
        _ => return None,
    };
    Some(VideoAsset::new(bytes))
}

/// The clip's loop length: the recording's own length when one exists.
pub(crate) fn duration(clip: HelpClip) -> f32 {
    asset(clip).map_or_else(|| clip.duration(), VideoAsset::duration)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECORDED: [HelpClip; 8] = [
        HelpClip::Pan,
        HelpClip::ZoomAt,
        HelpClip::Fit,
        HelpClip::LayersHide,
        HelpClip::LayersReorder,
        HelpClip::Pick,
        HelpClip::Box,
        HelpClip::Measure,
    ];

    #[test]
    fn every_recorded_clip_has_valid_frames_and_a_five_second_loop() {
        for clip in RECORDED {
            let asset = asset(clip).unwrap_or_else(|| panic!("{clip:?} has no recording"));
            assert_eq!(asset.width(), FRAME_WIDTH);
            assert_eq!(asset.height(), FRAME_HEIGHT);
            assert_eq!(asset.fps(), 12);
            assert_eq!(asset.frame_count(), 60);
            assert!((asset.duration() - 5.0).abs() < 0.01);
            for index in 0..usize::from(asset.frame_count()) {
                let frame = asset
                    .frame(index)
                    .unwrap_or_else(|| panic!("{clip:?} frame {index} missing"));
                assert!(
                    frame.starts_with(&[0xff, 0xd8]),
                    "frame {index} is not JPEG"
                );
                assert!(frame.ends_with(&[0xff, 0xd9]), "frame {index} is truncated");
            }
            assert!(asset.frame(usize::from(asset.frame_count())).is_none());
        }
    }

    #[test]
    fn clips_without_a_recording_fall_back_to_the_drawn_animation() {
        assert!(asset(HelpClip::TraceDraw).is_none());
        assert!((duration(HelpClip::TraceDraw) - HelpClip::TraceDraw.duration()).abs() < 0.01);
        assert!((duration(HelpClip::Pan) - 5.0).abs() < 0.01);
    }
}
