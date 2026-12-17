//! Performance: V-Sync and the panel cache.
//!
//! Both change how the renderer keeps up rather than what it draws, so they
//! share a page of their own instead of hiding under a view switch.

use super::{check_row, row, subheading};
use crate::*;

impl Shell {
    /// Rendering switches, the adapter, the caches and the measured frame.
    pub(super) fn preferences_performance(&mut self, ui: &mut egui::Ui) {
        let gap = 18.0;
        let available = ui.available_width();
        if available < 720.0 {
            self.performance_rendering(ui);
            ui.add_space(10.0);
            self.performance_frame(ui);
            ui.add_space(10.0);
            self.frame_graph(ui);
            return;
        }
        let width = ((available - gap) * 0.5).max(240.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(width);
                self.performance_rendering(ui);
            });
            ui.add_space(gap);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().max(240.0));
                self.performance_frame(ui);
            });
        });
        ui.add_space(10.0);
        self.frame_graph(ui);
    }

    fn performance_rendering(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-rendering");
        subheading(ui, &title, self.theme.text_tertiary());
        let (vsync, marker) = self.pref_label("view-vsync");
        check_row(ui, &vsync, marker, &mut self.layout.vsync)
            .on_hover_text(self.localizer.tr("view-vsync-hint"));
        self.prefs_hint(ui, "view-vsync-hint");
        let (cache, marker) = self.pref_label("prefs-panel-cache");
        row(ui, &cache, marker, |ui| {
            ui.add(
                egui::DragValue::new(&mut self.layout.panel_scene_limit)
                    .range(10_000..=5_000_000)
                    .speed(10_000),
            );
        });
        self.prefs_hint(ui, "prefs-panel-cache-hint");
        let (scale, marker) = self.pref_label("prefs-render-scale");
        row(ui, &scale, marker, |ui| {
            for value in [1.0, 1.5, 2.0] {
                let chosen = (self.layout.render_scale - value).abs() < 0.01;
                let label = format!("{value:.1}x");
                if ui.selectable_label(chosen, label).clicked() {
                    self.layout.render_scale = value;
                }
            }
        });
        self.prefs_hint(ui, "prefs-render-scale-hint");
        let (msaa, marker) = self.pref_label("prefs-msaa");
        row(ui, &msaa, marker, |ui| {
            for (value, key) in [
                (0, "prefs-msaa-off"),
                (2, "prefs-msaa-2x"),
                (4, "prefs-msaa-4x"),
            ] {
                if ui
                    .selectable_label(self.layout.msaa_samples == value, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.msaa_samples = value;
                }
            }
        });
        self.prefs_hint(ui, "prefs-msaa-hint");
        let (gpu, marker) = self.pref_label("prefs-gpu");
        row(ui, &gpu, marker, |ui| {
            for (value, key) in [
                ("discrete", "prefs-gpu-discrete"),
                ("integrated", "prefs-gpu-integrated"),
                ("software", "prefs-gpu-software"),
            ] {
                if ui
                    .selectable_label(self.layout.gpu == value, self.localizer.tr(key))
                    .clicked()
                {
                    self.layout.gpu = value.to_owned();
                }
            }
        });
        let (adapter, marker) = self.pref_label("prefs-adapter");
        row(ui, &adapter, marker, |ui| {
            ui.label(
                egui::RichText::new(&self.frame.adapter)
                    .size(10.5)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        });
        self.prefs_hint(ui, "prefs-gpu-restart");
        self.prefs_hint(ui, "prefs-adapter-hint");
    }

    fn performance_frame(&mut self, ui: &mut egui::Ui) {
        let (title, _) = self.pref_label("prefs-frame");
        subheading(ui, &title, self.theme.text_tertiary());
        let mut times = self.frame.frame_times.iter().copied().collect::<Vec<_>>();
        let median_time = crate::shell_state::median_duration(&mut times);
        let (median, marker) = self.pref_label("prefs-frame-time");
        row(ui, &median, marker, |ui| {
            if let Some(median) = median_time {
                ui.label(
                    egui::RichText::new(format!("{:.1} ms", median.as_secs_f64() * 1000.0))
                        .size(13.0)
                        .monospace()
                        .color(self.theme.text()),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{:.1} {}",
                        1.0 / median.as_secs_f64(),
                        self.localizer.tr("prefs-fps")
                    ))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
                );
            } else {
                ui.weak(self.localizer.tr("prefs-frame-none"));
            }
        });
        let (objects, marker) = self.pref_label("prefs-objects");
        row(ui, &objects, marker, |ui| {
            ui.label(
                egui::RichText::new(self.frame.objects.to_string())
                    .size(10.5)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        });
        let (drawn, marker) = self.pref_label("prefs-drawn");
        row(ui, &drawn, marker, |ui| {
            ui.label(
                egui::RichText::new(self.frame.drawn_instances.to_string())
                    .size(10.5)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        });
        let (undo, marker) = self.pref_label("prefs-undo-depth");
        row(ui, &undo, marker, |ui| {
            ui.label(
                egui::RichText::new(self.history.depth().to_string())
                    .size(10.5)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        });
    }

    /// The last frame times as a line, newest on the right.
    fn frame_graph(&self, ui: &mut egui::Ui) {
        let height = 90.0;
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 5.0, self.theme.field());
        let samples = self
            .frame
            .frame_times
            .iter()
            .rev()
            .take(160)
            .map(|time| time.as_secs_f32() * 1000.0)
            .collect::<Vec<_>>();
        if samples.len() < 2 {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                self.localizer.tr("prefs-frame-none"),
                egui::FontId::proportional(10.5),
                self.theme.text_tertiary(),
            );
            return;
        }
        let max = samples.iter().copied().fold(0.0_f32, f32::max).max(1.0);
        let step = rect.width() / (samples.len() - 1) as f32;
        let points = samples
            .iter()
            .enumerate()
            .map(|(index, value)| {
                egui::pos2(
                    rect.left() + index as f32 * step,
                    rect.bottom() - 6.0 - value / max * (height - 12.0),
                )
            })
            .collect::<Vec<_>>();
        painter.add(egui::Shape::line(
            points,
            egui::Stroke::new(1.2, self.theme.accent()),
        ));
    }
}
