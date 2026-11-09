//! The stencil aperture window: a paste opening built over a copper pad.
//!
//! The reference screenshots describe a pattern editor: a source pad or
//! footprint, a target paste layer, a shape with its dimensions, a creation
//! mode and a compensation in each direction. Library and preset shapes carry
//! every aperture the model knows, including the home plate and thermal.

use super::stencil_shape::{
    dimensions_of, inset_opening, paint_preview, paste_shape_of, translate_rings,
};
use super::stencil_widgets::{
    FOOTER_H, HEADER_H, button, caption, card, chip_field, close_mark, dialog_surface, drag_field,
    drag_field_in, drag_pair, drag_pair_in, field, tall_card,
};
use crate::*;
use etcharion_model::{
    Aperture, ApertureShape, CornerStyle, Deg, Layer, LayerKind, LayerSide, Mirror, Nm, ObjectKind,
    Point,
};

/// What the opening is built from.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PasteSelect {
    /// The selected copper pad, or every pad with its aperture.
    #[default]
    Graphic,
    /// Every pad of the part the selected pad belongs to.
    Footprint,
    /// A shape from the aperture library or a built-in preset.
    Library,
}

/// Which pads of a footprint are shown and written.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ShowPads {
    /// The selected pad only.
    #[default]
    Single,
    /// Two pads side by side.
    PairX,
    /// Two pads one above the other.
    PairY,
    /// Four pads around the part centre.
    Quad,
}

/// How the pattern is derived from the source.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PasteCreation {
    /// The shape and dimensions in the fields.
    #[default]
    ChangeShape,
    /// The source shape grown by the compensation.
    Offset,
    /// The source shape scaled by a percentage.
    Scale,
    /// Heel and toe added along the long axis.
    HeelToe,
}

/// How many objects the opening covers in Graphic mode.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PasteScope {
    /// The selected pad only.
    #[default]
    Single,
    /// Every flash on the layer with the same aperture code.
    Aperture,
}

/// The shape of the opening.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PasteShape {
    /// A plain rectangle.
    #[default]
    Rectangle,
    /// A rounded rectangle.
    Rounded,
    /// A circle.
    Circle,
    /// A stadium.
    Obround,
}

impl PasteShape {
    fn key(self) -> &'static str {
        match self {
            Self::Rectangle => "shape-rectangle",
            Self::Rounded => "shape-rounded",
            Self::Circle => "shape-circle",
            Self::Obround => "shape-obround",
        }
    }
}

/// The state of the stencil aperture window.
#[derive(Debug, Clone)]
pub(crate) struct StencilPasteUi {
    pub(crate) open: bool,
    seeded: bool,
    pub(crate) select: PasteSelect,
    pub(crate) show: ShowPads,
    pub(crate) creation: PasteCreation,
    pub(crate) scope: PasteScope,
    pub(crate) shape: PasteShape,
    pub(crate) width_mm: f32,
    pub(crate) height_mm: f32,
    pub(crate) radius_mm: f32,
    pub(crate) angle_deg: f32,
    pub(crate) scale_percent: f32,
    pub(crate) heel_mm: f32,
    pub(crate) toe_mm: f32,
    pub(crate) base_w: f32,
    pub(crate) base_h: f32,
    pub(crate) compensation_mm: f32,
    pub(crate) left_mm: f32,
    pub(crate) right_mm: f32,
    pub(crate) up_mm: f32,
    pub(crate) down_mm: f32,
    pub(crate) symmetrical: bool,
    pub(crate) target: Option<usize>,
    pub(crate) new_name: String,
    /// Index into the library/preset list when Library is selected.
    pub(crate) library_index: usize,
    pub(super) library_shape: Option<ApertureShape>,
    /// A paste opening being edited: its layer and code.
    editing: Option<(usize, u32)>,
    /// The shift already written into the edited objects, in nanometres.
    applied_shift: (i64, i64),
}

impl Default for StencilPasteUi {
    fn default() -> Self {
        Self {
            open: false,
            seeded: false,
            select: PasteSelect::Graphic,
            show: ShowPads::Single,
            creation: PasteCreation::ChangeShape,
            scope: PasteScope::Single,
            shape: PasteShape::Rectangle,
            width_mm: 0.6,
            height_mm: 0.6,
            radius_mm: 0.1,
            angle_deg: 0.0,
            scale_percent: 100.0,
            heel_mm: 0.0,
            toe_mm: 0.0,
            base_w: 0.6,
            base_h: 0.6,
            compensation_mm: 0.0,
            left_mm: 0.0,
            right_mm: 0.0,
            up_mm: 0.0,
            down_mm: 0.0,
            symmetrical: true,
            target: None,
            new_name: "Stencil_1".to_owned(),
            library_index: 0,
            library_shape: None,
            editing: None,
            applied_shift: (0, 0),
        }
    }
}

impl Shell {
    /// Opens the paste aperture window on the current selection.
    pub(crate) fn open_stencil_aperture(&mut self) {
        self.ui.stencil_paste.open = true;
        self.ui.stencil_paste.seeded = false;
    }

    /// The selected copper pad, primary first, then the rest of the set.
    ///
    /// A pad can be in the set without being primary: picking a copper pour
    /// last must not hide the two pads the user actually selected.
    pub(super) fn paste_source(&self) -> Option<(usize, usize)> {
        self.selection
            .into_iter()
            .chain(self.multi_selection.iter().copied())
            .find(|hit| {
                let Some(layer) = self.board.layers.get(hit.layer) else {
                    return false;
                };
                if layer.kind() != LayerKind::Copper
                    || !matches!(layer.side, LayerSide::Top | LayerSide::Bottom)
                {
                    return false;
                }
                layer
                    .objects
                    .get(hit.object)
                    .is_some_and(|object| object.kind == ObjectKind::Flash)
            })
            .map(|hit| (hit.layer, hit.object))
    }

    /// The selected paste opening, primary first, then the rest of the set.
    pub(super) fn selected_paste(&self) -> Option<(usize, usize)> {
        self.selection
            .into_iter()
            .chain(self.multi_selection.iter().copied())
            .find(|hit| {
                let Some(layer) = self.board.layers.get(hit.layer) else {
                    return false;
                };
                if layer.kind() != LayerKind::Paste {
                    return false;
                }
                layer
                    .objects
                    .get(hit.object)
                    .is_some_and(|object| object.kind == ObjectKind::Flash)
            })
            .map(|hit| (hit.layer, hit.object))
    }

    /// The object the editor is built from: a selected paste opening first,
    /// then a copper pad from the same selection.
    pub(super) fn source_flash(&self) -> Option<(usize, usize)> {
        self.selected_paste().or_else(|| self.paste_source())
    }

    /// Copies the selected pad or opening into the fields, once per opening.
    fn seed_paste(&mut self) {
        if self.ui.stencil_paste.seeded {
            return;
        }
        if let Some((layer_index, object_index)) = self.selected_paste() {
            self.seed_from_opening(layer_index, object_index);
            return;
        }
        let Some((layer_index, object_index)) = self.paste_source() else {
            return;
        };
        let layer = &self.board.layers[layer_index];
        let object = &layer.objects[object_index];
        let Some(aperture) = layer.apertures.get(&object.aperture) else {
            return;
        };
        let mut paste = self.ui.stencil_paste.clone();
        paste.target = self.board.layers.iter().position(|row| {
            row.kind() == LayerKind::Paste && row.side == self.board.layers[layer_index].side
        });
        paste.shape = paste_shape_of(&aperture.shape);
        let (width, height, radius, angle) = dimensions_of(&aperture.shape);
        paste.base_w = width as f32 / 1e6;
        paste.base_h = height as f32 / 1e6;
        paste.width_mm = paste.base_w;
        paste.height_mm = paste.base_h;
        paste.radius_mm = radius as f32 / 1e6;
        paste.angle_deg = angle as f32;
        paste.applied_shift = (0, 0);
        paste.seeded = true;
        self.ui.stencil_paste = paste;
    }

    fn seed_from_opening(&mut self, layer_index: usize, object_index: usize) {
        let layer = &self.board.layers[layer_index];
        let object = &layer.objects[object_index];
        let Some(aperture) = layer.apertures.get(&object.aperture) else {
            return;
        };
        let mut paste = self.ui.stencil_paste.clone();
        paste.target = Some(layer_index);
        paste.editing = Some((layer_index, object.aperture));
        let (width, height, radius, angle) = dimensions_of(&aperture.shape);
        paste.base_w = width as f32 / 1e6;
        paste.base_h = height as f32 / 1e6;
        paste.width_mm = paste.base_w;
        paste.height_mm = paste.base_h;
        paste.radius_mm = radius as f32 / 1e6;
        paste.angle_deg = angle as f32;
        paste.shape = paste_shape_of(&aperture.shape);
        paste.applied_shift = (0, 0);
        paste.seeded = true;
        self.ui.stencil_paste = paste;
    }

    /// The paste layers the target combo offers.
    pub(super) fn paste_layers(&self) -> Vec<usize> {
        self.board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Paste)
            .map(|(index, _)| index)
            .collect()
    }

    /// The opening size after the creation mode and the compensation.
    fn paste_shape(&self, width: f32, height: f32, radius: f32) -> ApertureShape {
        if let Some(shape) = &self.ui.stencil_paste.library_shape {
            return shape.clone();
        }
        let nm = |value: f32| Nm::new((f64::from(value) * 1e6).round() as i64);
        let rotation = Deg::new(f64::from(self.ui.stencil_paste.angle_deg));
        match self.ui.stencil_paste.shape {
            PasteShape::Circle => ApertureShape::Circle {
                diameter: nm(width),
            },
            PasteShape::Rounded => ApertureShape::RoundedRectangle {
                width: nm(width),
                height: nm(height),
                radius: nm(radius),
                rotation,
            },
            PasteShape::Obround => ApertureShape::Obround {
                width: nm(width),
                height: nm(height),
                rotation,
            },
            PasteShape::Rectangle => ApertureShape::Rectangle {
                width: nm(width),
                height: nm(height),
                rotation,
                corner: CornerStyle::Square,
                mirror: Mirror::None,
                corner_size: Nm::ZERO,
            },
        }
    }

    /// Draws the window while it is open.
    pub(crate) fn stencil_aperture_window(&mut self, ctx: &egui::Context) {
        if !self.ui.stencil_paste.open {
            return;
        }
        self.seed_paste();
        let screen = ctx.content_rect();
        let size = egui::vec2(980.0, 650.0);
        let min = screen.center() - size * 0.5;
        let mut open = self.ui.stencil_paste.open;
        egui::Area::new(egui::Id::new("stencil-paste-scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter().rect_filled(
                    screen,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(3, 6, 10, 158),
                );
            });
        egui::Area::new(egui::Id::new("stencil-paste-dialog"))
            .order(egui::Order::Foreground)
            .fixed_pos(min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                dialog_surface(ui, self.theme, rect);
                self.stencil_dialog_header(ui, rect, &mut open);
                self.stencil_dialog_body(ui, rect);
                self.stencil_dialog_footer(ui, rect);
            });
        self.ui.stencil_paste.open = open;
    }

    /// The 44 px header with the title and the close box.
    fn stencil_dialog_header(&mut self, ui: &mut egui::Ui, rect: egui::Rect, open: &mut bool) {
        let theme = self.theme;
        {
            let painter = ui.painter();
            painter.text(
                egui::pos2(rect.left() + 16.0, rect.top() + HEADER_H * 0.5),
                egui::Align2::LEFT_CENTER,
                self.localizer.tr("stencil-paste-design-title"),
                egui::FontId::proportional(13.0),
                theme.text(),
            );
            painter.hline(
                rect.x_range(),
                rect.top() + HEADER_H - 0.5,
                egui::Stroke::new(1.0, theme.panel_stroke()),
            );
        }
        let close = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 27.0, rect.top() + HEADER_H * 0.5),
            egui::vec2(22.0, 22.0),
        );
        if close_mark(ui, theme, close) {
            *open = false;
        }
    }

    /// The three columns inside the dialog's 16 px padding.
    fn stencil_dialog_body(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let body = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 16.0, rect.top() + HEADER_H + 16.0),
            egui::pos2(rect.right() - 16.0, rect.bottom() - FOOTER_H - 16.0),
        );
        let height = body.height();
        let centre = (body.width() - 280.0 - 300.0 - 36.0).max(220.0);
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(body)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(18.0, 0.0);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(280.0, height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            self.stencil_source_rows(ui);
                        },
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(centre, height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| self.stencil_preview_column(ui, height),
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(300.0, height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            self.stencil_aperture_pattern(ui);
                            self.stencil_aperture_compensation(ui);
                        },
                    );
                });
            },
        );
    }

    /// The 58 px footer with Reset and Apply on the right.
    fn stencil_dialog_footer(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let footer =
            egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - FOOTER_H), rect.max);
        let theme = self.theme;
        ui.painter().hline(
            rect.x_range(),
            footer.top() + 0.5,
            egui::Stroke::new(1.0, theme.panel_stroke()),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(footer.shrink2(egui::vec2(16.0, 0.0)))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                if button(
                    ui,
                    theme,
                    &self.localizer.tr("stencil-paste-design-apply"),
                    true,
                ) {
                    self.apply_stencil_aperture();
                }
                if button(
                    ui,
                    theme,
                    &self.localizer.tr("stencil-paste-design-reset"),
                    false,
                ) {
                    self.ui.stencil_paste = StencilPasteUi {
                        open: true,
                        ..StencilPasteUi::default()
                    };
                }
            },
        );
    }

    /// The preview card: the drawing, the two sizes and the legend.
    fn stencil_preview_column(&mut self, ui: &mut egui::Ui, height: f32) {
        let (width, height_nm, radius) = self.stencil_opening();
        let circle = self.ui.stencil_paste.shape == PasteShape::Circle;
        let pad = self.source_flash().and_then(|(layer, object)| {
            let layer = self.board.layers.get(layer)?;
            let aperture = layer.apertures.get(&layer.objects.get(object)?.aperture)?;
            Some(dimensions_of(&aperture.shape))
        });
        let opening_shape = self
            .paste_shape(width, height_nm, radius)
            .outline()
            .unwrap_or_default();
        let source_shape = self
            .source_flash()
            .and_then(|(layer, object)| {
                let layer = self.board.layers.get(layer)?;
                layer
                    .apertures
                    .get(&layer.objects.get(object)?.aperture)?
                    .shape
                    .outline()
            })
            .unwrap_or_default();
        let (shift_x, shift_y) = self.stencil_shift_nm();
        let mut groups = Vec::new();
        if let Some(seed) = self.paste_seed() {
            for position in self.preview_positions() {
                let dx = position.x.get() - seed.x.get();
                let dy = position.y.get() - seed.y.get();
                let source = translate_rings(&source_shape, dx, dy);
                let opening = translate_rings(&opening_shape, dx + shift_x, dy + shift_y);
                let opening = inset_opening(&opening, &source);
                groups.push((source, opening));
            }
        }
        let caption_text = self.localizer.tr("aperture-original");
        let title = self.localizer.tr("stencil-paste-preview");
        let pad_label = self.localizer.tr("stencil-paste-design-pad");
        let opening_label = self.localizer.tr("stencil-paste-design-opening");
        let hint = self.localizer.tr("stencil-paste-design-hint");
        tall_card(ui, self.theme, &title, height, |ui| {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), (height - 170.0).max(240.0)),
                egui::Sense::hover(),
            );
            paint_preview(
                &ui.painter_at(rect),
                rect,
                self.theme,
                self.ppp,
                &caption_text,
                &groups,
                width,
                (!circle).then_some(height_nm),
                circle,
            );
            ui.add_space(10.0);
            // A copper pad has a size; a paste opening carried in from a
            // library or a previous edit has its own, and a dash for it read as
            // missing data. The row is named for what it shows.
            let (pad_label, pad_value) = match (pad, self.source_size_mm()) {
                (Some((pad_w, pad_h, _, _)), _) => (
                    pad_label.clone(),
                    format!("{:.2} × {:.2} mm", pad_w as f32 / 1e6, pad_h as f32 / 1e6),
                ),
                (None, Some((width_mm, height_mm))) => (
                    self.localizer.tr("stencil-paste-design-source"),
                    format!("{width_mm:.2} × {height_mm:.2} mm"),
                ),
                (None, None) => (pad_label.clone(), "—".to_owned()),
            };
            field(ui, self.theme, &pad_label, &pad_value);
            field(
                ui,
                self.theme,
                &opening_label,
                &format!("{width:.2} × {height_nm:.2} mm"),
            );
            ui.add_space(6.0);
            caption(ui, self.theme, &hint, 9.5);
        });
    }

    /// The shape card on the right.
    fn stencil_aperture_pattern(&mut self, ui: &mut egui::Ui) {
        let title = self.localizer.tr("stencil-paste-design-pattern");
        card(ui, self.theme, &title, |ui| self.stencil_pattern_body(ui));
    }

    fn stencil_pattern_body(&mut self, ui: &mut egui::Ui) {
        let creation = self.ui.stencil_paste.creation;
        let label = match creation {
            PasteCreation::ChangeShape => "stencil-paste-shape-mode",
            PasteCreation::Offset => "stencil-paste-offset",
            PasteCreation::Scale => "stencil-paste-scale",
            PasteCreation::HeelToe => "stencil-paste-heel-toe",
        };
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("stencil-paste-design-creation"))
                    .size(11.0)
                    .color(self.theme.text_secondary()),
            );
            egui::ComboBox::from_id_salt("stencil-creation")
                .selected_text(egui::RichText::new(self.localizer.tr(label)).size(11.5))
                .width((ui.available_width() - 150.0).max(120.0))
                .show_ui(ui, |ui| {
                    for (mode, key) in [
                        (PasteCreation::ChangeShape, "stencil-paste-shape-mode"),
                        (PasteCreation::Offset, "stencil-paste-offset"),
                        (PasteCreation::Scale, "stencil-paste-scale"),
                        (PasteCreation::HeelToe, "stencil-paste-heel-toe"),
                    ] {
                        ui.selectable_value(
                            &mut self.ui.stencil_paste.creation,
                            mode,
                            self.localizer.tr(key),
                        );
                    }
                });
        });
        if creation != self.ui.stencil_paste.creation {
            // Another creation mode builds its own shape, so the library
            // opening no longer describes what the card will draw.
            self.ui.stencil_paste.library_shape = None;
        }
        match self.ui.stencil_paste.creation {
            PasteCreation::Scale => drag_field_in(
                ui,
                self.theme,
                &self.localizer.tr("stencil-paste-scale"),
                &mut self.ui.stencil_paste.scale_percent,
                " %",
                10.0..=200.0,
            ),
            PasteCreation::HeelToe => self.stencil_heel_toe_body(ui),
            PasteCreation::Offset => self.stencil_offset_body(ui),
            PasteCreation::ChangeShape => self.stencil_shape_body(ui),
        }
    }

    fn stencil_shape_menu(&mut self, ui: &mut egui::Ui) -> bool {
        if self.ui.stencil_paste.select == PasteSelect::Library {
            self.stencil_library_menu(ui);
            return false;
        }
        let shape = self.ui.stencil_paste.shape;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr("stencil-paste-design-shape"))
                    .size(11.0)
                    .color(self.theme.text_secondary()),
            );
            egui::ComboBox::from_id_salt("stencil-shape")
                .selected_text(egui::RichText::new(self.localizer.tr(shape.key())).size(11.5))
                .width((ui.available_width() - 110.0).max(110.0))
                .show_ui(ui, |ui| {
                    for option in [
                        PasteShape::Rectangle,
                        PasteShape::Rounded,
                        PasteShape::Circle,
                        PasteShape::Obround,
                    ] {
                        ui.selectable_value(
                            &mut self.ui.stencil_paste.shape,
                            option,
                            self.localizer.tr(option.key()),
                        );
                    }
                });
        });
        if shape != self.ui.stencil_paste.shape {
            self.ui.stencil_paste.library_shape = None;
        }
        true
    }

    fn stencil_shape_body(&mut self, ui: &mut egui::Ui) {
        if !self.stencil_shape_menu(ui) {
            return;
        }
        let shape = self.ui.stencil_paste.shape;
        let length_width = self.localizer.tr("stencil-paste-design-length-width");
        match shape {
            PasteShape::Circle => drag_field(
                ui,
                self.theme,
                &self.localizer.tr("stencil-paste-design-diameter"),
                &mut self.ui.stencil_paste.width_mm,
                " mm",
            ),
            PasteShape::Rounded => {
                drag_pair(
                    ui,
                    self.theme,
                    &length_width,
                    &mut self.ui.stencil_paste.width_mm,
                    &mut self.ui.stencil_paste.height_mm,
                );
                drag_field(
                    ui,
                    self.theme,
                    &self.localizer.tr("stencil-paste-radius"),
                    &mut self.ui.stencil_paste.radius_mm,
                    " mm",
                );
            }
            PasteShape::Rectangle | PasteShape::Obround => drag_pair(
                ui,
                self.theme,
                &length_width,
                &mut self.ui.stencil_paste.width_mm,
                &mut self.ui.stencil_paste.height_mm,
            ),
        }
    }

    fn stencil_offset_body(&mut self, ui: &mut egui::Ui) {
        if !self.stencil_shape_menu(ui) {
            return;
        }
        self.stencil_base_dims(ui);
    }

    fn stencil_heel_toe_body(&mut self, ui: &mut egui::Ui) {
        if !self.stencil_shape_menu(ui) {
            return;
        }
        drag_pair_in(
            ui,
            self.theme,
            &self.localizer.tr("stencil-paste-design-heel-toe"),
            &mut self.ui.stencil_paste.heel_mm,
            &mut self.ui.stencil_paste.toe_mm,
            -1.0..=1.0,
        );
        self.stencil_base_dims(ui);
    }

    /// The compensation card on the right.
    fn stencil_aperture_compensation(&mut self, ui: &mut egui::Ui) {
        let title = self.localizer.tr("stencil-paste-design-compensation");
        card(ui, self.theme, &title, |ui| {
            self.stencil_compensation_body(ui)
        });
    }

    fn stencil_compensation_body(&mut self, ui: &mut egui::Ui) {
        let options = [
            (
                self.localizer.tr("stencil-paste-design-symm"),
                self.ui.stencil_paste.symmetrical,
            ),
            (
                self.localizer.tr("stencil-paste-design-asymm"),
                !self.ui.stencil_paste.symmetrical,
            ),
        ];
        if let Some(index) = chip_field(
            ui,
            self.theme,
            &self.localizer.tr("stencil-paste-design-mode"),
            &options,
        ) {
            self.ui.stencil_paste.symmetrical = index == 0;
        }
        if self.ui.stencil_paste.symmetrical {
            drag_field(
                ui,
                self.theme,
                &self.localizer.tr("stencil-paste-design-all-sides"),
                &mut self.ui.stencil_paste.compensation_mm,
                " mm",
            );
        } else {
            self.stencil_sides(ui);
        }
    }

    fn stencil_sides(&mut self, ui: &mut egui::Ui) {
        for (key, value) in [
            ("stencil-paste-left", &mut self.ui.stencil_paste.left_mm),
            ("stencil-paste-right", &mut self.ui.stencil_paste.right_mm),
            ("stencil-paste-up", &mut self.ui.stencil_paste.up_mm),
            ("stencil-paste-down", &mut self.ui.stencil_paste.down_mm),
        ] {
            let label = self.localizer.tr(key);
            drag_field_in(ui, self.theme, &label, value, " mm", -0.5..=0.5);
        }
    }

    /// The codes on a layer whose aperture has the same shape as `code`.
    ///
    /// A paste layer written before identical apertures were merged can hold
    /// one D-code per opening; "all with aperture" still has to reach them.
    pub(super) fn similar_codes(&self, layer: usize, code: u32) -> Vec<u32> {
        self.board
            .layers
            .get(layer)
            .map_or_else(|| vec![code], |layer| similar_aperture_codes(layer, code))
    }

    /// An aperture with this exact shape, reused when one exists.
    fn aperture_code_for(&mut self, layer: usize, shape: &ApertureShape) -> u32 {
        if let Some(code) = self.board.layers[layer]
            .apertures
            .iter()
            .find_map(|(code, aperture)| (aperture.shape == *shape).then_some(*code))
        {
            return code;
        }
        let code = self.board.layers[layer]
            .apertures
            .keys()
            .max()
            .copied()
            .unwrap_or(0)
            + 1;
        self.board.layers[layer].apertures.insert(
            code,
            Aperture {
                code,
                shape: shape.clone(),
            },
        );
        code
    }

    /// The points an edit writes, or every flash sharing the old code.
    fn editing_positions(&self, layer: usize, code: u32) -> Vec<Point> {
        if self.ui.stencil_paste.scope == PasteScope::Aperture {
            let codes = self.similar_codes(layer, code);
            return self.board.layers[layer]
                .objects
                .iter()
                .filter(|object| {
                    object.kind == ObjectKind::Flash && codes.contains(&object.aperture)
                })
                .filter_map(|object| {
                    self.board.layers[layer]
                        .object_points(object)
                        .first()
                        .copied()
                })
                .collect();
        }
        self.selected_hits()
            .into_iter()
            .filter(|hit| hit.layer == layer)
            .filter_map(|hit| {
                let object = self.board.layers[layer].objects.get(hit.object)?;
                (object.kind == ObjectKind::Flash)
                    .then(|| {
                        self.board.layers[layer]
                            .object_points(object)
                            .first()
                            .copied()
                    })
                    .flatten()
            })
            .collect()
    }

    /// Rebinds the selected openings, or every opening with the old code, to
    /// the new aperture.
    fn rebind_edited(&mut self, layer: usize, old: u32, code: u32) {
        let selected = self
            .selected_hits()
            .into_iter()
            .filter(|hit| hit.layer == layer)
            .map(|hit| hit.object)
            .collect::<Vec<_>>();
        let all = self.ui.stencil_paste.scope == PasteScope::Aperture;
        let codes = all.then(|| self.similar_codes(layer, old));
        for (index, object) in self.board.layers[layer].objects.iter_mut().enumerate() {
            let matches = codes
                .as_ref()
                .is_some_and(|codes| codes.contains(&object.aperture));
            if object.kind == ObjectKind::Flash && (matches || !all && selected.contains(&index)) {
                object.aperture = code;
            }
        }
    }

    /// Moves the edited openings by the difference between the requested shift
    /// and the one already written, so appending an edit does not accumulate.
    fn shift_edited(&mut self, layer: usize, old: u32, shift: (i64, i64)) {
        let (old_x, old_y) = self.ui.stencil_paste.applied_shift;
        let delta = (shift.0 - old_x, shift.1 - old_y);
        if delta == (0, 0) {
            return;
        }
        let targets = if self.ui.stencil_paste.scope == PasteScope::Aperture {
            let codes = self.similar_codes(layer, old);
            self.board.layers[layer]
                .objects
                .iter()
                .enumerate()
                .filter(|(_, object)| {
                    object.kind == ObjectKind::Flash && codes.contains(&object.aperture)
                })
                .map(|(index, _)| (layer, index))
                .collect::<Vec<_>>()
        } else {
            self.selected_hits()
                .into_iter()
                .filter(|hit| hit.layer == layer)
                .map(|hit| (layer, hit.object))
                .collect()
        };
        let mut scratch = etcharion_ops::History::new(1);
        let _ = etcharion_ops::translate_many(
            &mut self.board,
            &mut scratch,
            &targets,
            Nm::new(delta.0),
            Nm::new(delta.1),
        );
    }

    /// Writes the opening into the target paste layer.
    fn apply_stencil_aperture(&mut self) {
        let editing = self.ui.stencil_paste.editing;
        let positions = if let Some((layer, code)) = editing {
            self.editing_positions(layer, code)
        } else {
            self.paste_positions()
        };
        if positions.is_empty() {
            self.saved = Some(self.localizer.tr("stencil-paste-no-pad"));
            return;
        }
        let (width, height, radius) = self.stencil_opening();
        let shape = self.paste_shape(width, height, radius);
        let before_len = self.board.layers.len();
        let (target, before) = match self.ui.stencil_paste.target {
            Some(index) if self.board.layers[index].kind() == LayerKind::Paste => {
                (index, Some(self.snapshot_layer(index)))
            }
            _ => {
                let name = self.ui.stencil_paste.new_name.trim();
                let name = if name.is_empty() { "Stencil_1" } else { name };
                let side = self
                    .source_flash()
                    .map_or(LayerSide::Top, |(index, _)| self.board.layers[index].side);
                self.board
                    .push(Layer::new(name.to_owned(), LayerKind::Paste, side));
                (before_len, None)
            }
        };
        let code = self.aperture_code_for(target, &shape);
        let shift = self.stencil_shift_nm();
        // Editing in place rebinds the objects; only a move to another layer
        // needs new flashes, otherwise the same opening would be written twice.
        let in_place = editing.is_some_and(|(layer, _)| layer == target);
        if !in_place {
            for point in &positions {
                let point = Point::new(
                    Nm::new(point.x.get() + shift.0),
                    Nm::new(point.y.get() + shift.1),
                );
                self.board.layers[target].add_object(
                    ObjectKind::Flash,
                    code,
                    Nm::ZERO,
                    &[point],
                    &[],
                );
            }
        }
        // Editing rebinds the old objects to the new code; the old aperture is
        // left in the table because another object may still use it.
        if let Some((layer, old)) = editing
            && layer == target
        {
            self.rebind_edited(layer, old, code);
            self.shift_edited(layer, old, shift);
        }
        if let Some(before) = before {
            self.record_layer("paste aperture", before);
        } else {
            self.record_new_layers("paste aperture", before_len);
        }
        self.rebuild();
        self.ui.stencil_paste.target = Some(target);
        self.ui.stencil_paste.editing = Some((target, code));
        self.ui.stencil_paste.applied_shift = shift;
        self.saved = Some(self.localizer.tr("stencil-paste-created"));
    }
}

/// The codes on a layer whose aperture has exactly the same shape.
pub(super) fn similar_aperture_codes(layer: &Layer, code: u32) -> Vec<u32> {
    let Some(shape) = layer
        .apertures
        .get(&code)
        .map(|aperture| aperture.shape.clone())
    else {
        return vec![code];
    };
    layer
        .apertures
        .iter()
        .filter(|(_, aperture)| aperture.shape == shape)
        .map(|(code, _)| *code)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::similar_aperture_codes;
    use etcharion_model::{Aperture, ApertureShape, Layer, LayerKind, LayerSide, Nm};

    #[test]
    fn all_with_aperture_reaches_identical_shapes_with_other_codes() {
        let mut layer = Layer::new("F.Paste", LayerKind::Paste, LayerSide::Top);
        let circle = ApertureShape::Circle {
            diameter: Nm::new(1_000_000),
        };
        let square = ApertureShape::Rectangle {
            width: Nm::new(1_000_000),
            height: Nm::new(1_000_000),
            rotation: etcharion_model::Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        };
        for (code, shape) in [(10, circle.clone()), (11, circle), (12, square)] {
            layer.apertures.insert(code, Aperture { code, shape });
        }
        assert_eq!(similar_aperture_codes(&layer, 10), vec![10, 11]);
    }
}
