//! The CAM inspector for one selected object.
//!
//! Kept out of `panels.rs`: the panel already decides which of six modes to
//! draw, and the field list for one object is a separate concern with its own
//! rules (a region has no D-code).

use super::*;

impl Shell {
    /// Draws the hero and the field grid for the selected object.
    ///
    /// The caller has already checked that the hit resolves; this re-reads it
    /// because a `&mut self` method cannot hold a borrow of `self.board`.
    pub(crate) fn selected_object_panel(&mut self, ui: &mut egui::Ui) {
        let Some(hit) = self.selection else {
            return;
        };
        let Some(layer) = self.board.layers.get(hit.layer) else {
            return;
        };
        let Some(object) = layer.objects.get(hit.object) else {
            return;
        };

        // A region is not drawn by an aperture, so it has no D-code to show;
        // zero would read as a real tool.
        let dcode = if object.aperture == 0 {
            "—".to_owned()
        } else {
            format!("D{}", object.aperture)
        };
        let hero = format!("{:?} · {dcode}", object.kind);
        let layer_name = layer.name.clone();
        let layer_kind = format!("{:?}", layer.kind);
        let kind = format!("{:?}", object.kind);
        let bounds = layer.object_bounds_geometry(object);
        self.inspector_hero(
            ui,
            &layer_name,
            &hero,
            &[(layer_kind, self.theme.text_secondary())],
        );

        let mut rows = vec![
            (self.localizer.tr("panel-layer"), layer_name),
            (self.localizer.tr("panel-dcode"), dcode),
            (self.localizer.tr("panel-kind"), kind),
        ];
        if let Some(bounds) = bounds {
            rows.push((
                self.localizer.tr("panel-size"),
                format!(
                    "{:.3} × {:.3} mm",
                    bounds.width().get() as f64 / 1e6,
                    bounds.height().get() as f64 / 1e6
                ),
            ));
            let centre = bounds.centre();
            rows.push((
                self.localizer.tr("panel-position"),
                format!(
                    "{:.3} · {:.3} mm",
                    centre.x.get() as f64 / 1e6,
                    centre.y.get() as f64 / 1e6
                ),
            ));
        }
        egui::Grid::new("inspector-grid")
            .num_columns(2)
            .spacing([10.0, 3.0])
            .show(ui, |ui| {
                for (label, value) in rows {
                    ui.label(label);
                    ui.label(value);
                    ui.end_row();
                }
            });
        self.object_properties(ui);
    }
}
