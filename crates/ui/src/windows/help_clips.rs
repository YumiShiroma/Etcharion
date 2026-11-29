//! The Help window's animated clips, drawn with the board painter.
//!
//! No video and no images: a clip is arithmetic over its own timeline. [`HelpClip::state`]
//! answers what is visible at a progress from 0 to 1, and [`HelpClip::draw`] turns that
//! answer into rectangles and text. The split is the same one `mode_chips` makes — data
//! first, drawing second — so a clip is tested by comparing frames, without a GPU or a
//! window. A frame is a handful of numbers, labels taken from the locale, a cursor and a
//! status key; nothing here reads the clock or draws a random number.
//!
//! Every frame answers the same question the program answers at that point: a clip may
//! not show a control that does not exist, a count that has not arrived, or a result the
//! code only produces after another gesture.

use crate::*;

use crate::windows::help_type::clip_caption;

mod draw;
mod draw_extra;
mod draw_tools;
mod draw_wires;
#[cfg(test)]
mod tests;

/// One clip in the Help window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HelpClip {
    /// Wheel pan, `Ctrl`+wheel zoom around the cursor, then `F` refits.
    Zoom,
    /// A layer list whose dot hides a row and whose grip reorders a copper row.
    Layers,
    /// One click, then a shift-held rubber band that adds two.
    Select,
    /// Two clicks and a distance readout with its axes.
    Measure,
    /// A trace drawn vertex by vertex and placed with the right button.
    Trace,
    /// Two clicks and a right button that cuts two traces into four pieces.
    Trim,
    /// A 2 by 2 array that gains rails, a bridge and three fiducial marks.
    Panel,
    /// The DFM dock before a run and the checklist after it.
    Dfm,
    /// Arm, pick, drag, undo.
    Move,
    /// Two pads, the armed step, `Apply` and `R12`.
    QuickPart,
    /// A home-plate aperture whose cut and corner change.
    Aperture,
    /// A Gerber export with a file count, a folder and a run.
    Export,
    /// The Stencil layer list: copper, paste and the outline, with no parts row.
    StencilPaste,
    /// A ribbon row lifted by its grip and dropped in another place.
    RibbonDrag,
    /// `Open stencil aperture` arming, collecting pads and opening the window.
    StencilAperture,
    /// The Preferences footer: a dirty layout, `Apply` and its saved note.
    PreferencesApply,
    /// The datum window while it moves the Stencil origin.
    DatumStencil,
    /// The DFM checklist's rule chip and its severity row.
    DfmFilter,
}

impl HelpClip {
    /// Every clip, in reading order.
    pub(crate) const ALL: [Self; 18] = [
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
        Self::StencilPaste,
        Self::RibbonDrag,
        Self::StencilAperture,
        Self::PreferencesApply,
        Self::DatumStencil,
        Self::DfmFilter,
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
            Self::StencilPaste => "help-clip-stencil-paste",
            Self::RibbonDrag => "help-clip-ribbon",
            Self::StencilAperture => "help-clip-stencil-aperture",
            Self::PreferencesApply => "help-clip-preferences",
            Self::DatumStencil => "help-clip-datum",
            Self::DfmFilter => "help-clip-dfm-filter",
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
            Self::Zoom
            | Self::Layers
            | Self::Trace
            | Self::Trim
            | Self::Export
            | Self::RibbonDrag => 5.0,
            Self::Select | Self::Measure | Self::DfmFilter => 4.5,
            Self::Panel
            | Self::Dfm
            | Self::Move
            | Self::QuickPart
            | Self::Aperture
            | Self::StencilPaste
            | Self::StencilAperture
            | Self::PreferencesApply
            | Self::DatumStencil => 5.5,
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
            Self::StencilPaste => stencil_paste(t),
            Self::RibbonDrag => ribbon_drag(t),
            Self::StencilAperture => stencil_aperture(t),
            Self::PreferencesApply => preferences_apply(t),
            Self::DatumStencil => datum_stencil(t),
            Self::DfmFilter => dfm_filter(t),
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

/// Zoom: a wheel pan, then a `Ctrl` zoom at the cursor, then `F` back to 100 %.
fn zoom(t: f32) -> ClipFrame {
    let pan = between(t, 0.02, 0.30);
    let zoom = between(t, 0.34, 0.66);
    let fit = between(t, 0.72, 0.96);
    let percent = if fit > 0.0 {
        100.0 + 140.0 * (1.0 - fit)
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

/// Layers: the dot hides silk, a copper row moves, the list stays top-first.
fn layers(t: f32) -> ClipFrame {
    let hidden = reached(t, 0.24);
    let drag = between(t, 0.38, 0.70);
    let active = reached(t, 0.80);
    let mut frame = ClipFrame::at(t);
    frame.count = 4;
    frame.values = [1.0 - drag, f32::from(hidden), f32::from(active)];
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
        | (u8::from(drag > 0.0 && drag < 1.0) << 3)
        | (u8::from(active) << 4);
    if hidden && drag <= 0.0 {
        frame = frame.clicked(0.04, 0.30);
    }
    frame.cursor = if drag > 0.0 {
        let y = if frame.values[0] < 0.5 {
            0.44
        } else {
            0.19 + 0.25 * drag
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

/// Select: one click, then a shift-held band that adds two more.
fn select(t: f32) -> ClipFrame {
    let clicked = reached(t, 0.12);
    let band = between(t, 0.34, 0.70);
    let mut frame = ClipFrame::at(t);
    frame.count = if band >= 0.30 { 3 } else { u32::from(clicked) };
    frame.values = [band, 0.0, 0.0];
    // Bit 0 click, bit 1 the band is on screen, bit 2 Shift is held.
    frame.flags =
        u8::from(clicked) | (u8::from(band > 0.0 && band < 1.0) << 1) | (u8::from(band > 0.0) << 2);
    if clicked {
        frame = frame.clicked(0.20, 0.40);
    }
    frame.cursor = if clicked && !reached(t, 0.34) {
        egui::pos2(0.20, 0.40)
    } else {
        egui::pos2(0.46 + 0.34 * band, 0.18 + 0.50 * band)
    };
    frame.status = Some(if band > 0.0 {
        "help-clip-select-add"
    } else {
        "panel-selected"
    });
    frame
}

/// Measure: two clicks, then the real numbers; the card waits for the pair.
fn measure(t: f32) -> ClipFrame {
    let first = reached(t, 0.16);
    let second = reached(t, 0.66);
    let travel = between(t, 0.16, 0.66);
    let mut frame = ClipFrame::at(t);
    frame.count = u32::from(first) + u32::from(second);
    // Bit 0 first point, bit 1 both points and the readout.
    frame.flags = u8::from(first) | (u8::from(second) << 1);
    frame.cursor = path(egui::pos2(0.18, 0.72), egui::pos2(0.48, 0.30), travel);
    frame.values = if second {
        [4.20, 3.50, 2.32]
    } else {
        [4.20 * travel, 3.50 * travel, 2.32 * travel]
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

/// Trace: three vertices, the dashes, and the right button that places it.
fn trace(t: f32) -> ClipFrame {
    let count = if reached(t, 0.78) {
        3
    } else if reached(t, 0.52) {
        2
    } else if reached(t, 0.28) {
        1
    } else {
        0
    };
    let placed = reached(t, 0.88);
    let points = [
        egui::pos2(0.16, 0.74),
        egui::pos2(0.40, 0.46),
        egui::pos2(0.62, 0.46),
        egui::pos2(0.80, 0.66),
    ];
    let mut frame = ClipFrame::at(t);
    frame.count = count;
    frame.values = [0.50, f32::from(count as u8), 0.0];
    frame.labels = ["colour-slot-top-copper", "trace-points", "dfm-trace-width"];
    frame.shown = 3;
    // Bit 0 the trace is placed.
    frame.flags = u8::from(placed);
    for point in points.iter().take(count as usize).take(3) {
        frame = frame.clicked(point.x, point.y);
    }
    if placed {
        frame = frame.tapped(0.80, 0.66);
    }
    frame.cursor = if placed {
        egui::pos2(0.80, 0.66)
    } else {
        points[(count as usize).min(3)]
    };
    frame.status = Some(if placed {
        "status-ready"
    } else if count > 0 {
        "help-clip-trace-place"
    } else {
        "trace-points"
    });
    frame
}

/// Trim: two clicks draw the line, the right button cuts and leaves four pieces.
fn trim(t: f32) -> ClipFrame {
    let first = reached(t, 0.10);
    let second = reached(t, 0.40);
    let applied = reached(t, 0.78);
    let mut frame = ClipFrame::at(t);
    frame.count = if applied { 4 } else { 0 };
    // Bit 0 the start is down, bit 1 the end is down, bit 2 the cut is applied.
    frame.flags = u8::from(first) | (u8::from(second) << 1) | (u8::from(applied) << 2);
    frame.cursor = if second {
        egui::pos2(0.84, 0.52)
    } else {
        egui::pos2(0.16 + 0.68 * between(t, 0.10, 0.40), 0.52)
    };
    if first {
        frame = frame.clicked(0.16, 0.52);
    }
    if second {
        frame = frame.clicked(0.84, 0.52);
    }
    if applied {
        frame = frame.tapped(0.84, 0.52);
    }
    frame.status = Some(if applied {
        "trim-pieces"
    } else if second {
        "help-clip-trim-apply"
    } else {
        "help-clip-trim-follow"
    });
    frame
}

/// Panel: four boards land, rails grow, a bridge and three marks follow.
fn panel(t: f32) -> ClipFrame {
    let boards = (between(t, 0.02, 0.40) * 4.0).floor() as u32;
    let rails = reached(t, 0.34);
    let bridge = reached(t, 0.58);
    let fiducial = reached(t, 0.80);
    let mut frame = ClipFrame::at(t);
    frame.count = boards;
    frame.extra = if fiducial { 6 } else { 0 };
    frame.aux = if fiducial { 3 } else { 0 };
    frame.labels = [
        "panel-step-array",
        "panel-step-features",
        "panel-step-result",
    ];
    frame.shown = 3;
    frame.values = [2.0, 2.0, 5.0];
    // Bit 0 rails, bit 1 bridge, bit 2 marks, bit 3 the result card.
    frame.flags = u8::from(rails)
        | (u8::from(bridge) << 1)
        | (u8::from(fiducial) << 2)
        | (u8::from(reached(t, 0.92)) << 3);
    frame.cursor = egui::pos2(0.48, 0.76);
    frame.status = Some(if !rails {
        "panel-step-array"
    } else if !bridge {
        "panel-step-features"
    } else {
        "panel-step-result"
    });
    frame
}

/// DFM: a hero, one run, then the whole report at once.
fn dfm(t: f32) -> ClipFrame {
    let running = reached(t, 0.18);
    let report = reached(t, 0.56);
    let mut frame = ClipFrame::at(t);
    frame.count = if report { 12 } else { 0 };
    frame.extra = if report { 3 } else { 0 };
    frame.aux = if report { 5 } else { 0 };
    frame.labels = ["dfm-panel-hero-ready", "dfm-issues", "dfm-panel-setup"];
    frame.shown = 3;
    frame.values = [f32::from(running), f32::from(report), 12.0];
    // Bit 0 the run started, bit 1 the report is in, bit 2 the checklist is open.
    frame.flags = u8::from(running) | (u8::from(report) << 1) | (u8::from(reached(t, 0.78)) << 2);
    if running {
        frame = frame.clicked(0.24, 0.54);
    }
    frame.cursor = if running {
        egui::pos2(0.62, 0.28)
    } else {
        egui::pos2(0.24, 0.54)
    };
    frame.status = Some(if report {
        "dfm-findings"
    } else if running {
        "action-run-dfm"
    } else {
        "dfm-panel-hero-ready"
    });
    frame
}

/// Move: arm, pick, drag, `Ctrl+Z`; there is no right-click confirmation.
fn movement(t: f32) -> ClipFrame {
    let picked = reached(t, 0.26);
    let dragging = between(t, 0.46, 0.76);
    let dragged = reached(t, 0.76);
    let undone = reached(t, 0.88);
    let offset = if picked && !undone {
        dragging * 1.20
    } else {
        0.0
    };
    let mut frame = ClipFrame::at(t);
    frame.count = u32::from(picked);
    frame.values = [offset, 0.0, 0.0];
    // Bit 0 picked, bit 1 dragging, bit 2 dropped, bit 3 undone.
    frame.flags = u8::from(picked)
        | (u8::from(dragging > 0.0 && !dragged) << 1)
        | (u8::from(dragged) << 2)
        | (u8::from(undone) << 3);
    frame.status = Some(if !picked {
        "status-move-pick"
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
    frame.cursor = egui::pos2(0.35 + 0.30 * dragging, 0.62 - 0.04 * dragging);
    frame
}

/// Quick part: pads, the armed step, `Apply`, then `R12` and a closed window.
fn quick_part(t: f32) -> ClipFrame {
    let first = reached(t, 0.12);
    let second = reached(t, 0.26);
    let window = reached(t, 0.46);
    let applied = reached(t, 0.80);
    let mut frame = ClipFrame::at(t);
    frame.count = u32::from(first) + u32::from(second);
    frame.labels = ["quick-reference", "quick-side", "quick-pins"];
    frame.shown = 3;
    frame.values = [2.0, 2.0, 0.0];
    // Bit 0 first pad, bit 1 second pad, bit 2 the window is open, bit 3 applied.
    frame.flags = u8::from(first)
        | (u8::from(second) << 1)
        | (u8::from(window) << 2)
        | (u8::from(applied) << 3);
    if first {
        frame = frame.clicked(0.14, 0.46);
    }
    if second && !window {
        frame = frame.tapped(0.30, 0.46);
    }
    frame.cursor = if window && !applied {
        egui::pos2(0.74, 0.78)
    } else {
        egui::pos2(0.30, 0.46)
    };
    frame.status = Some(if applied {
        "stencil-paste-created"
    } else if window {
        "action-apply"
    } else if second {
        "help-clip-quick-part-pick"
    } else {
        "action-quick-part"
    });
    frame
}

/// Aperture: the rail on the left, the preview on the right, `Apply to D14`.
fn aperture(t: f32) -> ClipFrame {
    let shape = between(t, 0.24, 0.68);
    let applied = reached(t, 0.84);
    let mut frame = ClipFrame::at(t);
    frame.count = 256;
    frame.extra = 14;
    frame.labels = ["aperture-cut", "aperture-corner-size", "aperture-homeplate"];
    frame.shown = 3;
    frame.values = [1.20 + 0.40 * shape, 0.20 + 0.15 * shape, shape];
    // Bit 0 edited, bit 1 applied; the editor closes on success.
    frame.flags = u8::from(shape > 0.0) | (u8::from(applied) << 1);
    if applied {
        frame = frame.clicked(0.30, 0.78);
    }
    frame.cursor = if applied {
        egui::pos2(0.30, 0.78)
    } else {
        egui::pos2(0.36, 0.56)
    };
    frame.status = Some(if applied {
        "aperture-applied"
    } else {
        "aperture-apply-to"
    });
    frame
}

/// Export: the count is known before the run, the cards are a row, the dialog closes.
fn export(t: f32) -> ClipFrame {
    let typed = between(t, 0.08, 0.42);
    let run = reached(t, 0.62);
    let done = reached(t, 0.74);
    let mut frame = ClipFrame::at(t);
    frame.count = 12;
    frame.labels = ["export-title", "export-format", "export-path"];
    frame.shown = 3;
    frame.values = [12.0, typed, 12.0];
    // Bit 0 the run was pressed, bit 1 the dialog closed after writing.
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

/// Stencil paste: copper, paste and the outline, with no parts row.
fn stencil_paste(t: f32) -> ClipFrame {
    let rows = reached(t, 0.16);
    let paste = reached(t, 0.40);
    let opening = reached(t, 0.60);
    let absent = reached(t, 0.78);
    let mut frame = ClipFrame::at(t);
    frame.count = if rows { 3 } else { 0 };
    frame.extra = u32::from(paste);
    frame.labels = [
        "layer-kind-copper",
        "layer-kind-paste",
        "layer-kind-outline",
    ];
    frame.shown = 3;
    // Bit 0 the rows, bit 1 the paste row, bit 2 the opening, bit 3 parts absent.
    frame.flags = u8::from(rows)
        | (u8::from(paste) << 1)
        | (u8::from(opening) << 2)
        | (u8::from(absent) << 3);
    if paste {
        frame = frame.clicked(0.20, 0.36);
    }
    frame.cursor = if opening {
        egui::pos2(0.58, 0.42)
    } else {
        egui::pos2(0.20, 0.36)
    };
    frame.status = Some(if absent {
        "help-clip-stencil-no-parts"
    } else {
        "help-clip-stencil-paste"
    });
    frame
}

/// Ribbon: a row is lifted by its grip and dropped before another entry.
fn ribbon_drag(t: f32) -> ClipFrame {
    let lifted = between(t, 0.18, 0.42);
    let drop = between(t, 0.42, 0.68);
    let dropped = reached(t, 0.76);
    let mut frame = ClipFrame::at(t);
    frame.count = 1;
    frame.labels = ["action-move", "action-copy", "prefs-ribbon-order-hint"];
    frame.shown = 3;
    frame.values = [lifted, drop, 0.0];
    // Bit 0 lifted, bit 1 dropped.
    frame.flags = u8::from(lifted > 0.0 && !dropped) | (u8::from(dropped) << 1);
    frame.cursor = egui::pos2(0.16, 0.30 + 0.36 * drop);
    frame.status = Some("help-clip-ribbon");
    frame
}

/// Stencil aperture: `Open stencil aperture` arms and collects pads, then opens.
fn stencil_aperture(t: f32) -> ClipFrame {
    let armed = reached(t, 0.12);
    let first = reached(t, 0.32);
    let second = reached(t, 0.50);
    let boxed = reached(t, 0.64);
    let opened = reached(t, 0.86);
    let count = u32::from(first) + u32::from(second) + u32::from(boxed);
    let mut frame = ClipFrame::at(t);
    frame.count = count;
    frame.labels = [
        "action-stencil-aperture",
        "stencil-aperture-confirm",
        "layer-kind-copper",
    ];
    frame.shown = 3;
    frame.extra = count;
    // Bit 0 armed, bit 1 the window opened.
    frame.flags = u8::from(armed) | (u8::from(opened) << 1);
    if first {
        frame = frame.clicked(0.22, 0.40);
    }
    if second {
        frame = frame.clicked(0.52, 0.40);
    }
    if opened {
        frame = frame.tapped(0.52, 0.40);
    }
    frame.cursor = egui::pos2(0.52, 0.40);
    frame.status = Some(if opened {
        "stencil-paste-design-title"
    } else {
        "action-stencil-aperture"
    });
    frame
}

/// Preferences: a dirty layout, `Apply`, and the saved note in the footer.
fn preferences_apply(t: f32) -> ClipFrame {
    let dirty = reached(t, 0.18);
    let applied = between(t, 0.46, 0.58);
    let noted = reached(t, 0.58);
    let closed = reached(t, 0.86);
    let mut frame = ClipFrame::at(t);
    frame.count = 0;
    frame.labels = ["prefs-apply-close", "prefs-apply-saved", "prefs-reset-all"];
    frame.shown = 3;
    frame.values = [applied, f32::from(closed), 0.0];
    // Bit 0 dirty, bit 1 applied, bit 2 the window closed.
    frame.flags = u8::from(dirty) | (u8::from(noted) << 1) | (u8::from(closed) << 2);
    if noted {
        frame = frame.clicked(0.78, 0.82);
    }
    frame.cursor = if noted {
        egui::pos2(0.78, 0.82)
    } else {
        egui::pos2(0.30, 0.50)
    };
    frame.status = Some(if noted {
        "prefs-apply-saved"
    } else {
        "prefs-title"
    });
    frame
}

/// Datum: the window while it moves the Stencil origin and presses `Apply`.
fn datum_stencil(t: f32) -> ClipFrame {
    let picked = reached(t, 0.28);
    let typed = between(t, 0.34, 0.52);
    let applied = reached(t, 0.78);
    let mut frame = ClipFrame::at(t);
    frame.labels = ["origin-datum", "origin-stencil", "datum-apply"];
    frame.shown = 3;
    frame.values = [typed * 12.0, typed * 8.0, f32::from(applied)];
    // Bit 0 picked, bit 1 applied.
    frame.flags = u8::from(picked) | (u8::from(applied) << 1);
    if picked {
        frame = frame.clicked(0.24, 0.38);
    }
    if applied {
        frame = frame.clicked(0.72, 0.82);
    }
    frame.cursor = if applied {
        egui::pos2(0.72, 0.82)
    } else {
        egui::pos2(0.30, 0.48)
    };
    frame.status = Some(if applied {
        "export-datum"
    } else {
        "origin-datum"
    });
    frame
}

/// DFM filter: a rule chip narrows the checklist, its ✕ clears the rule.
fn dfm_filter(t: f32) -> ClipFrame {
    let report = reached(t, 0.14);
    let chip = reached(t, 0.34);
    let narrowed = reached(t, 0.52);
    let cleared = reached(t, 0.76);
    let mut frame = ClipFrame::at(t);
    frame.count = if report { 12 } else { 0 };
    frame.extra = if narrowed && !cleared { 2 } else { 0 };
    frame.aux = if report { 5 } else { 0 };
    frame.labels = ["dfm-issues", "dfm-warnings", "dfm-all"];
    frame.shown = 3;
    // Bit 0 the chip, bit 1 narrowed, bit 2 cleared.
    frame.flags = u8::from(chip) | (u8::from(narrowed) << 1) | (u8::from(cleared) << 2);
    if chip {
        frame = frame.clicked(0.42, 0.24);
    }
    if cleared {
        frame = frame.clicked(0.58, 0.24);
    }
    frame.cursor = if cleared {
        egui::pos2(0.58, 0.24)
    } else {
        egui::pos2(0.42, 0.24)
    };
    frame.status = Some(if cleared {
        "dfm-issues"
    } else {
        "help-clip-dfm-filter"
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
        clip_caption(ui, clip.number(), &localizer.tr(clip.caption()), theme);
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
