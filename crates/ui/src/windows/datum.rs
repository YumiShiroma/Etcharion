//! The datum dialog.

use crate::*;

impl Shell {
    /// Datum: give one point explicit coordinates and move the space origin.
    pub(crate) fn datum_window(&mut self, ctx: &egui::Context) {
        let mut open = self.origins_ui.show;
        egui::Window::new(self.localizer.tr("origin-datum"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .resizable(false)
            .show(ctx, |ui| {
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
                if let Some(pick) = self.origins_ui.pick {
                    ui.monospace(format!("{:.3} · {:.3} mm", pick[0], pick[1]));
                }
                ui.label(self.localizer.tr("datum-hint"));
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
                if ui.button(self.localizer.tr("datum-apply")).clicked()
                    && let Some(pick) = self.origins_ui.pick
                {
                    self.board.origins.set(
                        OriginKind::Space,
                        Some(Point::new(
                            Nm::new(((pick[0] - self.origins_ui.x_mm) * 1_000_000.0) as i64),
                            Nm::new(((pick[1] - self.origins_ui.y_mm) * 1_000_000.0) as i64),
                        )),
                    );
                    self.refresh_overlay();
                    self.origins_ui.show = false;
                }
            });
        if open {
            self.origins_ui.show = true;
        }
    }

    /// The lower-left corner of the board, in world millimetres.
    ///
    /// The outline layer is the board; a job without one uses the whole
    /// drawing, which is the best the file offers.
    fn board_corner(&self) -> Option<[f32; 2]> {
        let outline = self
            .board
            .layers
            .iter()
            .filter(|layer| layer.kind() == LayerKind::Outline)
            .filter_map(|layer| layer.bounds())
            .reduce(|left, right| left.union(&right));
        let bounds = outline.or_else(|| self.board.bounds())?;
        Some([bounds.min().x.to_mm() as f32, bounds.min().y.to_mm() as f32])
    }
}
