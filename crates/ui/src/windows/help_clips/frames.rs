//! The frames of the Help clips: one gesture per clip, as arithmetic.
//!
//! A frame answers what is visible at a progress from 0 to 1; nothing here reads
//! the clock or draws. Splitting a gesture into its own clip is therefore a
//! matter of one more function, not one more picture: the painter in `draw`
//! switches on the same flags a whole gesture would set.

use super::{ClipFrame, HelpClip, between, path, reached};
use crate::*;

/// The frame of `clip` at `progress`.
pub(super) fn state(clip: HelpClip, progress: f32) -> ClipFrame {
    let t = progress.clamp(0.0, 1.0);
    match clip {
        HelpClip::Pan => pan(t),
        HelpClip::ZoomAt => zoom_at(t),
        HelpClip::Fit => fit(t),
        HelpClip::LayersHide => layers_hide(t),
        HelpClip::LayersReorder => layers_reorder(t),
        HelpClip::Pick => pick(t),
        HelpClip::Box => box_select(t),
        HelpClip::Measure => measure(t),
        HelpClip::TraceDraw => trace_draw(t),
        HelpClip::TracePlace => trace_place(t),
        HelpClip::TrimLine => trim_line(t),
        HelpClip::TrimCut => trim_cut(t),
        HelpClip::Panel => panel(t),
        HelpClip::Dfm => dfm(t),
        HelpClip::Move => movement(t),
        HelpClip::QuickPartPick => quick_part_pick(t),
        HelpClip::QuickPartApply => quick_part_apply(t),
        HelpClip::ApertureEdit => aperture_edit(t),
        HelpClip::ApertureApply => aperture_apply(t),
        HelpClip::Export => export(t),
        HelpClip::StencilPaste => stencil_paste(t),
        HelpClip::RibbonDrag => ribbon_drag(t),
        HelpClip::StencilAperture => stencil_aperture(t),
        HelpClip::PreferencesApply => preferences_apply(t),
        HelpClip::DatumStencil => datum_stencil(t),
        HelpClip::DfmFilter => dfm_filter(t),
        HelpClip::StartImport
        | HelpClip::ReportsTabs
        | HelpClip::ReportsSave
        | HelpClip::ShortcutsOpen
        | HelpClip::LimitNcMill
        | HelpClip::ReportProblem
        | HelpClip::SaveProject => export(t),
        HelpClip::WindowPanels | HelpClip::HiddenLayer => layers_hide(t),
        HelpClip::SelectFilter => pick(t),
        HelpClip::PanelSetup => panel(t),
        HelpClip::StencilFiducial => stencil_aperture(t),
    }
}

/// Pan: the wheel moves the board one axis; `Shift` would swap the axis.
fn pan(t: f32) -> ClipFrame {
    let travel = between(t, 0.10, 0.90);
    let mut frame = ClipFrame::at(t);
    frame.values = [100.0, travel, 0.0];
    frame.cursor = path(egui::pos2(0.32, 0.68), egui::pos2(0.62, 0.46), travel);
    frame.flags = 1;
    frame.status = Some("help-clip-zoom-pan");
    frame
}

/// Zoom at the pointer: `Ctrl` with the wheel, the anchor stays still.
fn zoom_at(t: f32) -> ClipFrame {
    let zoom = between(t, 0.10, 0.90);
    let mut frame = ClipFrame::at(t);
    frame.values = [100.0 + 140.0 * zoom, 0.0, 0.0];
    frame.cursor = egui::pos2(0.62, 0.46);
    frame.flags = 2;
    frame.status = Some("help-clip-zoom-ctrl");
    frame
}

/// Fit: `F` returns the board to the free area between the panels.
fn fit(t: f32) -> ClipFrame {
    let back = between(t, 0.10, 0.90);
    let mut frame = ClipFrame::at(t);
    frame.values = [240.0 - 140.0 * back, 0.0, 1.0];
    frame.cursor = egui::pos2(0.62, 0.46);
    frame.flags = 4;
    frame.status = Some("help-clip-zoom-fit");
    frame
}

/// Hide: the dot takes one row out of the drawing; the row stays.
fn layers_hide(t: f32) -> ClipFrame {
    let hidden = reached(t, 0.45);
    let active = reached(t, 0.80);
    let mut frame = ClipFrame::at(t);
    frame.count = 4;
    frame.values = [1.0, f32::from(hidden), f32::from(active)];
    frame.labels = [
        "colour-slot-top-copper",
        "colour-slot-silkscreen",
        "layer-kind-drill",
    ];
    frame.shown = 3;
    // Bit 0 top visible, bit 1 silk visible, bit 2 drill visible, bit 4 the row is active.
    frame.flags = 1 | (u8::from(!hidden) << 1) | (1 << 2) | (u8::from(active) << 4);
    if hidden {
        frame = frame.clicked(0.04, 0.30);
    }
    frame.cursor = egui::pos2(0.10, 0.50);
    frame.status = Some("help-clip-layers-dot");
    frame
}

/// Reorder: the grip drags a copper row to another place in the stack.
fn layers_reorder(t: f32) -> ClipFrame {
    let drag = between(t, 0.12, 0.78);
    let active = reached(t, 0.86);
    let mut frame = ClipFrame::at(t);
    frame.count = 4;
    frame.values = [1.0 - drag, 0.0, f32::from(active)];
    frame.labels = [
        "colour-slot-top-copper",
        "colour-slot-silkscreen",
        "layer-kind-drill",
    ];
    frame.shown = 3;
    // All rows visible, bit 3 dragging, bit 4 the dragged row is active.
    frame.flags = 1
        | (1 << 1)
        | (1 << 2)
        | (u8::from(drag > 0.0 && drag < 1.0) << 3)
        | (u8::from(active) << 4);
    frame.cursor = egui::pos2(0.10, 0.19 + 0.25 * drag);
    frame.status = Some("help-clip-layers-grip");
    frame
}

/// Pick: one click picks the object under the pointer.
fn pick(t: f32) -> ClipFrame {
    let clicked = reached(t, 0.40);
    let mut frame = ClipFrame::at(t);
    frame.count = u32::from(clicked);
    frame.flags = u8::from(clicked);
    if clicked {
        frame = frame.clicked(0.20, 0.40);
    }
    frame.cursor = egui::pos2(0.20, 0.40);
    frame.status = Some("panel-selected");
    frame
}

/// Box: `Shift` with a rubber band adds an area to the set.
fn box_select(t: f32) -> ClipFrame {
    let band = between(t, 0.12, 0.78);
    let mut frame = ClipFrame::at(t);
    frame.count = if band >= 0.30 { 3 } else { 1 };
    frame.values = [band, 0.0, 0.0];
    // Bit 1 the band is on screen, bit 2 Shift is held.
    frame.flags = 1 | (u8::from(band > 0.0 && band < 1.0) << 1) | (1 << 2);
    frame.cursor = egui::pos2(0.46 + 0.34 * band, 0.18 + 0.50 * band);
    frame.status = Some("help-clip-select-add");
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

/// Trace: each click adds a vertex; the line follows the pointer.
fn trace_draw(t: f32) -> ClipFrame {
    let count = if reached(t, 0.72) {
        3
    } else if reached(t, 0.46) {
        2
    } else if reached(t, 0.24) {
        1
    } else {
        0
    };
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
    for point in points.iter().take(count as usize).take(3) {
        frame = frame.clicked(point.x, point.y);
    }
    frame.cursor = points[(count as usize).min(3)];
    frame.status = Some(if count > 0 {
        "help-clip-trace-place"
    } else {
        "trace-points"
    });
    frame
}

/// Trace, placed: the right button ends the line.
fn trace_place(t: f32) -> ClipFrame {
    let placed = reached(t, 0.50);
    let mut frame = ClipFrame::at(t);
    frame.count = 3;
    frame.values = [0.50, 3.0, 0.0];
    frame.labels = ["colour-slot-top-copper", "trace-points", "dfm-trace-width"];
    frame.shown = 3;
    frame.flags = u8::from(placed);
    for point in [
        egui::pos2(0.16, 0.74),
        egui::pos2(0.40, 0.46),
        egui::pos2(0.62, 0.46),
    ] {
        frame = frame.clicked(point.x, point.y);
    }
    if placed {
        frame = frame.tapped(0.80, 0.66);
    }
    frame.cursor = egui::pos2(0.80, 0.66);
    frame.status = Some(if placed {
        "status-ready"
    } else {
        "help-clip-trace-place"
    });
    frame
}

/// Trim, line: two clicks set the segment across the traces.
fn trim_line(t: f32) -> ClipFrame {
    let first = reached(t, 0.12);
    let second = reached(t, 0.55);
    let mut frame = ClipFrame::at(t);
    // Bit 0 the line is on screen, bit 1 the end is down.
    frame.flags = u8::from(first) | (u8::from(second) << 1);
    frame.cursor = egui::pos2(0.16 + 0.68 * between(t, 0.12, 0.55), 0.52);
    if first {
        frame = frame.clicked(0.16, 0.52);
    }
    if second {
        frame = frame.clicked(0.84, 0.52);
    }
    frame.status = Some(if second {
        "help-clip-trim-apply"
    } else {
        "help-clip-trim-follow"
    });
    frame
}

/// Trim, cut: the right button cuts along the placed line.
fn trim_cut(t: f32) -> ClipFrame {
    let cut = reached(t, 0.50);
    let mut frame = ClipFrame::at(t);
    frame.count = if cut { 4 } else { 0 };
    // Bit 0 the line, bit 1 the line is complete, bit 2 the cut is applied.
    frame.flags = 1 | (1 << 1) | (u8::from(cut) << 2);
    frame.cursor = egui::pos2(0.84, 0.52);
    frame = frame.clicked(0.16, 0.52);
    frame = frame.clicked(0.84, 0.52);
    if cut {
        frame = frame.tapped(0.84, 0.52);
    }
    frame.status = Some(if cut {
        "trim-pieces"
    } else {
        "help-clip-trim-apply"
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

/// Quick part, gathering: two pads picked, then the right button arms the window.
fn quick_part_pick(t: f32) -> ClipFrame {
    let first = reached(t, 0.14);
    let second = reached(t, 0.32);
    let window = reached(t, 0.55);
    let mut frame = ClipFrame::at(t);
    frame.count = u32::from(first) + u32::from(second);
    frame.labels = ["quick-reference", "quick-side", "quick-pins"];
    frame.shown = 3;
    frame.values = [2.0, 2.0, 0.0];
    // Bit 0 first pad, bit 1 second pad, bit 2 the window is open.
    frame.flags = u8::from(first) | (u8::from(second) << 1) | (u8::from(window) << 2);
    if first {
        frame = frame.clicked(0.14, 0.46);
    }
    if second && !window {
        frame = frame.tapped(0.30, 0.46);
    }
    frame.cursor = if window {
        egui::pos2(0.74, 0.78)
    } else {
        egui::pos2(0.30, 0.46)
    };
    frame.status = Some(if window {
        "action-apply"
    } else if second {
        "help-clip-quick-part-pick"
    } else {
        "action-quick-part"
    });
    frame
}

/// Quick part, applying: `Apply` names the part `R12` and closes the window.
fn quick_part_apply(t: f32) -> ClipFrame {
    let applied = reached(t, 0.50);
    let mut frame = ClipFrame::at(t);
    frame.count = 2;
    frame.labels = ["quick-reference", "quick-side", "quick-pins"];
    frame.shown = 3;
    frame.values = [2.0, 2.0, 0.0];
    // Bit 0 first pad, bit 1 second pad, bit 2 the window, bit 3 applied.
    frame.flags = 1 | (1 << 1) | (1 << 2) | (u8::from(applied) << 3);
    frame.cursor = egui::pos2(0.74, 0.78);
    frame.status = Some(if applied {
        "stencil-paste-created"
    } else {
        "action-apply"
    });
    frame
}

/// Aperture, editing: the cut and the corner change the home plate.
fn aperture_edit(t: f32) -> ClipFrame {
    let shape = between(t, 0.15, 0.85);
    let mut frame = ClipFrame::at(t);
    frame.count = 256;
    frame.extra = 14;
    frame.labels = ["aperture-cut", "aperture-corner-size", "aperture-homeplate"];
    frame.shown = 3;
    frame.values = [1.20 + 0.40 * shape, 0.20 + 0.15 * shape, shape];
    // Bit 0 edited; the editor stays open.
    frame.flags = u8::from(shape > 0.0);
    frame.cursor = egui::pos2(0.36, 0.56);
    frame.status = Some("aperture-apply-to");
    frame
}

/// Aperture, applied: `Apply to D14` rewrites its objects and closes.
fn aperture_apply(t: f32) -> ClipFrame {
    let applied = reached(t, 0.50);
    let mut frame = ClipFrame::at(t);
    frame.count = 256;
    frame.extra = 14;
    frame.labels = ["aperture-cut", "aperture-corner-size", "aperture-homeplate"];
    frame.shown = 3;
    frame.values = [1.60, 0.35, 1.0];
    // Bit 0 edited, bit 1 applied: the editor closes on success.
    frame.flags = 1 | (u8::from(applied) << 1);
    frame.cursor = egui::pos2(0.30, 0.78);
    if applied {
        frame = frame.clicked(0.30, 0.78);
    }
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

/// Stencil aperture: `New stencil aperture` arms and collects pads, then opens.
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
