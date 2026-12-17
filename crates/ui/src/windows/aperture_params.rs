//! Shape parameters of the aperture editor.
//!
//! One section per question: what size it is, how its edges are treated, and
//! what the shape family adds on top. A row that moved shows the number it was
//! loaded as, so an edit is compared with something rather than remembered.

use super::aperture_state::resolved_corner_radius_mm;
use crate::*;
use etcharion_model::{Nm, Point};

/// Whether a value moved away from the shape that was loaded.
fn moved(current: f32, was: Option<f32>) -> bool {
    was.is_some_and(|was| (was - current).abs() > 1e-4)
}

/// The "was" note for a row: only what actually changed.
fn was_mm(was: Option<f32>) -> String {
    was.map_or_else(String::new, |was| format!("{was:.3}"))
}

/// The deepest cut a variant accepts at these dimensions, in millimetres.
fn cut_limit_mm(width: f32, height: f32, variant: etcharion_model::HomePlateVariant) -> f32 {
    let limit = variant.cut_limit(
        Nm::from_mm(f64::from(width.max(0.0))),
        Nm::from_mm(f64::from(height.max(0.0))),
    );
    limit.to_mm() as f32
}

/// The legal cut at these dimensions, and whether the value had to move.
fn legal_cut(
    cut: f32,
    width: f32,
    height: f32,
    variant: etcharion_model::HomePlateVariant,
) -> (f32, bool) {
    let limit = cut_limit_mm(width, height, variant);
    let clamped = cut.clamp(0.0, limit);
    (clamped, (clamped - cut).abs() > 1e-6)
}

/// The largest corner radius at these dimensions, in millimetres.
fn corner_limit_mm(width: f32, height: f32) -> f32 {
    etcharion_model::HomePlateVariant::Plain
        .corner_limit(
            Nm::from_mm(f64::from(width.max(0.0))),
            Nm::from_mm(f64::from(height.max(0.0))),
        )
        .to_mm() as f32
}

/// The legal corner radius at these dimensions, and whether it moved.
fn legal_corner(radius: f32, width: f32, height: f32) -> (f32, bool) {
    let limit = corner_limit_mm(width, height);
    let clamped = radius.clamp(0.0, limit);
    (clamped, (clamped - radius).abs() > 1e-6)
}

/// The largest D-pack pad corner at these dimensions, in millimetres.
fn dpack_corner_limit_mm(width: f32, height: f32) -> f32 {
    etcharion_model::ApertureShape::dpack_corner_limit(
        Nm::from_mm(f64::from(width.max(0.0))),
        Nm::from_mm(f64::from(height.max(0.0))),
    )
    .to_mm() as f32
}

/// The legal D-pack pad corner, and whether it had to move.
fn legal_dpack_corner(corner: f32, width: f32, height: f32) -> (f32, bool) {
    let limit = dpack_corner_limit_mm(width, height);
    let clamped = corner.clamp(0.0, limit);
    (clamped, (clamped - corner).abs() > 1e-6)
}

impl Shell {
    /// The localised reason the cut moved to the variant's limit.
    fn cut_clamped_note(&self, value: f32) -> String {
        self.localizer
            .tr_args("aperture-cut-limit", &[("value", format!("{value:.3}"))])
    }

    /// The localised reason the corner radius moved to its limit.
    fn corner_clamped_note(&self, value: f32) -> String {
        self.localizer
            .tr_args("aperture-corner-limit", &[("value", format!("{value:.3}"))])
    }

    /// Pulls the corner radius back to its limit after a load, with a reason.
    pub(crate) fn clamp_loaded_corner(&mut self) {
        match self.editors.aperture_shape {
            ShapeChoice::HomePlate => {
                let width = self.editors.aperture_width_mm;
                let height = self.editors.aperture_height_mm;
                let state = &self.editors.aperture_state;
                let (radius, moved) = legal_corner(state.corner_radius_mm, width, height);
                let note = moved.then(|| self.corner_clamped_note(radius));
                self.editors.aperture_state.corner_radius_mm = radius;
                if note.is_some() {
                    self.editors.aperture_state.corner_note = note;
                }
            }
            ShapeChoice::DPack => {
                let width = self.editors.aperture_width_mm;
                let height = self.editors.aperture_height_mm;
                let state = &self.editors.aperture_state;
                let (corner, moved) = legal_dpack_corner(state.dpack_corner_mm, width, height);
                let note = moved.then(|| self.corner_clamped_note(corner));
                self.editors.aperture_state.dpack_corner_mm = corner;
                if note.is_some() {
                    self.editors.aperture_state.dpack_corner_note = note;
                }
            }
            _ => {}
        }
    }

    /// Pulls the cut field back to the variant's limit, with a reason when it
    /// came in outside the range.
    pub(crate) fn clamp_loaded_cut(&mut self) {
        if self.editors.aperture_shape != ShapeChoice::HomePlate {
            return;
        }
        let (cut, moved) = legal_cut(
            self.editors.aperture_state.cut_mm,
            self.editors.aperture_width_mm,
            self.editors.aperture_height_mm,
            self.editors.aperture_state.plate,
        );
        self.editors.aperture_state.cut_mm = cut;
        if moved {
            self.editors.aperture_state.cut_note = Some(self.cut_clamped_note(cut));
        }
    }

    /// The parameters the chosen shape takes, section by section.
    pub(crate) fn aperture_parameters(&mut self, ui: &mut egui::Ui) {
        if self.editors.aperture_shape == ShapeChoice::Outline {
            self.outline_section(ui);
            return;
        }
        self.size_section(ui);
        if self.editors.aperture_shape == ShapeChoice::Rectangle {
            self.edge_section(ui);
        }
        self.more_section(ui);
    }

    /// A section header with the count of moved rows on the right.
    fn section_head(&self, ui: &mut egui::Ui, title: &str, changed: usize) {
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(title.to_uppercase())
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            if changed > 0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{changed} {}",
                            self.localizer.tr("aperture-changed")
                        ))
                        .size(10.5)
                        .color(self.theme.warn()),
                    );
                });
            }
        });
        ui.add_space(3.0);
    }

    /// A label, the editor and, when it moved, the number it was loaded as.
    fn param_row(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        was: Option<String>,
        changed: bool,
        field: impl FnOnce(&mut egui::Ui),
    ) {
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(egui::RichText::new(label).size(11.0).color(if changed {
                    self.theme.warn()
                } else {
                    self.theme.text_secondary()
                })),
            );
            field(ui);
            if let Some(was) = was {
                ui.label(
                    egui::RichText::new(format!("← {was}"))
                        .size(10.5)
                        .monospace()
                        .color(self.theme.text_tertiary()),
                );
            }
        });
    }

    /// A millimetre row.
    fn length_row(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        value: &mut f32,
        loaded: Option<f32>,
        minimum: f32,
    ) {
        self.length_row_bounded(ui, label, value, loaded, minimum, 20.0);
    }

    /// A millimetre row with its own upper bound.
    fn length_row_bounded(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        value: &mut f32,
        loaded: Option<f32>,
        minimum: f32,
        maximum: f32,
    ) {
        let current = *value;
        let changed = moved(current, loaded);
        let note = changed.then(|| was_mm(loaded));
        let mut edited = current;
        self.param_row(ui, label, note, changed, |ui| {
            ui.add(
                egui::DragValue::new(&mut edited)
                    .speed(0.01)
                    .range(minimum..=maximum)
                    .max_decimals(4)
                    .suffix(" mm"),
            );
        });
        if edited != current {
            *value = edited;
        }
    }

    /// A whole-number row.
    fn count_row(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        value: &mut u32,
        loaded: Option<u32>,
        maximum: u32,
    ) {
        let current = *value;
        let changed = loaded.is_some_and(|was| was != current);
        let note = changed.then(|| loaded.unwrap_or(current).to_string());
        let mut edited = current;
        self.param_row(ui, label, note, changed, |ui| {
            ui.add(
                egui::DragValue::new(&mut edited)
                    .speed(0.5)
                    .range(1..=maximum),
            );
        });
        if edited != current {
            *value = edited;
        }
    }

    /// Width, height and the angle that goes with them.
    fn size_section(&mut self, ui: &mut egui::Ui) {
        let marks = self.field_marks();
        let changed = [
            marks.width,
            marks.height,
            marks.radius,
            marks.vertices,
            marks.rotation,
        ]
        .into_iter()
        .filter(|moved| *moved)
        .count();
        self.section_head(ui, &self.localizer.tr("aperture-size"), changed);
        let loaded = self.editors.aperture_state.loaded;
        match self.editors.aperture_shape {
            ShapeChoice::Circle => {
                let label = self.localizer.tr("panel-diameter");
                let mut width = self.editors.aperture_width_mm;
                self.length_row(ui, &label, &mut width, loaded.width, 0.01);
                self.editors.aperture_width_mm = width;
            }
            ShapeChoice::Polygon => {
                let label = self.localizer.tr("panel-diameter");
                let mut width = self.editors.aperture_width_mm;
                self.length_row(ui, &label, &mut width, loaded.width, 0.01);
                self.editors.aperture_width_mm = width;
                let vertices = self.localizer.tr("aperture-vertices");
                let mut count = self.editors.aperture_state.vertices;
                self.count_row(ui, &vertices, &mut count, loaded.vertices, 64);
                self.editors.aperture_state.vertices = count;
                self.rotation_row(ui);
            }
            ShapeChoice::Thermal => {
                let label = self.localizer.tr("panel-diameter");
                let mut width = self.editors.aperture_width_mm;
                self.length_row(ui, &label, &mut width, loaded.width, 0.01);
                self.editors.aperture_width_mm = width;
                self.rotation_row(ui);
            }
            _ => {
                let label = self.localizer.tr("panel-width");
                let mut width = self.editors.aperture_width_mm;
                self.length_row(ui, &label, &mut width, loaded.width, 0.01);
                self.editors.aperture_width_mm = width;
                let label = self.localizer.tr("panel-height");
                let mut height = self.editors.aperture_height_mm;
                self.length_row(ui, &label, &mut height, loaded.height, 0.01);
                self.editors.aperture_height_mm = height;
                self.rotation_row(ui);
            }
        }
        self.clamp_plate_cut();
        self.clamp_plate_corner();
        self.clamp_pack_corner();
    }

    /// Keeps the D-pack pad corner legal after a size change.
    fn clamp_pack_corner(&mut self) {
        if self.editors.aperture_shape != ShapeChoice::DPack {
            return;
        }
        let state = &self.editors.aperture_state;
        let (corner, moved) = legal_dpack_corner(
            state.dpack_corner_mm,
            self.editors.aperture_width_mm,
            self.editors.aperture_height_mm,
        );
        if !moved {
            return;
        }
        let note = self.corner_clamped_note(corner);
        self.editors.aperture_state.dpack_corner_mm = corner;
        self.editors.aperture_state.dpack_corner_note = Some(note);
    }

    /// Keeps the corner radius legal after a size change.
    fn clamp_plate_corner(&mut self) {
        if self.editors.aperture_shape != ShapeChoice::HomePlate {
            return;
        }
        let width = self.editors.aperture_width_mm;
        let height = self.editors.aperture_height_mm;
        let state = &self.editors.aperture_state;
        let (radius, moved) = legal_corner(state.corner_radius_mm, width, height);
        if !moved {
            return;
        }
        let note = self.corner_clamped_note(radius);
        self.editors.aperture_state.corner_radius_mm = radius;
        self.editors.aperture_state.corner_note = Some(note);
    }

    /// Keeps the cut inside the chosen variant's limit after a size change.
    fn clamp_plate_cut(&mut self) {
        if self.editors.aperture_shape != ShapeChoice::HomePlate {
            return;
        }
        let state = &self.editors.aperture_state;
        let (cut, moved) = legal_cut(
            state.cut_mm,
            self.editors.aperture_width_mm,
            self.editors.aperture_height_mm,
            state.plate,
        );
        if !moved {
            return;
        }
        let note = self
            .localizer
            .tr_args("aperture-cut-limit", &[("value", format!("{cut:.3}"))]);
        self.editors.aperture_state.cut_mm = cut;
        self.editors.aperture_state.cut_note = Some(note);
    }

    /// The counter-clockwise angle, shown wherever the model carries one.
    fn rotation_row(&mut self, ui: &mut egui::Ui) {
        let marks = self.field_marks();
        let current = self.editors.aperture_state.rotation;
        let changed = marks.rotation || moved(current, self.editors.aperture_state.loaded.rotation);
        let note = changed.then(|| {
            format!(
                "{:.1}°",
                self.editors.aperture_state.loaded.rotation.unwrap_or(0.0)
            )
        });
        let label = self.localizer.tr("aperture-rotation");
        let mut edited = current;
        self.param_row(ui, &label, note, changed, |ui| {
            ui.add(
                egui::DragValue::new(&mut edited)
                    .speed(1.0)
                    .range(-360.0..=360.0)
                    .suffix("°"),
            );
        });
        if edited != current {
            self.editors.aperture_state.rotation = edited;
        }
    }

    /// Corner treatment and mirroring: the plain rectangle's own choices.
    fn edge_section(&mut self, ui: &mut egui::Ui) {
        let marks = self.field_marks();
        let changed = [marks.corner, marks.radius]
            .into_iter()
            .filter(|moved| *moved)
            .count();
        self.section_head(ui, &self.localizer.tr("aperture-edges"), changed);
        let quiet = self.theme.text_tertiary();
        let mut corner = self.editors.aperture_state.corner;
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("aperture-corners"))
                        .size(11.0)
                        .color(if marks.corner {
                            self.theme.warn()
                        } else {
                            quiet
                        }),
                ),
            );
            use etcharion_model::CornerStyle as C;
            for choice in [C::Square, C::Round, C::Chamfer] {
                let label = self.corner_label(choice);
                ui.selectable_value(&mut corner, choice, egui::RichText::new(label).size(10.5));
            }
        });
        self.editors.aperture_state.corner = corner;
        self.editors.aperture_radius_mm = resolved_corner_radius_mm(
            corner,
            self.editors.aperture_radius_mm,
            self.editors.aperture_width_mm,
            self.editors.aperture_height_mm,
        );
        if corner != etcharion_model::CornerStyle::Square {
            let label = self.localizer.tr("aperture-corner-size");
            let mut radius = self.editors.aperture_radius_mm;
            self.length_row(
                ui,
                &label,
                &mut radius,
                self.editors.aperture_state.loaded.radius,
                0.0,
            );
            self.editors.aperture_radius_mm = radius;
            ui.label(
                egui::RichText::new(self.localizer.tr("aperture-corner-size-hint"))
                    .size(10.5)
                    .color(quiet),
            );
        }
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("aperture-mirror"))
                        .size(11.0)
                        .color(quiet),
                ),
            );
            egui::ComboBox::from_id_salt("rect-mirror")
                .width(90.0)
                .selected_text(self.mirror_label(self.editors.aperture_state.mirror))
                .show_ui(ui, |ui| {
                    use etcharion_model::Mirror as M;
                    let all = [M::None, M::X, M::Y];
                    let labels = all.map(|mirror| self.mirror_label(mirror));
                    for (mirror, label) in all.into_iter().zip(labels) {
                        ui.selectable_value(&mut self.editors.aperture_state.mirror, mirror, label);
                    }
                });
        });
    }

    /// The parameters only the multi-part families take.
    fn more_section(&mut self, ui: &mut egui::Ui) {
        let loaded = self.editors.aperture_state.loaded;
        let shape = self.editors.aperture_shape;
        let title = match shape {
            ShapeChoice::Donut
            | ShapeChoice::Thermal
            | ShapeChoice::DPack
            | ShapeChoice::HomePlate => self.localizer.tr(shape.key()),
            _ => return,
        };
        self.section_head(ui, &title, 0);
        match self.editors.aperture_shape {
            ShapeChoice::Donut => {
                let label = self.localizer.tr("aperture-thickness");
                let mut thickness = self.editors.aperture_state.thickness_mm;
                self.length_row(ui, &label, &mut thickness, loaded.thickness, 0.01);
                self.editors.aperture_state.thickness_mm = thickness;
            }
            ShapeChoice::Thermal => {
                let label = self.localizer.tr("aperture-inner");
                let mut inner = self.editors.aperture_state.inner_mm;
                self.length_row(ui, &label, &mut inner, loaded.inner, 0.01);
                self.editors.aperture_state.inner_mm = inner;
                let label = self.localizer.tr("aperture-spoke-angle");
                let current = self.editors.aperture_state.spoke_angle;
                let changed = moved(current, loaded.spoke_angle);
                let note = changed.then(|| format!("{:.1}°", loaded.spoke_angle.unwrap_or(0.0)));
                let mut edited = current;
                self.param_row(ui, &label, note, changed, |ui| {
                    ui.add(
                        egui::DragValue::new(&mut edited)
                            .speed(1.0)
                            .range(5.0..=180.0)
                            .suffix("°"),
                    );
                });
                if edited != current {
                    self.editors.aperture_state.spoke_angle = edited;
                }
                let label = self.localizer.tr("aperture-gap");
                let mut gap = self.editors.aperture_state.gap_mm;
                self.length_row(ui, &label, &mut gap, loaded.gap, 0.01);
                self.editors.aperture_state.gap_mm = gap;
                let label = self.localizer.tr("aperture-spokes");
                let mut spokes = self.editors.aperture_state.spokes;
                self.count_row(ui, &label, &mut spokes, loaded.spokes, 24);
                self.editors.aperture_state.spokes = spokes;
            }
            ShapeChoice::DPack => {
                let label = self.localizer.tr("aperture-gap-x");
                let mut gap = self.editors.aperture_state.gap_x_mm;
                self.length_row(ui, &label, &mut gap, loaded.gap_x, 0.0);
                self.editors.aperture_state.gap_x_mm = gap;
                let label = self.localizer.tr("aperture-gap-y");
                let mut gap = self.editors.aperture_state.gap_y_mm;
                self.length_row(ui, &label, &mut gap, loaded.gap_y, 0.0);
                self.editors.aperture_state.gap_y_mm = gap;
                let label = self.localizer.tr("aperture-columns");
                let mut columns = self.editors.aperture_state.columns;
                self.count_row(ui, &label, &mut columns, loaded.columns, 64);
                self.editors.aperture_state.columns = columns;
                let label = self.localizer.tr("aperture-rows");
                let mut rows = self.editors.aperture_state.rows;
                self.count_row(ui, &label, &mut rows, loaded.rows, 64);
                self.editors.aperture_state.rows = rows;
                self.dpack_corner_row(ui, loaded.dpack_corner);
            }
            ShapeChoice::HomePlate => self.home_plate_fields(ui),
            _ => {}
        }
    }

    /// The cut and the corner radius of a home plate, clamped as typed.
    fn home_plate_fields(&mut self, ui: &mut egui::Ui) {
        let loaded = self.editors.aperture_state.loaded;
        let label = self.localizer.tr("aperture-cut");
        let (legal, clamped) = legal_cut(
            self.editors.aperture_state.cut_mm,
            self.editors.aperture_width_mm,
            self.editors.aperture_height_mm,
            self.editors.aperture_state.plate,
        );
        if clamped {
            self.editors.aperture_state.cut_mm = legal;
            self.editors.aperture_state.cut_note = Some(self.cut_clamped_note(legal));
        }
        let current = self.editors.aperture_state.cut_mm;
        let mut cut = current;
        // The row takes a typed value before the cut is clamped, so a number
        // beyond the limit reaches `legal_cut` and shows why it moved instead
        // of disappearing inside the widget's range.
        self.length_row(ui, &label, &mut cut, loaded.cut, 0.0);
        if cut != current {
            let (legal, clamped) = legal_cut(
                cut,
                self.editors.aperture_width_mm,
                self.editors.aperture_height_mm,
                self.editors.aperture_state.plate,
            );
            self.editors.aperture_state.cut_mm = legal;
            self.editors.aperture_state.cut_note = clamped.then(|| self.cut_clamped_note(legal));
        }
        if let Some(note) = self.editors.aperture_state.cut_note.clone() {
            self.warn_note(ui, &note);
        }
        // The corner limit is measured from the cut, so the cut is settled first.
        self.corner_row(ui, loaded.corner_radius);
        self.plate_choice(ui);
    }

    /// The D-pack pad corner, clamped to half the shorter side as typed.
    fn dpack_corner_row(&mut self, ui: &mut egui::Ui, loaded: Option<f32>) {
        let width = self.editors.aperture_width_mm;
        let height = self.editors.aperture_height_mm;
        let current = self.editors.aperture_state.dpack_corner_mm;
        let (legal, clamped) = legal_dpack_corner(current, width, height);
        if clamped {
            self.editors.aperture_state.dpack_corner_mm = legal;
            self.editors.aperture_state.dpack_corner_note = Some(self.corner_clamped_note(legal));
        }
        let current = self.editors.aperture_state.dpack_corner_mm;
        let mut corner = current;
        let label = self.localizer.tr("aperture-outer-corner");
        self.length_row(ui, &label, &mut corner, loaded, 0.0);
        if corner != current {
            let (legal, clamped) = legal_dpack_corner(corner, width, height);
            self.editors.aperture_state.dpack_corner_mm = legal;
            self.editors.aperture_state.dpack_corner_note =
                clamped.then(|| self.corner_clamped_note(legal));
        }
        if let Some(note) = self.editors.aperture_state.dpack_corner_note.clone() {
            self.warn_note(ui, &note);
        }
    }

    /// The corner radius, clamped to the rule the model applies.
    fn corner_row(&mut self, ui: &mut egui::Ui, loaded: Option<f32>) {
        let width = self.editors.aperture_width_mm;
        let height = self.editors.aperture_height_mm;
        let current = self.editors.aperture_state.corner_radius_mm;
        let (legal, clamped) = legal_corner(current, width, height);
        if clamped {
            self.editors.aperture_state.corner_radius_mm = legal;
            self.editors.aperture_state.corner_note = Some(self.corner_clamped_note(legal));
        }
        let current = self.editors.aperture_state.corner_radius_mm;
        let mut radius = current;
        let label = self.localizer.tr("aperture-outer-corner");
        self.length_row(ui, &label, &mut radius, loaded, 0.0);
        if radius != current {
            let (legal, clamped) = legal_corner(radius, width, height);
            self.editors.aperture_state.corner_radius_mm = legal;
            self.editors.aperture_state.corner_note =
                clamped.then(|| self.corner_clamped_note(legal));
        }
        if let Some(note) = self.editors.aperture_state.corner_note.clone() {
            self.warn_note(ui, &note);
        }
    }

    /// One clamped-value warning under a rail field.
    fn warn_note(&self, ui: &mut egui::Ui, note: &str) {
        let text = egui::RichText::new(note)
            .size(10.5)
            .color(self.theme.warn());
        ui.label(text);
    }

    /// A corner style's name.
    fn corner_label(&self, corner: etcharion_model::CornerStyle) -> String {
        self.localizer.tr(match corner {
            etcharion_model::CornerStyle::Square => "corner-square",
            etcharion_model::CornerStyle::Round => "corner-round",
            etcharion_model::CornerStyle::Chamfer => "corner-chamfer",
        })
    }

    /// A mirror setting's name.
    fn mirror_label(&self, mirror: etcharion_model::Mirror) -> String {
        self.localizer.tr(match mirror {
            etcharion_model::Mirror::None => "mirror-none",
            etcharion_model::Mirror::X => "mirror-x",
            etcharion_model::Mirror::Y => "mirror-y",
        })
    }

    /// A home-plate variant's name.
    fn plate_label(&self, variant: etcharion_model::HomePlateVariant) -> String {
        use etcharion_model::HomePlateVariant as V;
        self.localizer.tr(match variant {
            V::Plain => "plate-plain",
            V::Inverted => "plate-inverted",
            V::Flat => "plate-flat",
            V::Radius => "plate-radius",
            V::RadiusInverted => "plate-radius-inverted",
        })
    }

    /// Which home plate this is.
    fn plate_choice(&mut self, ui: &mut egui::Ui) {
        let quiet = self.theme.text_tertiary();
        let current = self.editors.aperture_state.plate;
        let mut chosen = current;
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("aperture-variant"))
                        .size(11.0)
                        .color(quiet),
                ),
            );
            egui::ComboBox::from_id_salt("plate-variant")
                .width(120.0)
                .selected_text(self.plate_label(current))
                .show_ui(ui, |ui| {
                    use etcharion_model::HomePlateVariant as V;
                    let all = [V::Plain, V::Inverted, V::Flat, V::Radius, V::RadiusInverted];
                    let labels = all.map(|variant| self.plate_label(variant));
                    for (variant, label) in all.into_iter().zip(labels) {
                        ui.selectable_value(&mut chosen, variant, label);
                    }
                });
        });
        if chosen == current {
            return;
        }
        let (cut, moved) = legal_cut(
            self.editors.aperture_state.cut_mm,
            self.editors.aperture_width_mm,
            self.editors.aperture_height_mm,
            chosen,
        );
        self.editors.aperture_state.plate = chosen;
        self.editors.aperture_state.cut_mm = cut;
        self.editors.aperture_state.cut_note = moved.then(|| self.cut_clamped_note(cut));
        self.clamp_plate_corner();
    }

    /// A custom outline: scale, fit and one row per vertex.
    fn outline_section(&mut self, ui: &mut egui::Ui) {
        self.section_head(ui, &self.localizer.tr("aperture-shape"), 0);
        let quiet = self.theme.text_tertiary();
        ui.horizontal(|ui| {
            ui.add_sized(
                [96.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(self.localizer.tr("aperture-scale"))
                        .size(11.0)
                        .color(quiet),
                ),
            );
            let mut scale = self.editors.aperture_state.outline_scale.max(1.0);
            if ui
                .add(
                    egui::DragValue::new(&mut scale)
                        .speed(1.0)
                        .range(1.0..=1000.0)
                        .suffix(" %"),
                )
                .changed()
            {
                let factor = scale / self.editors.aperture_state.outline_scale.max(1.0);
                self.editors.aperture_state.outline_scale = scale;
                for vertex in &mut self.editors.aperture_state.outline {
                    vertex[0] *= factor;
                    vertex[1] *= factor;
                }
            }
            if ui
                .button(self.localizer.tr("aperture-fit"))
                .on_hover_text(self.localizer.tr("aperture-fit-hint"))
                .clicked()
            {
                self.fit_outline();
            }
        });

        ui.add_space(4.0);
        let mut remove = None;
        egui::ScrollArea::vertical()
            .id_salt("outline-vertices")
            .max_height(170.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("outline-grid")
                    .num_columns(3)
                    .spacing([6.0, 2.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for (index, vertex) in
                            self.editors.aperture_state.outline.iter_mut().enumerate()
                        {
                            ui.add(
                                egui::DragValue::new(&mut vertex[0])
                                    .speed(0.01)
                                    .max_decimals(4),
                            );
                            ui.add(
                                egui::DragValue::new(&mut vertex[1])
                                    .speed(0.01)
                                    .max_decimals(4),
                            );
                            if ui.small_button("×").clicked() {
                                remove = Some(index);
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(index) = remove
            && self.editors.aperture_state.outline.len() > 3
        {
            self.editors.aperture_state.outline.remove(index);
        }
        if ui
            .button(self.localizer.tr("aperture-add-vertex"))
            .clicked()
        {
            let last = self
                .editors
                .aperture_state
                .outline
                .last()
                .copied()
                .unwrap_or([0.0, 0.0]);
            self.editors.aperture_state.outline.push([last[0], last[1]]);
        }
    }

    /// Fits the outline back onto a standard shape: a circle when it is one, a
    /// rectangle otherwise, taken from the outline's own bounding box.
    fn fit_outline(&mut self) {
        let Some(rings) = etcharion_model::ApertureShape::Outline {
            points: self
                .editors
                .aperture_state
                .outline
                .iter()
                .map(|[x, y]| {
                    Point::new(
                        Nm::new((f64::from(*x) * 1e6) as i64),
                        Nm::new((f64::from(*y) * 1e6) as i64),
                    )
                })
                .collect(),
        }
        .outline() else {
            return;
        };
        let mut extent = (0i64, 0i64);
        for ring in &rings {
            for point in ring {
                extent.0 = extent.0.max(point.x.get().abs());
                extent.1 = extent.1.max(point.y.get().abs());
            }
        }
        let width = extent.0 as f32 / 1e6 * 2.0;
        let height = extent.1 as f32 / 1e6 * 2.0;
        if (width - height).abs() <= width.max(height) * 0.05 {
            self.editors.aperture_shape = ShapeChoice::Circle;
            self.editors.aperture_width_mm = width;
        } else {
            self.editors.aperture_shape = ShapeChoice::Rectangle;
            self.editors.aperture_width_mm = width;
            self.editors.aperture_height_mm = height;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::HomePlateVariant as V;

    #[test]
    fn the_cut_limit_follows_the_variant() {
        let limit = |variant| cut_limit_mm(2.0, 1.0, variant);
        assert!((limit(V::Plain) - 2.0).abs() < 1e-6);
        assert!((limit(V::Flat) - 1.0).abs() < 1e-6);
        assert!((limit(V::Inverted) - 1.999_999).abs() < 1e-5);
        assert!((limit(V::Radius) - 2.0).abs() < 1e-6);
        assert!((limit(V::RadiusInverted) - 0.999_999).abs() < 1e-5);
    }

    #[test]
    fn the_clamp_holds_every_variant_over_the_cut_sweep() {
        let variants = [V::Plain, V::Inverted, V::Flat, V::Radius, V::RadiusInverted];
        for (width, height) in [(1.0f32, 1.0f32), (0.85, 0.95)] {
            for variant in variants {
                let limit = cut_limit_mm(width, height, variant);
                for cut in [
                    0.0,
                    0.000_001,
                    width / 4.0,
                    width / 2.0,
                    width - 0.000_001,
                    width,
                ] {
                    let (clamped, moved) = legal_cut(cut, width, height, variant);
                    assert!(
                        (-1e-6..=limit + 1e-5).contains(&clamped),
                        "{variant:?} cut {cut} clamped to {clamped} beyond {limit}"
                    );
                    assert_eq!(
                        moved,
                        (clamped - cut).abs() > 1e-6,
                        "{variant:?} cut {cut} moved flag"
                    );
                    if cut > limit {
                        assert!(
                            (clamped - limit).abs() < 1e-5,
                            "{variant:?} cut {cut} stops at {limit}, not {clamped}"
                        );
                    }
                    let (again, _) = legal_cut(clamped, width, height, variant);
                    assert!(
                        (again - clamped).abs() < 1e-5,
                        "{variant:?} clamped {clamped} moves again to {again}"
                    );
                }
            }
        }
    }

    #[test]
    fn switching_the_variant_keeps_a_legal_cut_and_clamps_an_illegal_one() {
        let (cut, moved) = legal_cut(1.4, 2.0, 1.0, V::Plain);
        assert!(!moved, "a point deeper than half the height is legal");
        assert!((cut - 1.4).abs() < 1e-6);

        let (cut, moved) = legal_cut(1.4, 2.0, 1.0, V::Flat);
        assert!(moved, "the flat stops at the height");
        assert!((cut - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_corner_clamp_stops_at_half_the_shorter_side() {
        // 2.0 wide, 1.0 tall: the field may reach 0.5 whatever the cut is.
        let limit = corner_limit_mm(2.0, 1.0);
        assert!((limit - 0.5).abs() < 1e-6);
        let (radius, moved) = legal_corner(0.9, 2.0, 1.0);
        assert!(moved);
        assert!((radius - 0.5).abs() < 1e-6);
        // A tall plate takes its limit from the width instead.
        let limit = corner_limit_mm(1.0, 2.0);
        assert!((limit - 0.5).abs() < 1e-6);
        // Zero stays zero.
        let (radius, moved) = legal_corner(0.0, 2.0, 1.0);
        assert_eq!(radius, 0.0);
        assert!(!moved);
    }

    #[test]
    fn choosing_a_styled_corner_materialises_the_default_radius() {
        use super::super::aperture_state::default_corner_radius_mm;
        use etcharion_model::{ApertureShape, CornerStyle, Deg};
        // The model's default for a square-cornered rectangle is a sixth of
        // the shorter side; choosing round or chamfer fills that in.
        let default = default_corner_radius_mm(6.0, 3.0);
        assert!((default - 0.5).abs() < 1e-6);
        assert!((resolved_corner_radius_mm(CornerStyle::Round, 0.0, 6.0, 3.0) - 0.5).abs() < 1e-6);
        assert!(
            (resolved_corner_radius_mm(CornerStyle::Chamfer, 0.0, 6.0, 3.0) - 0.5).abs() < 1e-6
        );
        assert_eq!(
            resolved_corner_radius_mm(CornerStyle::Square, 0.0, 6.0, 3.0),
            0.0
        );
        assert_eq!(
            resolved_corner_radius_mm(CornerStyle::Round, 0.25, 6.0, 3.0),
            0.25
        );
        let nm = |mm: f64| Nm::from_mm(mm);
        let implicit = ApertureShape::Rectangle {
            width: nm(6.0),
            height: nm(3.0),
            rotation: Deg::ZERO,
            corner: CornerStyle::Round,
            mirror: etcharion_model::Mirror::None,
            corner_size: Nm::ZERO,
        };
        let explicit = ApertureShape::Rectangle {
            width: nm(6.0),
            height: nm(3.0),
            rotation: Deg::ZERO,
            corner: CornerStyle::Round,
            mirror: etcharion_model::Mirror::None,
            corner_size: nm(0.5),
        };
        assert_eq!(implicit.outline(), explicit.outline());
    }

    #[test]
    fn the_dpack_corner_stops_at_half_the_pad() {
        // A pad is not a plate: 0.5 × 0.4 mm takes a corner up to 0.2 mm.
        let limit = dpack_corner_limit_mm(0.5, 0.4);
        assert!((limit - 0.2).abs() < 1e-6);
        let (corner, moved) = legal_dpack_corner(0.3, 0.5, 0.4);
        assert!(moved);
        assert!((corner - 0.2).abs() < 1e-6);
        // A square pad takes half its side.
        assert!((dpack_corner_limit_mm(0.4, 0.4) - 0.2).abs() < 1e-6);
        // A pad with no room stays sharp.
        assert_eq!(dpack_corner_limit_mm(0.0, 0.4), 0.0);
        let (corner, moved) = legal_dpack_corner(0.1, 0.0, 0.4);
        assert_eq!(corner, 0.0);
        assert!(moved);
        let (corner, moved) = legal_dpack_corner(0.0, 0.5, 0.4);
        assert_eq!(corner, 0.0);
        assert!(!moved);
    }
}
