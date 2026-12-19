//! The Help window's animated clips: recorded interface frames when one exists,
//! and the drawn animation as a fallback for the rest.
//!
//! A fallback clip is arithmetic over its own timeline: [`HelpClip::state`]
//! answers what is visible at a progress from 0 to 1, and [`HelpClip::draw`]
//! turns that answer into rectangles and text. Recorded clips live in
//! `help_video` as embedded frame sequences on the same clock. Both share the
//! card, caption, badge and pause control, and nothing here reads the clock or
//! draws a random number.

use crate::*;

use crate::windows::help::HelpClips;
use crate::windows::help_type::{CHECK_LABEL, clip_caption};
use crate::windows::help_video;
use image::AnimationDecoder;
use std::io::Cursor;

mod draw;
mod draw_extra;
mod draw_tools;
mod draw_wires;
mod frames;
#[cfg(test)]
mod tests;

/// One clip's sequential animated-WebP decoder.
///
/// WebP animation frames are deltas over a persistent canvas, so stepping
/// forward one frame is cheap while seeking backwards restarts the iterator.
pub(crate) struct VideoPlayer {
    bytes: &'static [u8],
    frames: image::Frames<'static>,
    next: usize,
}

impl VideoPlayer {
    fn new(bytes: &'static [u8]) -> Option<Self> {
        let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)).ok()?;
        Some(Self {
            bytes,
            frames: decoder.into_frames(),
            next: 0,
        })
    }

    fn rewind(&mut self) -> bool {
        let Some(fresh) = Self::new(self.bytes) else {
            return false;
        };
        self.frames = fresh.frames;
        self.next = 0;
        true
    }
}

impl HelpClips {
    /// Decodes one frame from one WebP part, keeping a sequential decoder
    /// for the current part and restarting it for a part switch or seek back.
    pub(crate) fn decode_video_frame(
        &mut self,
        clip: HelpClip,
        asset: help_video::VideoAsset,
        part: usize,
        target: usize,
    ) -> Option<image::RgbaImage> {
        let bytes = *asset.parts().get(part)?;
        let key = clip as usize;
        let restart = match self.video_players.get(&key) {
            None => true,
            Some(player) => player.bytes.as_ptr() != bytes.as_ptr() || target < player.next,
        };
        if restart {
            if let Some(player) = self.video_players.get_mut(&key) {
                if player.bytes.as_ptr() == bytes.as_ptr() {
                    if !player.rewind() {
                        return None;
                    }
                } else {
                    *player = VideoPlayer::new(bytes)?;
                }
            } else {
                self.video_players.insert(key, VideoPlayer::new(bytes)?);
            }
        }
        let player = self.video_players.get_mut(&key)?;
        while player.next < target {
            let _ = player.frames.next()?.ok()?;
            player.next += 1;
        }
        let frame = player.frames.next()?.ok()?;
        player.next += 1;
        Some(frame.into_buffer())
    }
}

/// One clip in the Help window.
///
/// A clip is one gesture, never a sequence of them: the wheel that pans, the
/// wheel with `Ctrl` that zooms, and `F` that fits are three clips. A page that
/// needs three gestures therefore shows three pictures, even where one gesture
/// prepares the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HelpClip {
    /// The wheel pans the board one axis.
    Pan,
    /// `Ctrl` with the wheel zooms at the pointer.
    ZoomAt,
    /// `F` fits the board between the panels.
    Fit,
    /// The visibility dot hides a layer row.
    LayersHide,
    /// The grip drags a row to another place in the stack.
    LayersReorder,
    /// A click picks the object under the pointer.
    Pick,
    /// `Shift` with a box adds an area to the set.
    Box,
    /// Two clicks and a distance readout with its axes.
    Measure,
    /// A trace built vertex by vertex.
    TraceDraw,
    /// The right button places the drawn trace.
    TracePlace,
    /// Two clicks draw the trim line.
    TrimLine,
    /// The right button cuts along the line.
    TrimCut,
    /// Arm, pick, drag.
    Move,
    /// Two pads gathered for Quick part.
    QuickPartPick,
    /// `Apply` names the part `R12` and closes.
    QuickPartApply,
    /// A home-plate aperture whose cut and corner change.
    ApertureEdit,
    /// `Apply to D14` rewrites its objects and closes.
    ApertureApply,
    /// A 2 by 2 array that gains rails, a bridge and three fiducial marks.
    Panel,
    /// The DFM dock before a run and the checklist after it.
    Dfm,
    /// The DFM checklist's rule chip narrows the list.
    DfmFilter,
    /// A Gerber export with a file count, a folder and a run.
    Export,
    /// The Stencil layer list: copper, paste and the outline, with no parts row.
    StencilPaste,
    /// `New stencil aperture` arming and collecting pads.
    StencilAperture,
    /// A ribbon row lifted by its grip and dropped in another place.
    RibbonDrag,
    /// The Preferences footer: a dirty layout, `Apply` and its saved note.
    PreferencesApply,
    /// The datum window while it moves the Stencil origin.
    DatumStencil,
    /// `Import` loads the board into an empty scene.
    StartImport,
    /// The chevron hides the left column and its edge tab brings it back.
    WindowPanels,
    /// A selection-filter category rejects a click until it is unlocked.
    SelectFilter,
    /// Three columns rebuild the panel array.
    PanelSetup,
    /// `Collect fiducials` copies two pads into the Fiducials layer.
    StencilFiducial,
    /// The Reports tabs switch between D-codes, BOM and centroids.
    ReportsTabs,
    /// `Save` opens the report card and `Enter` writes the CSV.
    ReportsSave,
    /// `Shortcuts` (`Shift+F1`) filters its list by a search word.
    ShortcutsOpen,
    /// The `NC Mill` export card is marked `soon`.
    LimitNcMill,
    /// A hidden layer's dot turns the click into nothing selected.
    HiddenLayer,
    /// `Report a problem…` collects the build, log and description.
    ReportProblem,
    /// `Save project` writes the project archive.
    SaveProject,
}

impl HelpClip {
    /// Every clip, in reading order.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 38] = [
        Self::Pan,
        Self::ZoomAt,
        Self::Fit,
        Self::LayersHide,
        Self::LayersReorder,
        Self::Pick,
        Self::Box,
        Self::Measure,
        Self::TraceDraw,
        Self::TracePlace,
        Self::TrimLine,
        Self::TrimCut,
        Self::Move,
        Self::QuickPartPick,
        Self::QuickPartApply,
        Self::ApertureEdit,
        Self::ApertureApply,
        Self::Panel,
        Self::Dfm,
        Self::DfmFilter,
        Self::Export,
        Self::StencilPaste,
        Self::StencilAperture,
        Self::RibbonDrag,
        Self::PreferencesApply,
        Self::DatumStencil,
        Self::StartImport,
        Self::WindowPanels,
        Self::SelectFilter,
        Self::PanelSetup,
        Self::StencilFiducial,
        Self::ReportsTabs,
        Self::ReportsSave,
        Self::ShortcutsOpen,
        Self::LimitNcMill,
        Self::HiddenLayer,
        Self::ReportProblem,
        Self::SaveProject,
    ];

    /// The hint under the picture, naming the one gesture.
    pub(crate) fn caption(self) -> &'static str {
        match self {
            Self::Pan => "help-clip-zoom-pan",
            Self::ZoomAt => "help-clip-zoom-ctrl",
            Self::Fit => "help-clip-zoom-fit",
            Self::LayersHide => "help-clip-layers-dot",
            Self::LayersReorder => "help-clip-layers-grip",
            Self::Pick => "help-clip-pick",
            Self::Box => "help-clip-box",
            Self::Measure => "help-clip-measure",
            Self::TraceDraw => "help-clip-trace-click",
            Self::TracePlace => "help-clip-trace-place",
            Self::TrimLine => "help-clip-trim-follow",
            Self::TrimCut => "help-clip-trim-apply",
            Self::Move => "help-clip-move",
            Self::QuickPartPick => "help-clip-quick-part-pick",
            Self::QuickPartApply => "help-clip-quick-part-apply",
            Self::ApertureEdit => "help-clip-aperture-edit",
            Self::ApertureApply => "help-clip-aperture-apply",
            Self::Panel => "help-clip-panel",
            Self::Dfm => "help-clip-dfm",
            Self::DfmFilter => "help-clip-dfm-filter",
            Self::Export => "help-clip-export",
            Self::StencilPaste => "help-clip-stencil-paste",
            Self::StencilAperture => "help-clip-stencil-aperture",
            Self::RibbonDrag => "help-clip-ribbon",
            Self::PreferencesApply => "help-clip-preferences",
            Self::DatumStencil => "help-clip-datum",
            Self::StartImport => "help-clip-start-import",
            Self::WindowPanels => "help-clip-window-panels",
            Self::SelectFilter => "help-clip-select-filter",
            Self::PanelSetup => "help-clip-panel-setup",
            Self::StencilFiducial => "help-clip-stencil-fiducial",
            Self::ReportsTabs => "help-clip-reports-tabs",
            Self::ReportsSave => "help-clip-reports-save",
            Self::ShortcutsOpen => "help-clip-shortcuts-open",
            Self::LimitNcMill => "help-clip-limit-nc-mill",
            Self::HiddenLayer => "help-clip-hidden-layer",
            Self::ReportProblem => "help-clip-report-problem",
            Self::SaveProject => "help-clip-save-project",
        }
    }

    /// One loop, in seconds: long enough for its one gesture, no longer.
    pub(crate) fn duration(self) -> f32 {
        match self {
            Self::Pan | Self::LayersReorder | Self::RibbonDrag => 2.4,
            Self::ZoomAt | Self::Box | Self::TraceDraw | Self::Panel | Self::Dfm => 3.0,
            Self::Fit | Self::Pick | Self::TracePlace | Self::TrimCut | Self::QuickPartApply => 1.6,
            Self::LayersHide => 1.8,
            Self::Measure | Self::DfmFilter | Self::StencilPaste | Self::StencilAperture => 3.2,
            Self::TrimLine | Self::Move | Self::QuickPartPick | Self::ApertureEdit => 2.6,
            Self::ApertureApply | Self::PreferencesApply | Self::DatumStencil => 2.0,
            Self::Export => 2.8,
            Self::StartImport | Self::LimitNcMill => 2.8,
            Self::WindowPanels | Self::SelectFilter | Self::ShortcutsOpen => 2.4,
            Self::PanelSetup => 2.6,
            Self::StencilFiducial | Self::ReportProblem => 3.0,
            Self::ReportsTabs | Self::ReportsSave => 2.6,
            Self::HiddenLayer => 2.4,
            Self::SaveProject => 2.2,
        }
    }

    /// The frame at a progress from 0 to 1.
    ///
    /// The same progress always gives the same frame: no clock, no randomness,
    /// and the value is clamped, so `-1` is the start and `2` is the end. The
    /// arithmetic lives in `frames` so this file stays a description of the
    /// clips and their captions.
    pub(crate) fn state(self, progress: f32) -> ClipFrame {
        frames::state(self, progress)
    }

    /// Draws a frame into a rectangle.
    pub(crate) fn draw(
        self,
        painter: &egui::Painter,
        rect: egui::Rect,
        frame: &ClipFrame,
        theme: Theme,
        localizer: &Localizer,
    ) {
        draw::draw(self, painter, rect, frame, theme, localizer);
    }
}

/// What a clip shows at one progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ClipFrame {
    /// The clamped progress this frame describes.
    pub(crate) progress: f32,
    /// The cursor in unit coordinates, 0..1 on each axis.
    pub(crate) cursor: egui::Pos2,
    /// The line under the picture, from a locale key.
    pub(crate) status: Option<&'static str>,
    /// The primary count: selected objects, pieces, findings, files.
    pub(crate) count: u32,
    /// A secondary count: board holes, for example.
    pub(crate) extra: u32,
    /// A third count: fiducials, for example.
    pub(crate) aux: u32,
    /// Up to three labels, each a locale key.
    pub(crate) labels: [&'static str; 3],
    /// How many entries of [`Self::labels`] are visible.
    pub(crate) shown: u8,
    /// Numbers the clip prints, in its own units.
    pub(crate) values: [f32; 3],
    /// Clip-specific switches: visibility, armed, applied, and so on.
    pub(crate) flags: u8,
    /// Where the last clicks landed, in unit coordinates. Draw only the first
    /// [`Self::click_count`]; every one gets the same ring pulse.
    pub(crate) clicks: [egui::Pos2; 3],
    /// How many entries of [`Self::clicks`] are visible.
    pub(crate) click_count: u8,
    /// The two-finger right-click mark, in unit coordinates.
    pub(crate) tap: Option<egui::Pos2>,
}

impl ClipFrame {
    /// An empty frame at `progress`.
    fn at(progress: f32) -> Self {
        Self {
            progress,
            cursor: egui::pos2(0.5, 0.5),
            status: None,
            count: 0,
            extra: 0,
            aux: 0,
            labels: [""; 3],
            shown: 0,
            values: [0.0; 3],
            flags: 0,
            clicks: [egui::Pos2::ZERO; 3],
            click_count: 0,
            tap: None,
        }
    }

    /// Records a click at a unit coordinate.
    fn clicked(mut self, x: f32, y: f32) -> Self {
        if usize::from(self.click_count) < self.clicks.len() {
            self.clicks[usize::from(self.click_count)] = egui::pos2(x, y);
            self.click_count += 1;
        }
        self
    }

    /// Records the two-finger right-click mark at a unit coordinate.
    fn tapped(mut self, x: f32, y: f32) -> Self {
        self.tap = Some(egui::pos2(x, y));
        self
    }
}

/// The phase of a clip, frozen when the reader paused the clips.
///
/// `held` is the time the last running frame saw. While paused, two different `now`
/// values give the same phase, so the picture does not move. On resume the caller
/// carries the paused phase forward as an offset; this function never assumes `now`
/// and the phase share an origin.
pub(crate) fn clip_phase(paused: bool, held: f32, now: f32, duration: f32) -> f32 {
    let at = if paused { held } else { now };
    ((at % duration) / duration).clamp(0.0, 1.0)
}

/// Advances the clip clock by one frame, never by the time spent paused.
///
/// `time` is elapsed clip time and `last_now` the wall clock of the previous
/// frame. A pause moves the wall anchor only, so the first running frame after
/// it adds one frame and continues from the frame that was frozen instead of
/// jumping to the live clock.
pub(crate) fn advance_clip(paused: bool, time: f32, last_now: f32, now: f32) -> (f32, f32) {
    if paused || last_now <= 0.0 {
        (time, now)
    } else {
        (time + (now - last_now).clamp(0.0, 0.1), now)
    }
}

/// How far `t` has come from `start` to `end`, clamped to 0..1.
pub(super) fn between(t: f32, start: f32, end: f32) -> f32 {
    if end <= start {
        return f32::from(t >= end);
    }
    ((t - start) / (end - start)).clamp(0.0, 1.0)
}

/// Whether the timeline has reached `at`.
pub(super) fn reached(t: f32, at: f32) -> bool {
    t >= at
}

/// A point interpolated between two unit coordinates.
pub(super) fn path(a: egui::Pos2, b: egui::Pos2, k: f32) -> egui::Pos2 {
    a + (b - a) * k
}

/// Draws one clip, its caption and the pause toggle.
///
/// A recorded clip plays its embedded frames on the clip's own clock; the
/// drawn animation is the fallback for clips not yet recorded. `on_screen` is
/// false when the page is not the topic on screen or the window is not showing
/// it, so a hidden Help page holds no frame budget. Clicking the picture opens
/// the enlarged modal; the pause button toggles only this clip. It is free
/// rather than a method so a page can be rendered in a test with no shell.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_help_clip(
    ui: &mut egui::Ui,
    clip: HelpClip,
    step: usize,
    steps: usize,
    now: f32,
    clips: &mut HelpClips,
    on_screen: bool,
    theme: Theme,
    localizer: &Localizer,
) {
    let duration = help_video::duration(clip);
    clips.advance(clip, now);
    let phase = clips.phase(clip, duration);
    let width = ui.available_width().clamp(120.0, 320.0);
    let view_h =
        (width * f32::from(help_video::FRAME_HEIGHT) / f32::from(help_video::FRAME_WIDTH)).round();
    let caption_job = clip_caption(
        step,
        steps,
        &localizer.tr(clip.caption()),
        duration,
        theme,
        width - 48.0,
    );
    let caption_galley = ui.painter().layout_job(caption_job);
    let footer_h = (caption_galley.size().y + 12.0).max(34.0);
    let (card, _) =
        ui.allocate_exact_size(egui::vec2(width, view_h + footer_h), egui::Sense::hover());
    // A clip below the scroll viewport is laid out but not looked at; only the
    // ones the painter can see may ask for the next frame.
    let visible = on_screen && ui.is_rect_visible(card);
    let view = egui::Rect::from_min_size(card.min, egui::vec2(width, view_h));
    let footer = egui::Rect::from_min_max(egui::pos2(card.left(), view.bottom()), card.max);
    let footer_fill = crate::windows::help_view::mix_surface(theme);
    let painter = ui.painter_at(card);
    painter.rect_filled(card, egui::CornerRadius::same(10), footer_fill);
    painter.rect_filled(view, egui::CornerRadius::same(10), theme.background());
    if visible {
        paint_clip_surface(ui, &painter, clips, clip, phase, view, theme, localizer);
    }
    painter.hline(
        footer.x_range(),
        footer.top(),
        egui::Stroke::new(1.0, crate::windows::help_view::help_line(theme)),
    );
    paint_clip_badge(&painter, view, duration, theme, localizer);
    painter.galley(
        egui::pos2(
            footer.left() + 11.0,
            footer.center().y - caption_galley.size().y * 0.5,
        ),
        caption_galley,
        theme.text_secondary(),
    );
    painter.rect_stroke(
        card,
        egui::CornerRadius::same(10),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    let open = ui
        .interact(
            view,
            ui.make_persistent_id(("help-clip-open", clip as usize)),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(localizer.tr("help-video-open"));
    open.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            localizer.tr("help-video-open"),
        )
    });
    if open.clicked() {
        clips.open_video = Some((clip, step, steps));
    }
    let control_rect = egui::Rect::from_center_size(
        egui::pos2(footer.right() - 19.0, footer.center().y),
        egui::vec2(22.0, 22.0),
    );
    paint_clip_control(ui, control_rect, clip, clips, theme, localizer);
    // The clip is the animation, so it asks for the next frame itself; a
    // paused clip or one that is not on screen draws once and stops asking.
    if !clips.is_paused(clip) && visible {
        let ms =
            help_video::asset(clip).map_or(16, |asset| u64::from(1000 / u32::from(asset.fps())));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(ms.max(1)));
    }
}

/// Paints one clip frame or fallback drawing into a view rectangle.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_clip_surface(
    ui: &egui::Ui,
    painter: &egui::Painter,
    clips: &mut HelpClips,
    clip: HelpClip,
    phase: f32,
    view: egui::Rect,
    theme: Theme,
    localizer: &Localizer,
) {
    if let Some(asset) = help_video::asset(clip) {
        paint_video_frame(ui, painter, clips, clip, phase, view, theme, asset);
        return;
    }
    let inner = view.shrink(8.0);
    let content = painter.with_clip_rect(view);
    draw::grid(&content, view, theme);
    let frame = clip.state(phase);
    clip.draw(&content, inner, &frame, theme, localizer);
}

/// Paints the current recorded frame and its progress rule inside the view.
#[allow(clippy::too_many_arguments)]
fn paint_video_frame(
    ui: &egui::Ui,
    painter: &egui::Painter,
    clips: &mut HelpClips,
    clip: HelpClip,
    phase: f32,
    view: egui::Rect,
    theme: Theme,
    asset: help_video::VideoAsset,
) {
    let Some((part, index)) = asset.locate(phase) else {
        return;
    };
    let key = clip as usize;
    let marker = (part, index);
    let needs_decode = !clips
        .video_textures
        .get(&key)
        .is_some_and(|(cached, _)| *cached == marker);
    if needs_decode {
        let Some(decoded) = clips.decode_video_frame(clip, asset, part, index) else {
            return;
        };
        let size = [decoded.width() as usize, decoded.height() as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        if let Some((cached, texture)) = clips.video_textures.get_mut(&key) {
            texture.set(image, egui::TextureOptions::LINEAR);
            *cached = marker;
        } else {
            let texture = ui.ctx().load_texture(
                format!("help-video-{}", key),
                image,
                egui::TextureOptions::LINEAR,
            );
            clips.video_textures.insert(key, (marker, texture));
        }
    }
    let Some((_, texture)) = clips.video_textures.get(&key) else {
        return;
    };
    let texture = texture.clone();
    painter.image(
        texture.id(),
        view,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    if phase > 0.0 {
        let bar = egui::Rect::from_min_size(
            egui::pos2(view.left(), view.bottom() - 2.0),
            egui::vec2(view.width() * phase.clamp(0.0, 1.0), 2.0),
        );
        painter.rect_filled(bar, 0.0, theme.accent());
    }
}

/// The small video badge at the view's top-left corner.
pub(crate) fn paint_clip_badge(
    painter: &egui::Painter,
    view: egui::Rect,
    duration: f32,
    theme: Theme,
    localizer: &Localizer,
) {
    let seconds = duration.ceil() as u32;
    let badge_text = format!("▶  {} · 0:{seconds:02}", localizer.tr("help-outline-video"));
    let mut badge_job = egui::text::LayoutJob::default();
    badge_job.append(&badge_text, 0.0, CHECK_LABEL.format(theme.text_secondary()));
    let badge_galley = painter.layout_job(badge_job);
    let badge = egui::Rect::from_min_size(
        egui::pos2(view.left() + 11.0, view.top() + 10.0),
        egui::vec2(badge_galley.size().x + 16.0, 20.0),
    );
    painter.rect_filled(badge, egui::CornerRadius::same(5), theme.background());
    painter.rect_stroke(
        badge,
        egui::CornerRadius::same(5),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        egui::pos2(
            badge.left() + 8.0,
            badge.center().y - badge_galley.size().y * 0.5,
        ),
        badge_galley,
        theme.text_secondary(),
    );
}

/// The play/pause button at its rectangle, for this clip only.
pub(crate) fn paint_clip_control(
    ui: &mut egui::Ui,
    button_rect: egui::Rect,
    clip: HelpClip,
    clips: &mut HelpClips,
    theme: Theme,
    localizer: &Localizer,
) {
    let paused = clips.is_paused(clip);
    let (glyph, hint) = if paused {
        ("▶", "help-clip-play")
    } else {
        ("⏸", "help-clip-pause")
    };
    let control = egui::Button::new(
        egui::RichText::new(glyph)
            .size(10.2)
            .color(theme.text_secondary()),
    )
    .fill(theme.field())
    .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
    .corner_radius(5)
    .min_size(egui::vec2(22.0, 22.0))
    .small();
    let response = ui
        .put(button_rect, control)
        .on_hover_text(localizer.tr(hint));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            localizer.tr(hint),
        )
    });
    if response.clicked() {
        clips.toggle_paused(clip);
    }
}
