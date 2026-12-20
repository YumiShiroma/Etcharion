//! The finished brand: the wordmark and the mark, rasterised from their SVGs.
//!
//! The SVGs are the files `design/logo` ships, compiled into the binary, so the
//! About window and the window icon draw the artwork the owner approved instead
//! of a second copy that can drift. A tree is parsed once per thread and every
//! later size is a render, not a parse; the About window keeps the wordmark's
//! texture in [`WordmarkCache`] so a frame that changes nothing rasterises
//! nothing.

use std::cell::OnceCell;

use eframe::egui;
use resvg::tiny_skia;
use resvg::usvg;

/// The colour wordmark, 1800 × 520 on transparent.
const WORDMARK: &str = include_str!("../../../design/logo/etcharion-wordmark.svg");
/// The colour mark, 512 × 512 on transparent.
const MARK: &str = include_str!("../../../design/logo/etcharion-mark.svg");

/// The wordmark's height per unit of width: 520 over 1800.
pub(crate) const WORDMARK_ASPECT: f32 = 0.288_9;

thread_local! {
    /// The wordmark's parsed tree, built once for this thread.
    static WORDMARK_TREE: OnceCell<Option<usvg::Tree>> = const { OnceCell::new() };
    /// The mark's parsed tree, built once for this thread.
    static MARK_TREE: OnceCell<Option<usvg::Tree>> = const { OnceCell::new() };
}

/// The wordmark as a texture, rasterised to `target_width_px` pixels wide.
///
/// The height follows the artwork's 4:1 aspect. A file that cannot be parsed or
/// rendered leaves one transparent pixel, so the About window still opens; the
/// mark icon reports the failure instead and the window keeps its default icon.
pub(crate) fn wordmark_texture(ctx: &egui::Context, target_width_px: u32) -> egui::TextureHandle {
    let width = target_width_px.max(1);
    let height = ((width as f32 * WORDMARK_ASPECT).round()).max(1.0) as u32;
    let image = WORDMARK_TREE
        .with(|tree| rasterise(tree, WORDMARK, width, height))
        .unwrap_or_else(|| blank(width, height));
    ctx.load_texture(
        "etcharion/brand/wordmark",
        image,
        egui::TextureOptions::LINEAR,
    )
}

/// The mark as a window icon, rasterised to a `size`-pixel square.
///
/// `None` means the artwork could not be parsed or rendered; the caller logs
/// that once and starts without an icon rather than refusing to open.
pub(crate) fn mark_icon(size: u32) -> Option<egui::IconData> {
    let side = size.max(1);
    let image = MARK_TREE.with(|tree| rasterise(tree, MARK, side, side))?;
    Some(egui::IconData {
        rgba: straight_rgba(&image),
        width: side,
        height: side,
    })
}

/// The cached wordmark texture and the pixels it was made for.
///
/// Re-rasterising every frame costs a resvg render and a texture upload for a
/// picture that only changes when the window is resized or the interface scale
/// moves. The cache therefore keeps the texture beside the pixel width and the
/// `pixels_per_point` that produced it.
#[derive(Default)]
pub(crate) struct WordmarkCache {
    /// The texture in force.
    texture: Option<egui::TextureHandle>,
    /// The pixel width that texture was rasterised to.
    width_px: u32,
    /// The interface scale that width came from.
    pixels_per_point: f32,
}

impl WordmarkCache {
    /// The texture for this width and scale, rasterising only when one changed.
    pub(crate) fn texture(
        &mut self,
        ctx: &egui::Context,
        width_px: u32,
        pixels_per_point: f32,
    ) -> egui::TextureHandle {
        let width_px = width_px.max(1);
        let stale = self.width_px != width_px
            || self.pixels_per_point.to_bits() != pixels_per_point.to_bits();
        if stale || self.texture.is_none() {
            self.texture = Some(wordmark_texture(ctx, width_px));
            self.width_px = width_px;
            self.pixels_per_point = pixels_per_point;
        }
        self.texture
            .clone()
            .unwrap_or_else(|| wordmark_texture(ctx, width_px))
    }
}

/// Parses `svg` when the cell is empty, then renders it into `width × height`.
///
/// The tree is tied to the thread that parsed it; the interface runs on one
/// thread, and a test on another parses its own.
fn rasterise(
    cell: &OnceCell<Option<usvg::Tree>>,
    svg: &str,
    width: u32,
    height: u32,
) -> Option<egui::ColorImage> {
    let tree = cell.get_or_init(|| usvg::Tree::from_str(svg, &usvg::Options::default()).ok());
    let tree = tree.as_ref()?;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    let scale = width as f32 / tree.size().width();
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Some(egui::ColorImage::from_rgba_premultiplied(
        [width as usize, height as usize],
        pixmap.data(),
    ))
}

/// A transparent image for a drawing that could not be made.
fn blank(width: u32, height: u32) -> egui::ColorImage {
    let pixels = (width as usize * height as usize).saturating_mul(4);
    egui::ColorImage::from_rgba_premultiplied([width as usize, height as usize], &vec![0; pixels])
}

/// Premultiplied pixels as the straight RGBA the window system expects.
fn straight_rgba(image: &egui::ColorImage) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(image.pixels.len() * 4);
    for pixel in &image.pixels {
        let [r, g, b, a] = pixel.to_array();
        let straight = |channel: u8| {
            if a == 0 {
                0
            } else {
                (u32::from(channel) * 255 / u32::from(a)).min(255) as u8
            }
        };
        rgba.extend_from_slice(&[straight(r), straight(g), straight(b), a]);
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wordmark_texture_is_as_wide_as_the_request() {
        let ctx = egui::Context::default();
        let handle = wordmark_texture(&ctx, 120);
        assert_eq!(handle.size()[0], 120);
        assert_eq!(handle.size()[1], 35);
    }

    #[test]
    fn the_wordmark_datum_corner_is_not_cut_out() {
        let image = WORDMARK_TREE
            .with(|tree| rasterise(tree, WORDMARK, 1800, 520))
            .expect("the wordmark rasterises");
        // The viewBox is (-140, -60); the old mask cut a 16 × 16 hole at
        // user-space (70, 344), which is pixel (215, 410) at 1 px per unit.
        let pixel = image.pixels[410 * 1800 + 215];
        assert!(
            pixel.a() > 0,
            "the E's lower-left datum corner at user-space (75, 350) is transparent"
        );
    }

    #[test]
    fn the_mark_icon_is_a_square_with_ink_in_it() {
        let icon = mark_icon(256).expect("the mark rasterises");
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        assert!(
            icon.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 0),
            "the mark has no visible pixel"
        );
    }

    #[test]
    fn the_cache_reuses_the_texture_until_a_dimension_moves() {
        let ctx = egui::Context::default();
        let mut cache = WordmarkCache::default();
        let first = cache.texture(&ctx, 100, 1.0);
        let second = cache.texture(&ctx, 100, 1.0);
        assert_eq!(first.id(), second.id(), "an unchanged frame re-rasterised");
        let third = cache.texture(&ctx, 100, 1.5);
        assert_ne!(first.id(), third.id(), "a scale change kept the texture");
    }
}
