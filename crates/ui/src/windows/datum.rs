//! The datum dialog.
//!
//! The dialog holds two pick buttons, the picked point, a hint and two fields,
//! so it opens at 400 by 320; the picked point has its own row even when no
//! point is picked yet, which is what keeps the frame from changing height
//! between the empty form and the filled one.

use super::stable_window::{WindowSize, bound_content, keep_window_rect, sized_window};
use crate::*;

/// The stable size of the datum dialog: a pick row, the picked point, the hint,
/// the two coordinates and Apply; a drag may reach 560 by 480 and never below
/// 340 by 260, where the hint still wraps inside the frame.
pub(crate) const DATUM_WINDOW: WindowSize =
    WindowSize::new([400.0, 320.0], [340.0, 260.0], [560.0, 480.0]);

/// Height of the row that names the picked point.
const PICK_ROW_HEIGHT: f32 = 18.0;

/// Whether the datum window is open on the next frame.
///
/// The close button and `Apply` both end the question. `Apply` used to clear
/// the flag from inside the window, and the end of the frame then set it again
/// from the window's own `open`, so the window came back and could be applied
/// twice.
fn window_survives(open: bool, applied: bool) -> bool {
    open && !applied
}

impl Shell {
    /// Datum: give one point explicit coordinates and move the space origin.
    pub(crate) fn datum_window(&mut self, ctx: &egui::Context) {
        let mut open = self.origins_ui.show;
        let mut applied = false;
        let screen = crate::window_area(&self.layout, ctx);
        let target = DATUM_WINDOW.open_rect(self.layout.windows.get("datum").copied(), screen);
        let forcing = self.origins_ui.rect_force.step(open, target);
        let window = sized_window(
            self.localizer.tr("origin-datum"),
            "datum",
            DATUM_WINDOW,
            target,
            forcing,
        )
        .open(&mut open);
        let shown = window.show(ctx, |ui| {
            bound_content(ui, target);
            ui.horizontal(|ui| {
                if ui.button(self.localizer.tr("datum-pick")).clicked() {
                    self.origins_ui.pick = self.cursor.world;
                }
                // The lower-left corner of the board, which is where a CAM
                // operator datums a job: the file's own zero is wherever the
                // CAD happened to put it, and Altium often leaves the board
                // two hundred millimetres away from it.
                if ui.button(self.localizer.tr("datum-board-corner")).clicked()
                    && let Some(bounds) = self.board_corner()
                {
                    self.origins_ui.pick = Some([bounds[0], bounds[1]]);
                    self.origins_ui.x_mm = 0.0;
                    self.origins_ui.y_mm = 0.0;
                }
            });
            // The point keeps its row whether or not one is picked: the form and
            // the picked form are the same height.
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), PICK_ROW_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    if let Some(pick) = self.origins_ui.pick {
                        ui.monospace(format!("{:.3} · {:.3} mm", pick[0], pick[1]));
                    }
                },
            );
            ui.label(self.localizer.tr("datum-hint"));
            let kind = crate::origins_ui::datum_kind(self.mode);
            ui.label(self.localizer.tr_args(
                "datum-target",
                &[(
                    "origin",
                    self.localizer.tr(crate::origins_ui::origin_key(kind)),
                )],
            ));
            if kind == OriginKind::Stencil {
                if self.board.origins.stencil().is_some() {
                    ui.label(self.localizer.tr("datum-clear-hint"));
                    if ui.button(self.localizer.tr("datum-clear")).clicked() {
                        crate::documents::write_datum(
                            &mut self.board,
                            self.ui.documents.active,
                            OriginKind::Stencil,
                            None,
                        );
                        self.refresh_overlay();
                    }
                } else {
                    // The stencil job has no datum of its own yet; the readout
                    // and the export follow the project origin until one is set.
                    ui.label(self.localizer.tr("datum-stencil-follows"));
                }
            }
            egui::Grid::new("datum-grid")
                .num_columns(2)
                .spacing([8.0, 3.0])
                .show(ui, |ui| {
                    ui.label("X");
                    ui.add(egui::DragValue::new(&mut self.origins_ui.x_mm).speed(0.01));
                    ui.end_row();
                    ui.label("Y");
                    ui.add(egui::DragValue::new(&mut self.origins_ui.y_mm).speed(0.01));
                    ui.end_row();
                });
            let apply = ui.button(self.localizer.tr("datum-apply")).clicked();
            if apply && let Some(pick) = self.origins_ui.pick {
                let point = Point::new(
                    Nm::new(((pick[0] - self.origins_ui.x_mm) * 1_000_000.0) as i64),
                    Nm::new(((pick[1] - self.origins_ui.y_mm) * 1_000_000.0) as i64),
                );
                crate::documents::write_datum(
                    &mut self.board,
                    self.ui.documents.active,
                    kind,
                    Some(point),
                );
                self.refresh_overlay();
                applied = true;
            }
        });
        let keep = keep_window_rect(
            &mut self.origins_ui.rect_force,
            DATUM_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("datum") != Some(&keep) {
            self.layout.windows.insert("datum".to_owned(), keep);
        }
        self.origins_ui.show = window_survives(open, applied);
    }

    /// The lower-left corner of the board, in world millimetres.
    fn board_corner(&self) -> Option<[f32; 2]> {
        let corner = self.board.datum_corner()?;
        Some([corner.x.to_mm() as f32, corner.y.to_mm() as f32])
    }
}

#[cfg(test)]
mod tests {
    use super::window_survives;

    #[test]
    fn applying_the_datum_ends_the_window() {
        assert!(
            !window_survives(true, true),
            "Apply left the datum window open"
        );
        assert!(
            window_survives(true, false),
            "an untouched frame closes nothing"
        );
        assert!(
            !window_survives(false, false),
            "the close button ends the window"
        );
    }
}
