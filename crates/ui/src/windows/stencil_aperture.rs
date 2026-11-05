//! The stencil aperture window: a paste opening built over a copper pad.
//!
//! The reference screenshots describe a pattern editor: a source pad or
//! footprint, a target paste layer, a shape with its dimensions, a creation
//! mode and a compensation in each direction. Library and preset shapes carry
//! every aperture the model knows, including the home plate and thermal.

use super::stencil_shape::{dimensions_of, mm_row, stencil_choices};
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
    /// Every pad of the footprint.
    All,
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
    base_w: f32,
    base_h: f32,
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
    library_shape: Option<ApertureShape>,
    /// A paste opening being edited: its layer and code.
    editing: Option<(usize, u32)>,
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
        }
    }
}

impl Shell {
    /// Opens the paste aperture window on the current selection.
    pub(crate) fn open_stencil_aperture(&mut self) {
        self.ui.stencil_paste.open = true;
        self.ui.stencil_paste.seeded = false;
    }

    /// The selected copper pad, if the selection is one.
    fn paste_source(&self) -> Option<(usize, usize)> {
        let hit = self.selection?;
        let layer = self.board.layers.get(hit.layer)?;
        if layer.kind() != LayerKind::Copper
            || !matches!(layer.side, LayerSide::Top | LayerSide::Bottom)
        {
            return None;
        }
        let object = layer.objects.get(hit.object)?;
        (object.kind == ObjectKind::Flash).then_some((hit.layer, hit.object))
    }

    /// The selected paste opening, if the selection is one.
    fn selected_paste(&self) -> Option<(usize, usize)> {
        let hit = self.selection?;
        let layer = self.board.layers.get(hit.layer)?;
        if layer.kind() != LayerKind::Paste {
            return None;
        }
        let object = layer.objects.get(hit.object)?;
        (object.kind == ObjectKind::Flash).then_some((hit.layer, hit.object))
    }

    /// Copies the selected pad or opening into the fields, once per opening.
    fn seed_paste(&mut self) {
        if self.ui.stencil_paste.seeded {
            return;
        }
        self.ui.stencil_paste.seeded = true;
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
        paste.shape = PasteShape::Rectangle;
        let (width, height, radius, angle) = dimensions_of(&aperture.shape);
        paste.base_w = width as f32 / 1e6;
        paste.base_h = height as f32 / 1e6;
        paste.width_mm = paste.base_w;
        paste.height_mm = paste.base_h;
        paste.radius_mm = radius as f32 / 1e6;
        paste.angle_deg = angle as f32;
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
        paste.shape = match aperture.shape {
            ApertureShape::Circle { .. } => PasteShape::Circle,
            ApertureShape::Obround { .. } => PasteShape::Obround,
            ApertureShape::RoundedRectangle { .. } => PasteShape::Rounded,
            _ => PasteShape::Rectangle,
        };
        paste.seeded = true;
        self.ui.stencil_paste = paste;
    }

    /// The paste layers the target combo offers.
    fn paste_layers(&self) -> Vec<usize> {
        self.board
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.kind() == LayerKind::Paste)
            .map(|(index, _)| index)
            .collect()
    }

    /// The pads a Footprint selection covers.
    fn footprint_pads(&self) -> Vec<Point> {
        let Some((layer_index, object_index)) = self.paste_source() else {
            return Vec::new();
        };
        let layer = &self.board.layers[layer_index];
        let Some(seed) = layer
            .objects
            .get(object_index)
            .and_then(|object| layer.object_points(object).first().copied())
        else {
            return Vec::new();
        };
        let side = layer.side;
        let Some(component) = self
            .board
            .components
            .iter()
            .filter(|component| component.side == side)
            .min_by_key(|component| {
                (component.position.x.get() - seed.x.get()).abs()
                    + (component.position.y.get() - seed.y.get()).abs()
            })
        else {
            return vec![seed];
        };
        let (mut min_x, mut max_x) = (i64::MAX, i64::MIN);
        let (mut min_y, mut max_y) = (i64::MAX, i64::MIN);
        for pin in &component.pins {
            min_x = min_x.min(pin.position.x.get());
            max_x = max_x.max(pin.position.x.get());
            min_y = min_y.min(pin.position.y.get());
            max_y = max_y.max(pin.position.y.get());
        }
        if min_x > max_x {
            // A part without pins is a small box around its origin.
            let r = 4_000_000;
            min_x = component.position.x.get() - r;
            max_x = component.position.x.get() + r;
            min_y = component.position.y.get() - r;
            max_y = component.position.y.get() + r;
        }
        let margin = 1_000_000;
        let mut pads = Vec::new();
        for object in &layer.objects {
            if object.kind != ObjectKind::Flash {
                continue;
            }
            let Some(point) = layer.object_points(object).first().copied() else {
                continue;
            };
            if point.x.get() >= min_x - margin
                && point.x.get() <= max_x + margin
                && point.y.get() >= min_y - margin
                && point.y.get() <= max_y + margin
            {
                pads.push(point);
            }
        }
        if pads.is_empty() {
            pads.push(seed);
        }
        self.filter_show_pads(pads, seed, component.position)
    }

    /// The pads a Show Pads mode keeps.
    fn filter_show_pads(&self, mut pads: Vec<Point>, seed: Point, centre: Point) -> Vec<Point> {
        match self.ui.stencil_paste.show {
            ShowPads::Single => vec![seed],
            ShowPads::All => pads,
            ShowPads::PairX => {
                pads.sort_by_key(|point| ((point.y.get() - seed.y.get()).abs(), point.x.get()));
                pads.truncate(2);
                pads
            }
            ShowPads::PairY => {
                pads.sort_by_key(|point| ((point.x.get() - seed.x.get()).abs(), point.y.get()));
                pads.truncate(2);
                pads
            }
            ShowPads::Quad => {
                pads.sort_by_key(|point| {
                    (point.x.get() - centre.x.get()).abs() + (point.y.get() - centre.y.get()).abs()
                });
                pads.truncate(4);
                pads
            }
        }
    }

    /// The positions the opening is written at.
    fn paste_positions(&mut self) -> Vec<Point> {
        let Some((layer_index, object_index)) = self.paste_source() else {
            return Vec::new();
        };
        let layer = &self.board.layers[layer_index];
        let Some(seed) = layer
            .objects
            .get(object_index)
            .and_then(|object| layer.object_points(object).first().copied())
        else {
            return Vec::new();
        };
        match self.ui.stencil_paste.select {
            PasteSelect::Footprint => self.footprint_pads(),
            PasteSelect::Library => vec![seed],
            PasteSelect::Graphic => {
                if self.ui.stencil_paste.scope == PasteScope::Single {
                    return vec![seed];
                }
                let code = layer.objects[object_index].aperture;
                layer
                    .objects
                    .iter()
                    .filter(|object| object.kind == ObjectKind::Flash && object.aperture == code)
                    .filter_map(|object| layer.object_points(object).first().copied())
                    .collect()
            }
        }
    }

    /// The opening size after the creation mode and the compensation.
    fn stencil_opening(&self) -> (f32, f32, f32) {
        let (mut width, mut height, mut radius) = match self.ui.stencil_paste.creation {
            PasteCreation::ChangeShape | PasteCreation::Offset => (
                self.ui.stencil_paste.width_mm,
                self.ui.stencil_paste.height_mm,
                self.ui.stencil_paste.radius_mm,
            ),
            PasteCreation::Scale => {
                let scale = self.ui.stencil_paste.scale_percent / 100.0;
                (
                    self.ui.stencil_paste.base_w * scale,
                    self.ui.stencil_paste.base_h * scale,
                    self.ui.stencil_paste.radius_mm * scale,
                )
            }
            PasteCreation::HeelToe => (
                self.ui.stencil_paste.base_w
                    + self.ui.stencil_paste.heel_mm
                    + self.ui.stencil_paste.toe_mm,
                self.ui.stencil_paste.base_h,
                self.ui.stencil_paste.radius_mm,
            ),
        };
        if self.ui.stencil_paste.symmetrical {
            let compensation = self.ui.stencil_paste.compensation_mm;
            width += compensation * 2.0;
            height += compensation * 2.0;
            radius += compensation;
        } else {
            width += self.ui.stencil_paste.left_mm + self.ui.stencil_paste.right_mm;
            height += self.ui.stencil_paste.up_mm + self.ui.stencil_paste.down_mm;
        }
        (width.max(0.001), height.max(0.001), radius.max(0.0))
    }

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
        let mut open = self.ui.stencil_paste.open;
        egui::Window::new(self.localizer.tr("stencil-paste-title"))
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(660.0)
            .min_width(560.0)
            .resizable(true)
            .show(ctx, |ui| self.stencil_aperture_body(ui));
        self.ui.stencil_paste.open = open;
    }

    fn stencil_aperture_body(&mut self, ui: &mut egui::Ui) {
        self.stencil_source_rows(ui);
        ui.separator();
        ui.horizontal_top(|ui| {
            self.stencil_aperture_preview(ui);
            ui.vertical(|ui| self.stencil_aperture_pattern(ui));
        });
        ui.separator();
        self.stencil_aperture_compensation(ui);
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button(self.localizer.tr("stencil-paste-apply"))
                .clicked()
            {
                self.apply_stencil_aperture();
            }
            if ui.button(self.localizer.tr("panel-reset")).clicked() {
                self.ui.stencil_paste = StencilPasteUi {
                    open: true,
                    ..StencilPasteUi::default()
                };
            }
        });
    }

    fn stencil_source_rows(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stencil-paste-source"));
            if let Some((layer, object)) = self.selected_paste() {
                let code = self.board.layers[layer].objects[object].aperture;
                ui.label(
                    egui::RichText::new(format!(
                        "{} · D{code} · {}",
                        self.board.layers[layer].name,
                        self.localizer.tr("stencil-paste-editing")
                    ))
                    .size(10.5)
                    .monospace(),
                );
            } else if let Some((layer, object)) = self.paste_source() {
                let code = self.board.layers[layer].objects[object].aperture;
                ui.label(
                    egui::RichText::new(format!("{} · D{code}", self.board.layers[layer].name))
                        .size(10.5)
                        .monospace(),
                );
            } else {
                ui.label(
                    egui::RichText::new(self.localizer.tr("stencil-paste-no-pad"))
                        .size(10.5)
                        .color(self.theme.warn()),
                );
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stencil-paste-select"));
            for (mode, key) in [
                (PasteSelect::Graphic, "stencil-paste-graphic"),
                (PasteSelect::Footprint, "stencil-paste-footprint"),
                (PasteSelect::Library, "stencil-paste-library"),
            ] {
                if ui
                    .selectable_label(self.ui.stencil_paste.select == mode, self.localizer.tr(key))
                    .clicked()
                {
                    self.ui.stencil_paste.select = mode;
                }
            }
        });
        match self.ui.stencil_paste.select {
            PasteSelect::Graphic => {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("stencil-paste-scope"));
                    for (scope, key) in [
                        (PasteScope::Single, "stencil-paste-single"),
                        (PasteScope::Aperture, "stencil-paste-all"),
                    ] {
                        if ui
                            .selectable_label(
                                self.ui.stencil_paste.scope == scope,
                                self.localizer.tr(key),
                            )
                            .clicked()
                        {
                            self.ui.stencil_paste.scope = scope;
                        }
                    }
                });
            }
            PasteSelect::Footprint => {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("stencil-paste-show"));
                    for (show, key) in [
                        (ShowPads::Single, "stencil-paste-single"),
                        (ShowPads::PairX, "stencil-paste-pair-x"),
                        (ShowPads::PairY, "stencil-paste-pair-y"),
                        (ShowPads::Quad, "stencil-paste-quad"),
                        (ShowPads::All, "stencil-paste-all-pads"),
                    ] {
                        if ui
                            .selectable_label(
                                self.ui.stencil_paste.show == show,
                                self.localizer.tr(key),
                            )
                            .clicked()
                        {
                            self.ui.stencil_paste.show = show;
                        }
                    }
                });
            }
            PasteSelect::Library => self.stencil_library_choice(ui),
        }
        self.stencil_paste_target_row(ui);
    }

    fn stencil_paste_target_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stencil-paste-target"));
            let layers = self.paste_layers();
            let label = self
                .ui
                .stencil_paste
                .target
                .and_then(|index| self.board.layers.get(index))
                .map_or_else(
                    || self.localizer.tr("stencil-paste-new-layer"),
                    |layer| layer.name.clone(),
                );
            egui::ComboBox::from_id_salt("stencil-paste-target")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.ui.stencil_paste.target.is_none(),
                            self.localizer.tr("stencil-paste-new-layer"),
                        )
                        .clicked()
                    {
                        self.ui.stencil_paste.target = None;
                    }
                    for index in layers {
                        let name = self.board.layers[index].name.clone();
                        if ui
                            .selectable_label(self.ui.stencil_paste.target == Some(index), name)
                            .clicked()
                        {
                            self.ui.stencil_paste.target = Some(index);
                        }
                    }
                });
            if self.ui.stencil_paste.target.is_none() {
                ui.add(
                    egui::TextEdit::singleline(&mut self.ui.stencil_paste.new_name)
                        .desired_width(120.0),
                );
            }
        });
    }

    fn stencil_library_choice(&mut self, ui: &mut egui::Ui) {
        let choices = stencil_choices(self);
        let selected = self
            .ui
            .stencil_paste
            .library_index
            .min(choices.len().saturating_sub(1));
        let label = choices.get(selected).map_or_else(
            || self.localizer.tr("stencil-paste-no-library"),
            |(name, _)| name.clone(),
        );
        egui::ComboBox::from_id_salt("stencil-paste-library")
            .selected_text(label)
            .show_ui(ui, |ui| {
                for (index, (name, _)) in choices.iter().enumerate() {
                    if ui.selectable_label(selected == index, name).clicked() {
                        self.ui.stencil_paste.library_index = index;
                        self.ui.stencil_paste.library_shape =
                            choices.get(index).map(|(_, shape)| shape.clone());
                    }
                }
            });
    }

    fn stencil_aperture_preview(&mut self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(250.0, 160.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, self.theme.field());
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(2),
            egui::Stroke::new(1.0, self.theme.panel_stroke()),
            egui::StrokeKind::Inside,
        );
        let (width, height, radius) = self.stencil_opening();
        let shape = self.paste_shape(width, height, radius);
        let Some(rings) = shape.outline() else {
            return;
        };
        let Some(ring) = rings.first() else {
            return;
        };
        let mut min = [i64::MAX; 2];
        let mut max = [i64::MIN; 2];
        for point in ring {
            min[0] = min[0].min(point.x.get());
            min[1] = min[1].min(point.y.get());
            max[0] = max[0].max(point.x.get());
            max[1] = max[1].max(point.y.get());
        }
        let span = ((max[0] - min[0]).max(max[1] - min[1]).max(1)) as f32;
        let scale = (rect.width().min(rect.height()) * 0.78) / span;
        let centre = rect.center();
        let points = ring
            .iter()
            .map(|point| {
                egui::pos2(
                    centre.x + point.x.get() as f32 * scale,
                    centre.y - point.y.get() as f32 * scale,
                )
            })
            .collect::<Vec<_>>();
        if points.len() > 1 {
            painter.add(egui::Shape::line(
                points,
                egui::Stroke::new(1.4, self.theme.accent_strong()),
            ));
        }
        painter.text(
            rect.left_bottom() + egui::vec2(6.0, -6.0),
            egui::Align2::LEFT_BOTTOM,
            self.localizer.tr("stencil-paste-preview"),
            egui::FontId::proportional(9.0),
            self.theme.text_tertiary(),
        );
    }

    fn stencil_creation_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.localizer.tr("stencil-paste-creation"));
            for (mode, key) in [
                (PasteCreation::ChangeShape, "stencil-paste-shape-mode"),
                (PasteCreation::Offset, "stencil-paste-offset"),
                (PasteCreation::Scale, "stencil-paste-scale"),
                (PasteCreation::HeelToe, "stencil-paste-heel-toe"),
            ] {
                if ui
                    .selectable_label(
                        self.ui.stencil_paste.creation == mode,
                        self.localizer.tr(key),
                    )
                    .clicked()
                {
                    self.ui.stencil_paste.creation = mode;
                    self.ui.stencil_paste.library_shape = None;
                }
            }
        });
    }

    fn stencil_aperture_pattern(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.localizer.tr("stencil-paste-pattern"))
                .size(10.5)
                .strong(),
        );
        self.stencil_creation_row(ui);

        if self.ui.stencil_paste.select == PasteSelect::Library {
            return;
        }
        egui::ComboBox::from_id_salt("stencil-paste-shape")
            .selected_text(self.localizer.tr(self.ui.stencil_paste.shape.key()))
            .show_ui(ui, |ui| {
                for shape in [
                    PasteShape::Rectangle,
                    PasteShape::Rounded,
                    PasteShape::Circle,
                    PasteShape::Obround,
                ] {
                    if ui
                        .selectable_label(
                            self.ui.stencil_paste.shape == shape,
                            self.localizer.tr(shape.key()),
                        )
                        .clicked()
                    {
                        self.ui.stencil_paste.shape = shape;
                    }
                }
            });
        match self.ui.stencil_paste.creation {
            PasteCreation::Scale => {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("stencil-paste-scale-percent"));
                    ui.add(
                        egui::DragValue::new(&mut self.ui.stencil_paste.scale_percent)
                            .speed(0.5)
                            .range(10.0..=200.0)
                            .suffix(" %"),
                    );
                });
            }
            PasteCreation::HeelToe => {
                ui.horizontal(|ui| {
                    ui.label(self.localizer.tr("stencil-paste-heel"));
                    ui.add(
                        egui::DragValue::new(&mut self.ui.stencil_paste.heel_mm)
                            .speed(0.01)
                            .range(-1.0..=1.0)
                            .max_decimals(3)
                            .suffix(" mm"),
                    );
                    ui.label(self.localizer.tr("stencil-paste-toe"));
                    ui.add(
                        egui::DragValue::new(&mut self.ui.stencil_paste.toe_mm)
                            .speed(0.01)
                            .range(-1.0..=1.0)
                            .max_decimals(3)
                            .suffix(" mm"),
                    );
                });
            }
            PasteCreation::ChangeShape | PasteCreation::Offset => {
                mm_row(
                    ui,
                    &self.localizer,
                    self.theme,
                    "stencil-paste-width",
                    &mut self.ui.stencil_paste.width_mm,
                );
                if self.ui.stencil_paste.shape != PasteShape::Circle {
                    mm_row(
                        ui,
                        &self.localizer,
                        self.theme,
                        "stencil-paste-height",
                        &mut self.ui.stencil_paste.height_mm,
                    );
                }
                if self.ui.stencil_paste.shape == PasteShape::Rounded {
                    mm_row(
                        ui,
                        &self.localizer,
                        self.theme,
                        "stencil-paste-radius",
                        &mut self.ui.stencil_paste.radius_mm,
                    );
                }
                if matches!(
                    self.ui.stencil_paste.shape,
                    PasteShape::Rectangle | PasteShape::Obround
                ) {
                    ui.horizontal(|ui| {
                        ui.label(self.localizer.tr("stencil-paste-angle"));
                        ui.add(
                            egui::DragValue::new(&mut self.ui.stencil_paste.angle_deg)
                                .speed(0.5)
                                .range(-180.0..=180.0)
                                .suffix("°"),
                        );
                    });
                }
            }
        }
    }

    fn stencil_aperture_compensation(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(self.localizer.tr("stencil-paste-compensation"))
                .size(10.5)
                .strong(),
        );
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut self.ui.stencil_paste.symmetrical,
                true,
                self.localizer.tr("stencil-paste-symmetrical"),
            );
            ui.selectable_value(
                &mut self.ui.stencil_paste.symmetrical,
                false,
                self.localizer.tr("stencil-paste-asymmetrical"),
            );
        });
        if self.ui.stencil_paste.symmetrical {
            mm_row(
                ui,
                &self.localizer,
                self.theme,
                "stencil-paste-compensation-mm",
                &mut self.ui.stencil_paste.compensation_mm,
            );
        } else {
            ui.horizontal(|ui| {
                for (key, value) in [
                    ("stencil-paste-left", &mut self.ui.stencil_paste.left_mm),
                    ("stencil-paste-right", &mut self.ui.stencil_paste.right_mm),
                    ("stencil-paste-up", &mut self.ui.stencil_paste.up_mm),
                    ("stencil-paste-down", &mut self.ui.stencil_paste.down_mm),
                ] {
                    ui.label(self.localizer.tr(key));
                    ui.add(
                        egui::DragValue::new(value)
                            .speed(0.01)
                            .range(-0.5..=0.5)
                            .max_decimals(3)
                            .suffix(" mm"),
                    );
                }
            });
        }
    }

    /// Writes the opening into the target paste layer.
    fn apply_stencil_aperture(&mut self) {
        let editing = self.ui.stencil_paste.editing;
        let positions = if let Some((layer, code)) = editing {
            if self.ui.stencil_paste.scope == PasteScope::Aperture {
                self.board.layers[layer]
                    .objects
                    .iter()
                    .filter(|object| object.kind == ObjectKind::Flash && object.aperture == code)
                    .filter_map(|object| {
                        self.board.layers[layer]
                            .object_points(object)
                            .first()
                            .copied()
                    })
                    .collect::<Vec<_>>()
            } else {
                self.selection
                    .filter(|hit| hit.layer == layer)
                    .and_then(|hit| {
                        self.board.layers[layer]
                            .objects
                            .get(hit.object)
                            .and_then(|object| {
                                self.board.layers[layer]
                                    .object_points(object)
                                    .first()
                                    .copied()
                            })
                    })
                    .into_iter()
                    .collect()
            }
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
                    .paste_source()
                    .map_or(LayerSide::Top, |(index, _)| self.board.layers[index].side);
                self.board
                    .push(Layer::new(name.to_owned(), LayerKind::Paste, side));
                (before_len, None)
            }
        };
        let code = self.board.layers[target]
            .apertures
            .keys()
            .max()
            .copied()
            .unwrap_or(0)
            + 1;
        self.board.layers[target]
            .apertures
            .insert(code, Aperture { code, shape });
        let shift = if self.ui.stencil_paste.creation == PasteCreation::HeelToe {
            (
                ((self.ui.stencil_paste.toe_mm - self.ui.stencil_paste.heel_mm) * 0.5 * 1e6) as i64,
                0,
            )
        } else if self.ui.stencil_paste.symmetrical {
            (0, 0)
        } else {
            (
                ((self.ui.stencil_paste.right_mm - self.ui.stencil_paste.left_mm) * 1e6) as i64,
                ((self.ui.stencil_paste.up_mm - self.ui.stencil_paste.down_mm) * 1e6) as i64,
            )
        };
        for point in &positions {
            let point = Point::new(
                Nm::new(point.x.get() + shift.0),
                Nm::new(point.y.get() + shift.1),
            );
            self.board.layers[target].add_object(ObjectKind::Flash, code, Nm::ZERO, &[point], &[]);
        }
        // Editing rebinds the old objects to the new code; the old aperture is
        // left in the table because another object may still use it.
        if let Some((layer, old)) = editing
            && layer == target
        {
            let single = self
                .selection
                .filter(|hit| hit.layer == layer)
                .map(|hit| hit.object);
            let all = self.ui.stencil_paste.scope == PasteScope::Aperture;
            for (index, object) in self.board.layers[target].objects.iter_mut().enumerate() {
                if object.kind == ObjectKind::Flash
                    && object.aperture == old
                    && (all || single == Some(index))
                {
                    object.aperture = code;
                }
            }
        }
        if let Some(before) = before {
            self.record_layer("paste aperture", before);
        } else {
            self.record_new_layers("paste aperture", before_len);
        }
        self.rebuild();
        self.ui.stencil_paste.target = Some(target);
        self.ui.stencil_paste.editing = Some((target, code));
        self.saved = Some(self.localizer.tr("stencil-paste-created"));
    }
}
