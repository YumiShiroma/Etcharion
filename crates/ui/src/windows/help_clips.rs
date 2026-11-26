//! The twelve animated clips the Help window draws with the board painter.
//!
//! No video and no images: a clip is arithmetic over its own timeline. [`HelpClip::state`]
//! answers what is visible at a progress from 0 to 1, and [`HelpClip::draw`] turns that
//! answer into rectangles and text. The split is the same one `mode_chips` makes — data
//! first, drawing second — so a clip is tested by comparing frames, without a GPU or a
//! window. A frame is a handful of numbers, labels taken from the locale, a cursor and a
//! status key; nothing here reads the clock or draws a random number.

use crate::*;

mod draw;
mod draw_tools;
mod draw_wires;
#[cfg(test)]
mod tests;

/// One clip in the Help window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HelpClip {
    /// Wheel pan, `Ctrl`+wheel zoom around the cursor, then `F` refits.
    Zoom,
    /// A layer list whose dot hides a row and whose grip reorders it.
    Layers,
    /// One click, then a rubber band that adds three more.
    Select,
    /// Two clicks and a distance readout with its axes.
    Measure,
    /// A trace drawn vertex by vertex with the aperture strip.
    Trace,
    /// A dashed trim line that turns two traces into four pieces.
    Trim,
    /// A 2 by 2 array that gains a rail, a bridge and a fiducial.
    Panel,
    /// A DFM run whose finding rows appear one after another.
    Dfm,
    /// Arm, pick, confirm, drag, undo.
    Move,
    /// Two pads and the quick-part window with `R12`.
    QuickPart,
    /// A home-plate aperture whose cut and corner change.
    Aperture,
    /// A Gerber export with a folder, a run and a count.
    Export,
}

impl HelpClip {
    /// Every clip, in reading order.
    pub(crate) const ALL: [Self; 12] = [
        Self::Zoom,
        Self::Layers,
        Self::Select,
        Self::Measure,
        Self::Trace,
        Self::Trim,
        Self::Panel,
        Self::Dfm,
        Self::Move,
        Self::QuickPart,
        Self::Aperture,
        Self::Export,
    ];

    /// The numbered hint under the picture.
    pub(crate) fn caption(self) -> &'static str {
        match self {
            Self::Zoom => "help-clip-zoom",
            Self::Layers => "help-clip-layers",
            Self::Select => "help-clip-select",
            Self::Measure => "help-clip-measure",
            Self::Trace => "help-clip-trace",
            Self::Trim => "help-clip-trim",
            Self::Panel => "help-clip-panel",
            Self::Dfm => "help-clip-dfm",
            Self::Move => "help-clip-move",
            Self::QuickPart => "help-clip-quick-part",
            Self::Aperture => "help-clip-aperture",
            Self::Export => "help-clip-export",
        }
    }

    /// The figure number a caption starts with.
    pub(crate) fn number(self) -> usize {
        Self::ALL
            .iter()
            .position(|clip| *clip == self)
            .map_or(0, |index| index + 1)
    }

    /// One loop, in seconds.
    pub(crate) fn duration(self) -> f32 {
        match self {
            Self::Zoom | Self::Layers | Self::Trace | Self::Trim | Self::Export => 5.0,
            Self::Select | Self::Measure => 4.5,
            Self::Panel | Self::Dfm | Self::Move | Self::QuickPart | Self::Aperture => 5.5,
        }
    }

    /// The frame at a progress from 0 to 1.
    ///
    /// The same progress always gives the same frame: no clock, no randomness, and the
    /// value is clamped, so `-1` is the start and `2` is the end.
    pub(crate) fn state(self, progress: f32) -> ClipFrame {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Zoom => zoom(t),
            Self::Layers => layers(t),
            Self::Select => select(t),
            Self::Measure => measure(t),
            Self::Trace => trace(t),
            Self::Trim => trim(t),
            Self::Panel => panel(t),
            Self::Dfm => dfm(t),
            Self::Move => movement(t),
            Self::QuickPart => quick_part(t),
            Self::Aperture => aperture(t),
            Self::Export => export(t),
        }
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
/// values give the same phase, so the picture does not move; while running, `now` is
/// the only input.
pub(crate) fn clip_phase(paused: bool, held: f32, now: f32, duration: f32) -> f32 {
    let at = if paused { held } else { now };
    ((at % duration) / duration).clamp(0.0, 1.0)
}

/// How far `t` has come from `start` to `end`, clamped to 0..1.
fn between(t: f32, start: f32, end: f32) -> f32 {
    if end <= start {
        return f32::from(t >= end);
    }
    ((t - start) / (end - start)).clamp(0.0, 1.0)
}

/// Whether the timeline has reached `at`.
fn reached(t: f32, at: f32) -> bool {
    t >= at
}

/// A point interpolated between two unit coordinates.
fn path(a: egui::Pos2, b: egui::Pos2, k: f32) -> egui::Pos2 {
    a + (b - a) * k
}

/// Zoom: a pan, then a `Ctrl` zoom at the cursor, then `F`.
fn zoom(t: f32) -> ClipFrame {
    let pan = between(t, 0.02, 0.30);
    let zoom = between(t, 0.34, 0.66);
    let fit = between(t, 0.72, 0.94);
    let percent = if fit > 0.0 {
        240.0 - 150.0 * fit
    } else if zoom > 0.0 {
        100.0 + 140.0 * zoom
    } else {
        100.0
    };
    let mut frame = ClipFrame::at(t);
    frame.values = [percent, pan, fit];
    frame.cursor = if zoom > 0.0 || fit > 0.0 {
        egui::pos2(0.62, 0.46)
    } else {
        path(egui::pos2(0.32, 0.68), egui::pos2(0.62, 0.46), pan)
    };
    frame.flags = if t < 0.34 {
        1
    } else if t < 0.72 {
        2
    } else {
        4
    };
    frame.status = Some(match frame.flags {
        1 => "help-clip-zoom-pan",
        2 => "help-clip-zoom-ctrl",
        _ => "help-clip-zoom-fit",
    });
    frame
}

/// Layers: the dot hides silk, the grip lifts the drill row, the row becomes active.
fn layers(t: f32) -> ClipFrame {
    let hidden = reached(t, 0.28);
    let drag = between(t, 0.40, 0.72);
    let active = reached(t, 0.80);
    let mut frame = ClipFrame::at(t);
    frame.count = 3;
    frame.values = [2.0 - 2.0 * drag, f32::from(hidden), f32::from(active)];
    frame.labels = [
        "colour-slot-top-copper",
        "colour-slot-silkscreen",
        "layer-kind-drill",
    ];
    frame.shown = 3;
    // Bit 0 top visible, bit 1 silk visible, bit 2 drill visible, bit 3 dragging,
    // bit 4 the dragged row is active.
    frame.flags = 1
        | (u8::from(!hidden) << 1)
        | (1 << 2)
        | (u8::from(drag > 0.0) << 3)
        | (u8::from(active) << 4);
    if hidden && drag <= 0.0 {
        frame = frame.clicked(0.04, 0.30);
    }
    frame.cursor = if drag > 0.0 {
        let y = if frame.values[0] < 0.5 {
            0.19
        } else {
            0.60 - 0.02 * (2.0 - frame.values[0])
        };
        egui::pos2(0.10, y)
    } else {
        egui::pos2(0.10, 0.50)
    };
    frame.status = Some(if drag > 0.0 {
        "help-clip-layers-grip"
    } else {
        "help-clip-layers-dot"
    });
    frame
}

/// Select: one click, then a rubber band that adds three.
fn select(t: f32) -> ClipFrame {
    let clicked = reached(t, 0.12);
    let band = between(t, 0.34, 0.74);
    let extra = u32::from(band >= 0.30) + u32::from(band >= 0.55) + u32::from(band >= 0.85);
    let mut frame = ClipFrame::at(t);
    frame.count = if clicked { 1 + extra } else { 0 };
    frame.values = [band, 0.0, 0.0];
    frame.flags = u8::from(clicked) | (u8::from(band > 0.0) << 1) | (u8::from(band >= 1.0) << 2);
    if clicked {
        frame = frame.clicked(0.20, 0.40);
    }
    frame.cursor = if clicked && !reached(t, 0.34) {
        egui::pos2(0.20, 0.40)
    } else {
        egui::pos2(0.46 + 0.48 * band, 0.18 + 0.60 * band)
    };
    frame.status = Some("panel-selected");
    frame
}

/// Measure: two clicks, then the distance and its components.
fn measure(t: f32) -> ClipFrame {
    let first = reached(t, 0.16);
    let second = reached(t, 0.66);
    let travel = between(t, 0.16, 0.66);
    let mut frame = ClipFrame::at(t);
    frame.count = u32::from(first) + u32::from(second);
    frame.flags = u8::from(first) | (u8::from(second) << 1);
    frame.cursor = path(egui::pos2(0.18, 0.72), egui::pos2(0.48, 0.30), travel);
    frame.values = if first {
        [4.20 * travel, 3.50 * travel, 2.32 * travel]
    } else {
        [0.0; 3]
    };
    if first {
        frame = frame.clicked(0.18, 0.72);
    }
    if second {
        frame = frame.clicked(0.48, 0.30);
    }
    frame.status = Some("measure-title");
    frame
}

/// Trace: three vertices with the live segment in dashes, then the right click.
fn trace(t: f32) -> ClipFrame {
    let count = if reached(t, 0.80) {
        3
    } else if reached(t, 0.56) {
        2
    } else if reached(t, 0.30) {
        1
    } else {
        0
    };
    let done = reached(t, 0.86);
    let points = [
        egui::pos2(0.16, 0.74),
        egui::pos2(0.40, 0.46),
        egui::pos2(0.62, 0.46),
        egui::pos2(0.80, 0.66),
    ];
    let mut frame = ClipFrame::at(t);
    frame.count = count;
    frame.values = [0.30, f32::from(count as u8), 0.0];
    frame.labels = ["colour-slot-top-copper", "trace-points", "dfm-trace-width"];
    frame.shown = 3;
    frame.flags = u8::from(done);
    for point in points.iter().take(count as usize).take(3) {
        frame = frame.clicked(point.x, point.y);
    }
    frame.cursor = points[(count as usize).min(3)];
    frame.status = Some("trace-points");
    frame
}

/// Trim: a dashed line crosses two traces, then four pieces remain.
fn trim(t: f32) -> ClipFrame {
    let line = between(t, 0.10, 0.38);
    let applied = reached(t, 0.68);
    let mut frame = ClipFrame::at(t);
    frame.count = if applied {
        4
    } else if line >= 1.0 {
        2
    } else {
        0
    };
    frame.flags = u8::from(line >= 1.0) | (u8::from(applied) << 1);
    frame.cursor = egui::pos2(0.16 + 0.68 * line, 0.52);
    if line > 0.0 {
        frame = frame.clicked(0.16, 0.52);
    }
    if applied {
        frame = frame.tapped(0.82, 0.70);
    }
    frame.status = Some("trim-pieces");
    frame
}

/// Panel: four boards land, the rail grows, a bridge and a fiducial follow.
fn panel(t: f32) -> ClipFrame {
    let boards = (between(t, 0.02, 0.40) * 4.0).floor() as u32;
    let rails = reached(t, 0.34);
    let bridge = reached(t, 0.58);
    let fiducial = reached(t, 0.80);
    let mut frame = ClipFrame::at(t);
    frame.count = boards;
    frame.extra = if bridge { 3 } else { 0 };
    frame.aux = u32::from(fiducial);
    frame.labels = ["panel-step-array", "panel-rail", "panel-fiducial"];
    frame.shown = 3;
    frame.values = [2.0, 2.0, 5.0];
    // Bit 0 rails, bit 1 bridge, bit 2 fiducial.
    frame.flags = u8::from(rails) | (u8::from(bridge) << 1) | (u8::from(fiducial) << 2);
    frame.cursor = egui::pos2(0.48, 0.76);
    frame.status = Some("panel-step-array");
    frame
}

/// DFM: the run fills three finding rows with a beat between them.
fn dfm(t: f32) -> ClipFrame {
    let running = reached(t, 0.16);
    let count = if running {
        (((t - 0.16) / 0.18).floor() as u32 + 1).min(3)
    } else {
        0
    };
    let mut frame = ClipFrame::at(t);
    frame.count = count;
    frame.extra = 3;
    frame.labels = ["dfm-profile-editor", "dfm-findings", "action-run-dfm"];
    frame.shown = 3;
    frame.values = [count as f32, 3.0, 0.0];
    frame.flags = u8::from(running) | (u8::from(reached(t, 0.72)) << 1);
    if running {
        frame = frame.clicked(0.21, 0.36);
    }
    frame.cursor = if running {
        egui::pos2(0.62, 0.28)
    } else {
        egui::pos2(0.21, 0.36)
    };
    frame.status = Some("dfm-findings");
    frame
}

/// Move: the command arms, a click picks, the right button confirms, `Ctrl+Z` returns.
fn movement(t: f32) -> ClipFrame {
    let picked = reached(t, 0.26);
    let confirmed = reached(t, 0.46);
    let dragged = reached(t, 0.62);
    let undone = reached(t, 0.86);
    let offset = if confirmed && !undone {
        between(t, 0.56, 0.80) * 1.20
    } else {
        0.0
    };
    let mut frame = ClipFrame::at(t);
    frame.count = u32::from(picked);
    frame.values = [offset, 0.0, 0.0];
    frame.flags = u8::from(picked)
        | (u8::from(confirmed) << 1)
        | (u8::from(dragged) << 2)
        | (u8::from(undone) << 3);
    frame.status = Some(if !picked {
        "status-move-pick"
    } else if !confirmed {
        "status-picked"
    } else if !dragged {
        "status-move"
    } else if !undone {
        "status-moving"
    } else {
        "status-ready"
    });
    if picked {
        frame = frame.clicked(0.35, 0.62);
    }
    if confirmed && !dragged && !undone {
        frame = frame.tapped(0.62, 0.40);
    }
    frame.cursor = egui::pos2(
        0.35 + 0.30 * between(t, 0.56, 0.80),
        0.62 - 0.04 * between(t, 0.56, 0.80),
    );
    frame
}

/// Quick part: two pads, a right click, `R12`, then the part outline.
fn quick_part(t: f32) -> ClipFrame {
    let first = reached(t, 0.12);
    let second = reached(t, 0.26);
    let window = reached(t, 0.46);
    let part = reached(t, 0.82);
    let mut frame = ClipFrame::at(t);
    frame.count = u32::from(first) + u32::from(second);
    frame.labels = ["quick-reference", "quick-side", "quick-pins"];
    frame.shown = 3;
    frame.values = [2.0, 12.0, 0.0];
    frame.flags =
        u8::from(first) | (u8::from(second) << 1) | (u8::from(window) << 2) | (u8::from(part) << 3);
    if first {
        frame = frame.clicked(0.14, 0.46);
    }
    if second {
        frame = frame.clicked(0.30, 0.46);
        if !window {
            frame = frame.tapped(0.30, 0.46);
        }
    }
    frame.cursor = if window {
        egui::pos2(0.74, 0.55)
    } else {
        egui::pos2(0.30, 0.46)
    };
    frame.status = Some("action-quick-part");
    frame
}

/// Aperture: the cut and the corner grow, then `Применить к D14 · 256 объектов`.
fn aperture(t: f32) -> ClipFrame {
    let shape = between(t, 0.28, 0.72);
    let applied = reached(t, 0.84);
    let mut frame = ClipFrame::at(t);
    frame.count = 256;
    frame.extra = 14;
    frame.labels = ["aperture-cut", "aperture-corner-size", "aperture-homeplate"];
    frame.shown = 3;
    frame.values = [1.20 + 0.40 * shape, 0.20 + 0.15 * shape, shape];
    frame.flags = u8::from(shape > 0.0) | (u8::from(applied) << 1);
    if applied {
        frame = frame.clicked(0.70, 0.76);
    }
    frame.cursor = if applied {
        egui::pos2(0.70, 0.76)
    } else {
        egui::pos2(0.48, 0.50)
    };
    frame.status = Some(if applied {
        "aperture-applied"
    } else {
        "aperture-homeplate"
    });
    frame
}

/// Export: the path fills, the run writes twelve files, the status names them.
fn export(t: f32) -> ClipFrame {
    let typed = between(t, 0.08, 0.34);
    let run = reached(t, 0.54);
    let done = reached(t, 0.80);
    let count = if done {
        12
    } else if run {
        ((t - 0.54) / 0.26 * 12.0).floor() as u32
    } else {
        0
    };
    let mut frame = ClipFrame::at(t);
    frame.count = count;
    frame.labels = ["export-title", "export-format", "export-path"];
    frame.shown = 3;
    frame.values = [count as f32, typed, 12.0];
    frame.flags = u8::from(run) | (u8::from(done) << 1);
    if run {
        frame = frame.clicked(0.70, 0.78);
    }
    frame.cursor = if run {
        egui::pos2(0.70, 0.78)
    } else {
        egui::pos2(0.55, 0.30)
    };
    frame.status = Some(if done {
        "status-exported"
    } else {
        "export-run"
    });
    frame
}

/// Draws one clip, its numbered caption and the pause toggle.
///
/// The caller owns the clock and freezes it while `paused` is set; this function
/// only asks for the next frame while the reader is watching. It is free rather
/// than a method so a page can be rendered in a test with no shell.
pub(crate) fn draw_help_clip(
    ui: &mut egui::Ui,
    clip: HelpClip,
    now: f32,
    paused: &mut bool,
    clip_time: f32,
    theme: Theme,
    localizer: &Localizer,
) {
    let phase = clip_phase(*paused, clip_time, now, clip.duration());
    let frame = clip.state(phase);
    let width = ui.available_width().min(360.0);
    let height = if width < 340.0 { 200.0 } else { 220.0 };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, theme.background());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(1.0, theme.panel_stroke()),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink(8.0);
    let content = painter.with_clip_rect(inner);
    draw::grid(&content, inner, theme);
    clip.draw(&content, inner, &frame, theme, localizer);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(clip.number().to_string())
                .size(9.5)
                .monospace()
                .color(theme.accent()),
        );
        ui.label(
            egui::RichText::new(format!("— {}", localizer.tr(clip.caption())))
                .size(9.5)
                .color(theme.text_secondary()),
        );
        let (glyph, hint) = if *paused {
            ("▶", "help-clip-play")
        } else {
            ("⏸", "help-clip-pause")
        };
        if ui
            .small_button(glyph)
            .on_hover_text(localizer.tr(hint))
            .clicked()
        {
            *paused = !*paused;
        }
    });
    ui.add_space(4.0);
    // The clip is the animation, so it asks for the next frame itself; a
    // paused clip draws once and then stops asking.
    if !*paused {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
}
