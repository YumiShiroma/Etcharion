//! The print dialog: the sheet selector, its options and a live preview.
//!
//! The left column is the sheet: layers with their colours, colour or
//! monochrome, placement, orientation, scale and whether every layer gets its
//! own page. The right column is what the PDF will hold, drawn to scale inside
//! the margin box.

use super::stable_window::{RectForce, WindowSize, bound_content, keep_window_rect, sized_window};
use crate::*;
use etcharion_model::BBox;

/// The stable size of the print dialog: the sheet column and its preview open
/// at 860 by 640, may be dragged down to 720 by 560 and never past 1200 by 900.
pub(crate) const PRINT_WINDOW: WindowSize =
    WindowSize::new([860.0, 640.0], [720.0, 560.0], [1200.0, 900.0]);

/// The print dialog and its choices.
pub(crate) struct PrintUi {
    /// Forces the computed rect while egui's remembered one differs.
    pub(crate) rect_force: RectForce,
    /// Whether the dialog is open.
    pub(crate) open: bool,
    /// Per-layer selection, in board order.
    pub(crate) selected: Vec<bool>,
    /// Colour from the layer palette, or black.
    pub(crate) colour: bool,
    /// Where the plot sits on the sheet.
    pub(crate) placement: PrintPlacement,
    /// Landscape page.
    pub(crate) landscape: bool,
    /// Percent of real size: 100 % plots millimetres as points.
    pub(crate) scale: f32,
    /// One page per layer.
    pub(crate) separate: bool,
    /// Rotation in degrees, counter-clockwise.
    pub(crate) rotate: u16,
    /// Mirror the plot horizontally.
    pub(crate) mirror: bool,
    /// Split across sheets.
    pub(crate) tile: bool,
    /// Where the PDF goes.
    pub(crate) path: String,
}

impl Default for PrintUi {
    fn default() -> Self {
        Self {
            rect_force: RectForce::default(),
            open: false,
            selected: Vec::new(),
            colour: true,
            placement: PrintPlacement::default(),
            landscape: false,
            scale: 100.0,
            separate: false,
            rotate: 0,
            mirror: false,
            tile: false,
            path: String::new(),
        }
    }
}

/// A4 in points, portrait.
const A4: (f32, f32) = (595.0, 842.0);
/// Margin in points.
const MARGIN: f32 = 24.0;
/// Points per millimetre.
const PT_PER_MM: f32 = 72.0 / 25.4;

impl Shell {
    /// Opens the dialog with nothing checked.
    pub(crate) fn open_print(&mut self) {
        if self.ui.print.selected.len() != self.board.layers.len() {
            self.ui.print.selected = vec![false; self.board.layers.len()];
        }
        if self.ui.print.path.is_empty() {
            self.ui.print.path = self.default_print_path();
        }
        self.ui.print.open = true;
    }

    /// `board.pdf` beside the project, or in the working directory.
    fn default_print_path(&self) -> String {
        let base = self
            .current_save_path()
            .parent()
            .map(std::path::Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        base.join("board.pdf").display().to_string()
    }

    /// The window: the sheet on the left, the preview on the right.
    pub(crate) fn print_window(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.print.open;
        let mut run = false;
        let mut printer_wanted = false;
        let screen = crate::window_area(&self.layout, ctx);
        let target = PRINT_WINDOW.open_rect(self.layout.windows.get("print").copied(), screen);
        let forcing = self.ui.print.rect_force.step(open, target);
        let shown = sized_window(
            self.localizer.tr("print-title"),
            "print",
            PRINT_WINDOW,
            target,
            forcing,
        )
        .open(&mut open)
        .show(ctx, |ui| {
            bound_content(ui, target);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(330.0);
                    self.print_layers(ui);
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.ui.print.colour, self.localizer.tr("print-colour"));
                    self.print_position(ui);
                    ui.separator();
                    self.print_sheet(ui);
                    ui.add_space(6.0);
                    ui.checkbox(
                        &mut self.ui.print.separate,
                        self.localizer.tr("print-separate"),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let available = printer_available();
                        let printer = ui
                            .add_enabled(
                                available,
                                egui::Button::new(self.localizer.tr("print-printer")),
                            )
                            .on_disabled_hover_text(self.localizer.tr(if available {
                                "print-printer-hint"
                            } else {
                                "print-printer-later"
                            }));
                        if printer.clicked() {
                            printer_wanted = true;
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ui.print.path)
                                .desired_width(150.0),
                        );
                    });
                    ui.add_space(8.0);
                    if crate::widgets::bordered_button(
                        ui,
                        egui::Button::new(
                            egui::RichText::new(self.localizer.tr("print-run")).size(12.0),
                        )
                        .min_size(egui::vec2(110.0, 28.0))
                        .fill(self.theme.accent_soft()),
                        egui::Stroke::new(1.0, self.theme.accent_line()),
                        4,
                    )
                    .clicked()
                    {
                        run = true;
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    self.print_preview(ui);
                });
            });
        });
        let keep = keep_window_rect(
            &mut self.ui.print.rect_force,
            PRINT_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("print") != Some(&keep) {
            self.layout.windows.insert("print".to_owned(), keep);
        }
        if run {
            self.print_now(false);
        }
        if printer_wanted {
            self.print_now(true);
        }
        self.ui.print.open = open;
    }

    /// The layer table: select all, clear all, then rows with their colour.
    fn print_layers(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("print-layers"))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            if ui.button(self.localizer.tr("print-all")).clicked() {
                self.ui.print.selected.fill(true);
            }
            if ui.button(self.localizer.tr("print-none")).clicked() {
                self.ui.print.selected.fill(false);
            }
        });
        let rows = self.board.layers.len();
        egui::ScrollArea::vertical()
            .id_salt("print-grid-scroll")
            .max_height(220.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("print-grid")
                    .num_columns(4)
                    .spacing([6.0, 2.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for key in [
                            "print-column-sel",
                            "print-column-order",
                            "print-column-name",
                            "print-column-colour",
                        ] {
                            ui.label(
                                egui::RichText::new(self.localizer.tr(key).to_uppercase())
                                    .size(10.5)
                                    .color(self.theme.text_tertiary()),
                            );
                        }
                        ui.end_row();
                        for index in 0..rows {
                            if self.ui.print.selected.len() != rows {
                                break;
                            }
                            let mut on = self.ui.print.selected[index];
                            if ui.checkbox(&mut on, "").changed() {
                                self.ui.print.selected[index] = on;
                            }
                            ui.monospace(egui::RichText::new(format!("{}", index + 1)).size(10.5));
                            ui.label(
                                egui::RichText::new(&self.board.layers[index].name).size(10.5),
                            );
                            let colour = self.board.layers[index].colors.flash;
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(46.0, 10.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius::same(2),
                                egui::Color32::from_rgba_unmultiplied(
                                    colour[0], colour[1], colour[2], colour[3],
                                ),
                            );
                            ui.end_row();
                        }
                    });
            });
    }

    /// Placement buttons, like the reference's sheet tools.
    fn print_position(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(self.localizer.tr("print-rotate")).clicked() {
                self.ui.print.rotate = (self.ui.print.rotate + 90) % 360;
            }
            ui.checkbox(&mut self.ui.print.mirror, self.localizer.tr("print-mirror"));
            ui.checkbox(&mut self.ui.print.tile, self.localizer.tr("print-tile"));
        });
        ui.label(
            egui::RichText::new(self.localizer.tr("print-placement"))
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
        ui.horizontal_wrapped(|ui| {
            for placement in PrintPlacement::ALL {
                let selected = self.ui.print.placement == placement;
                if ui
                    .selectable_label(selected, self.localizer.tr(placement.key()))
                    .clicked()
                {
                    self.ui.print.placement = placement;
                }
            }
        });
    }

    /// Orientation and scale.
    fn print_sheet(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.localizer.tr("print-orientation"))
                .size(10.5)
                .color(self.theme.text_tertiary()),
        );
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.ui.print.landscape,
                false,
                self.localizer.tr("print-portrait"),
            );
            ui.selectable_value(
                &mut self.ui.print.landscape,
                true,
                self.localizer.tr("print-landscape"),
            );
        });
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("print-scale"))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.add(
                egui::DragValue::new(&mut self.ui.print.scale)
                    .speed(1.0)
                    .range(1.0..=5000.0)
                    .suffix(" %"),
            );
            if ui.button(self.localizer.tr("print-fit")).clicked() {
                self.fit_print_scale();
            }
            ui.label(
                egui::RichText::new(self.localizer.tr("print-scale-hint"))
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
        });
    }

    /// Sets the scale so the selection fills the margin box, in percent.
    fn fit_print_scale(&mut self) {
        let page = if self.ui.print.landscape {
            (A4.1, A4.0)
        } else {
            A4
        };
        let Some(bounds) = self.preview_union() else {
            return;
        };
        let width = ((bounds.max().x.get() - bounds.min().x.get()) as f32 / 1e6).max(0.001);
        let height = ((bounds.max().y.get() - bounds.min().y.get()) as f32 / 1e6).max(0.001);
        let fit = ((page.0 - 2.0 * MARGIN) / (width * PT_PER_MM))
            .min((page.1 - 2.0 * MARGIN) / (height * PT_PER_MM))
            * 100.0;
        self.ui.print.scale = ((fit * 10.0).floor() / 10.0).clamp(1.0, 5000.0);
    }

    /// Union of the selected layers' bounds, or the whole board's.
    fn preview_union(&self) -> Option<BBox> {
        let selected = self.selected_print_layers();
        let indices: Vec<usize> = if selected.is_empty() {
            (0..self.board.layers.len()).collect()
        } else {
            selected
        };
        indices
            .iter()
            .filter_map(|index| {
                self.board
                    .layers
                    .get(*index)
                    .and_then(|layer| layer.bounds())
            })
            .reduce(|acc, bounds| acc.union(&bounds))
    }

    /// The sheet as the PDF will hold it.
    fn print_preview(&mut self, ui: &mut egui::Ui) {
        let page = if self.ui.print.landscape {
            (A4.1, A4.0)
        } else {
            A4
        };
        let available = ui.available_size();
        let side = (available.x.min(available.y - 34.0)).max(120.0);
        let factor = side / page.1.max(page.0);
        let page_rect = egui::Rect::from_min_size(
            ui.cursor().min + egui::vec2((available.x - page.0 * factor) * 0.5, 6.0),
            egui::vec2(page.0 * factor, page.1 * factor),
        );
        let (rect, _) = ui.allocate_exact_size(available, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(page_rect, 2.0, self.theme.text());
        painter.rect_stroke(
            page_rect,
            2.0,
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        let margin_rect = page_rect.shrink(MARGIN * factor);
        painter.rect_stroke(
            margin_rect,
            0.0,
            egui::Stroke::new(1.0, self.theme.text_tertiary()),
            egui::StrokeKind::Inside,
        );
        let plots = self.preview_plots();
        if plots.len() > 1 {
            painter.text(
                margin_rect.left_top() + egui::vec2(6.0, 6.0),
                egui::Align2::LEFT_TOP,
                format!("{} {}", plots.len(), self.localizer.tr("print-pages")),
                egui::FontId::proportional(12.0),
                self.theme.background(),
            );
        }
        for (colour, bounds) in plots.iter().take(1) {
            let width = (bounds.max().x.get() - bounds.min().x.get()) as f32 / 1e6;
            let height = (bounds.max().y.get() - bounds.min().y.get()) as f32 / 1e6;
            let (width, height) = if self.ui.print.rotate % 180 == 90 {
                (height.max(0.001), width.max(0.001))
            } else {
                (width.max(0.001), height.max(0.001))
            };
            let scale = self.ui.print.scale / 100.0;
            let plot = egui::vec2(
                width * PT_PER_MM * scale * factor,
                height * PT_PER_MM * scale * factor,
            );
            let origin = match self.ui.print.placement {
                PrintPlacement::Centre => margin_rect.center() - plot * 0.5,
                PrintPlacement::TopLeft => margin_rect.left_top(),
                PrintPlacement::BottomLeft => margin_rect.left_bottom() - egui::vec2(0.0, plot.y),
                PrintPlacement::TopRight => margin_rect.right_top() - egui::vec2(plot.x, 0.0),
                PrintPlacement::BottomRight => margin_rect.right_bottom() - plot,
            };
            painter.rect_filled(egui::Rect::from_min_size(origin, plot), 0.0, *colour);
        }
        if self.ui.print.tile {
            let scale = self.ui.print.scale / 100.0;
            let plot_w = plots.first().map_or(0.0, |(_, bounds)| {
                ((bounds.max().x.get() - bounds.min().x.get()) as f32 / 1e6).max(0.001)
            });
            let plot_h = plots.first().map_or(0.0, |(_, bounds)| {
                ((bounds.max().y.get() - bounds.min().y.get()) as f32 / 1e6).max(0.001)
            });
            let (plot_w, plot_h) = if self.ui.print.rotate % 180 == 90 {
                (plot_h, plot_w)
            } else {
                (plot_w, plot_h)
            };
            let usable_w = (page.0 - 2.0 * MARGIN) / (PT_PER_MM * scale);
            let usable_h = (page.1 - 2.0 * MARGIN) / (PT_PER_MM * scale);
            let cols = (plot_w / usable_w).ceil().max(1.0) as usize;
            let rows = (plot_h / usable_h).ceil().max(1.0) as usize;
            painter.text(
                margin_rect.right_bottom() - egui::vec2(6.0, 6.0),
                egui::Align2::RIGHT_BOTTOM,
                format!("{} × {} {}", cols, rows, self.localizer.tr("print-pages")),
                egui::FontId::proportional(11.0),
                self.theme.background(),
            );
        }
        painter.text(
            page_rect.center_bottom() + egui::vec2(0.0, 12.0),
            egui::Align2::CENTER_TOP,
            self.localizer.tr(if self.ui.print.landscape {
                "print-a4-landscape"
            } else {
                "print-a4-portrait"
            }),
            egui::FontId::monospace(10.5),
            self.theme.text_tertiary(),
        );
    }

    /// What the preview draws: the union of the selection, or one plot per
    /// layer, with its colour.
    fn preview_plots(&self) -> Vec<(egui::Color32, BBox)> {
        let selected = self.selected_print_layers();
        let mut plots = Vec::new();
        let mut union: Option<BBox> = None;
        for index in &selected {
            let Some(layer) = self.board.layers.get(*index) else {
                continue;
            };
            let Some(bounds) = layer.bounds() else {
                continue;
            };
            let colour = if self.ui.print.colour {
                let c = layer.colors.flash;
                egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
            } else {
                egui::Color32::BLACK
            };
            plots.push((colour, bounds));
            union = Some(match union {
                Some(current) => current.union(&bounds),
                None => bounds,
            });
        }
        if self.ui.print.separate {
            plots
        } else {
            union
                .map(|bounds| {
                    vec![(
                        if self.ui.print.colour {
                            self.theme.accent()
                        } else {
                            egui::Color32::BLACK
                        },
                        bounds,
                    )]
                })
                .unwrap_or_default()
        }
    }

    /// Indices of the layers on the sheet.
    fn selected_print_layers(&self) -> Vec<usize> {
        self.ui
            .print
            .selected
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .map(|(index, _)| index)
            .collect()
    }

    /// Writes the PDF and reports the result.
    fn print_now(&mut self, printer: bool) {
        let layers = self.selected_print_layers();
        if layers.is_empty() {
            self.saved = Some(self.localizer.tr("print-nothing"));
            return;
        }
        let options = PrintOptions {
            layers,
            colour: self.ui.print.colour,
            placement: self.ui.print.placement,
            landscape: self.ui.print.landscape,
            scale: self.ui.print.scale,
            separate: self.ui.print.separate,
            rotate: self.ui.print.rotate,
            mirror: self.ui.print.mirror,
            tile: self.ui.print.tile,
            path: std::path::PathBuf::from(&self.ui.print.path),
            printer,
        };
        let print = std::sync::Arc::clone(&self.hooks.print);
        let note = self.localizer.tr("status-printed");
        let target = if printer {
            "lp".to_owned()
        } else {
            options.path.display().to_string()
        };
        if self.write_in_background(move |board| {
            let count = print(&board, &options)?;
            Ok(crate::files::WriteDone {
                note: format!("{note}: {count} · {target}"),
                ..crate::files::WriteDone::default()
            })
        }) {
            self.ui.print.open = false;
        }
    }
}

/// Whether CUPS's `lp` is on the path.
///
/// The dialog asks before it offers the printer: a button that fails on every
/// click because the system has no print system is worse than one that says so.
pub(crate) fn printer_available() -> bool {
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .any(|dir| dir.join("lp").is_file())
}
