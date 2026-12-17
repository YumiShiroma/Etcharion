//! The left column: the mode panel (with the Panelize layers list) above
//! Coords and the hint band.

use crate::*;

impl Shell {
    /// The mode panel and the status panel on the left.
    pub(crate) fn draw_left_stack(
        &mut self,
        ctx: &egui::Context,
        stage: egui::Rect,
        left_width: f32,
        layout: &Layout,
    ) {
        let gap = layout::CHROME_GAP;
        let stage_height = stage.height().max(1.0);
        let panel_frame = self.panel_frame();
        if layout.left.collapsed {
            return;
        }
        let base = crate::panels::hint_band_height(crate::panels::HINT_MAX_LINES);
        let coords_height = 168.0_f32.max(crate::panels::card_min_height(left_width));
        let status_height = layout::status_band_height(
            stage_height,
            gap,
            coords_height,
            base,
            self.ui.status_need_h,
        );
        let reserved = status_height + gap + coords_height;
        let stack = layout::left_stack(stage, gap, status_height, coords_height);
        let left_height = self
            .left_height(stage_height, gap, reserved)
            .min(stack.layers);
        if self.mode == Mode::Panelize {
            self.draw_panelize_column(ctx, stage, left_width, gap, left_height, panel_frame);
        } else {
            self.draw_mode_column(ctx, stage, left_width, left_height, panel_frame);
        }
        self.draw_coords_column(
            ctx,
            stage,
            left_width,
            stack.coords_y,
            coords_height,
            panel_frame,
        );
        let status_rect = egui::Rect::from_min_size(
            egui::pos2(stage.min.x, stack.status_y),
            egui::vec2(left_width, status_height),
        );
        self.draw_hint_band(ctx, status_rect, left_width, status_height);
    }

    /// The single left panel for CAM, DFM and Stencil.
    fn draw_mode_column(
        &mut self,
        ctx: &egui::Context,
        stage: egui::Rect,
        left_width: f32,
        height: f32,
        panel_frame: egui::Frame,
    ) {
        let rect = egui::Rect::from_min_size(stage.left_top(), egui::vec2(left_width, height));
        egui::Area::new(egui::Id::new("layers"))
            .fixed_pos(stage.left_top())
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(left_width);
                ui.set_height(height);
                ui.set_clip_rect(rect);
                panel_frame.show(ui, |ui| {
                    ui.set_min_height(height - 16.0);
                    match self.mode {
                        Mode::Dfm => self.dfm_panel(ui),
                        Mode::Stencil => self.stencil_panel(ui),
                        _ => self.layer_panel(ui),
                    }
                });
            });
    }

    /// Panel mode: the settings card sized to its folded or open steps, then
    /// the layer list taking the rest of the column down to Coords.
    fn draw_panelize_column(
        &mut self,
        ctx: &egui::Context,
        stage: egui::Rect,
        left_width: f32,
        gap: f32,
        height: f32,
        panel_frame: egui::Frame,
    ) {
        let (panelize_h, layers_h) = layout::panelize_split(self.ui.panel_steps.0, height, gap);
        let panelize_rect =
            egui::Rect::from_min_size(stage.left_top(), egui::vec2(left_width, panelize_h));
        egui::Area::new(egui::Id::new("panelize"))
            .fixed_pos(stage.left_top())
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(left_width);
                ui.set_height(panelize_h);
                ui.set_clip_rect(panelize_rect);
                panel_frame.show(ui, |ui| {
                    ui.set_min_height((panelize_h - 16.0).max(0.0));
                    self.panelize_panel(ui);
                });
            });
        if layers_h <= 0.0 {
            return;
        }
        let layers_pos = egui::pos2(stage.min.x, stage.min.y + panelize_h + gap);
        let layers_rect = egui::Rect::from_min_size(layers_pos, egui::vec2(left_width, layers_h));
        egui::Area::new(egui::Id::new("panel-layers"))
            .fixed_pos(layers_pos)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(left_width);
                ui.set_height(layers_h);
                ui.set_clip_rect(layers_rect);
                panel_frame.show(ui, |ui| {
                    ui.set_min_height((layers_h - 16.0).max(0.0));
                    self.layer_panel(ui);
                });
            });
    }

    /// The Coords card pinned on the hint band.
    fn draw_coords_column(
        &mut self,
        ctx: &egui::Context,
        stage: egui::Rect,
        left_width: f32,
        coords_y: f32,
        coords_height: f32,
        panel_frame: egui::Frame,
    ) {
        let coords_rect = egui::Rect::from_min_size(
            egui::pos2(stage.min.x, coords_y),
            egui::vec2(left_width, coords_height),
        );
        egui::Area::new(egui::Id::new("coords"))
            .fixed_pos(egui::pos2(stage.min.x, coords_y))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(left_width);
                ui.set_height(coords_height);
                ui.set_clip_rect(coords_rect);
                panel_frame.show(ui, |ui| {
                    ui.set_min_height(coords_height - 16.0);
                    self.coords_panel(ui);
                });
            });
    }
}
