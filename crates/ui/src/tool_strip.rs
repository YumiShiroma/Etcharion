//! The tool-options strip under the ribbon.
//!
//! A setting is not a command. The width, the aperture that width comes from
//! and the polygon flow are chosen here while a draw or measure tool is armed;
//! the Tools menu lists only what can be started. The strip owns a band of its
//! own - `Layout::strip_band` adds it to the stage the same way the ribbon's is
//! added - so the canvas is fitted to one rectangle whether or not a tool is
//! armed, and arming one does not resize the board.
//!
//! Per-tool values live in the layout: the width each tool last used, the
//! aperture it took that width from, the polygon flow, the two preset widths
//! and the flash tool's new-aperture draft. The next session opens with the
//! same strip.

use crate::polygon::PolygonMode;
use crate::round::RoundKind;
use crate::*;
use etcharion_model::{Aperture, ApertureShape, CornerStyle, Deg, Layer, Mirror, Nm};
use serde::{Deserialize, Serialize};

/// Narrowest and widest line the strip allows, in millimetres.
const WIDTH_MIN_MM: f32 = 0.05;
const WIDTH_MAX_MM: f32 = 5.0;
/// Narrowest and widest flash aperture the strip builds, in millimetres.
const SIZE_MIN_MM: f32 = 0.05;
const SIZE_MAX_MM: f32 = 20.0;

/// Which tool's options the strip shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StripTool {
    /// The measure tool: a name and nothing to set.
    Measure,
    /// Draw trace.
    Trace,
    /// Add polygon, in its chosen flow.
    Polygon(PolygonMode),
    /// Add circle.
    Circle,
    /// Add ellipse.
    Ellipse,
    /// Add arc.
    Arc,
    /// Add flash: the aperture the next click places, or a new one.
    Flash,
}

impl StripTool {
    /// The stable name the layout stores this tool's values under.
    ///
    /// The polygon flow is a value, not a second tool: both modes share one
    /// width and one aperture.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Measure => "measure",
            Self::Trace => "trace",
            Self::Polygon(_) => "polygon",
            Self::Circle => "circle",
            Self::Ellipse => "ellipse",
            Self::Arc => "arc",
            Self::Flash => "flash",
        }
    }

    /// The localisation key of the tool's name.
    pub(crate) const fn label_key(self) -> &'static str {
        match self {
            Self::Measure => "panel-measure",
            Self::Trace => "action-draw-trace",
            Self::Polygon(_) => "action-add-polygon",
            Self::Circle => "action-add-circle",
            Self::Ellipse => "action-add-ellipse",
            Self::Arc => "action-add-arc",
            Self::Flash => "action-add-flash",
        }
    }

    /// Whether the tool draws a line and therefore has a width.
    pub(crate) const fn has_width(self) -> bool {
        !matches!(self, Self::Measure | Self::Flash)
    }

    /// The round tool a kind stands for.
    pub(crate) const fn from_round(kind: RoundKind) -> Self {
        match kind {
            RoundKind::Circle => Self::Circle,
            RoundKind::Ellipse => Self::Ellipse,
            RoundKind::Arc => Self::Arc,
        }
    }
}

/// Which tool's options belong in the strip, or none.
///
/// One tool is armed at a time: whichever it is, its options replace the band,
/// and no tool at all leaves the band unallocated. This is the whole visibility
/// rule, kept apart from the shell so it can be read and tested as a table.
pub(crate) fn strip_for(
    measure: bool,
    trace: bool,
    polygon: Option<PolygonMode>,
    round: Option<RoundKind>,
    flash: bool,
) -> Option<StripTool> {
    if let Some(kind) = round {
        return Some(StripTool::from_round(kind));
    }
    if let Some(mode) = polygon {
        return Some(StripTool::Polygon(mode));
    }
    if trace {
        return Some(StripTool::Trace);
    }
    if flash {
        return Some(StripTool::Flash);
    }
    measure.then_some(StripTool::Measure)
}

/// The shape a line is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrawShape {
    /// A round line, the default for a chosen width.
    Round,
    /// A rectangular cross-section.
    Rectangular,
    /// A stadium-shaped cross-section.
    Obround,
    /// A regular polygon or a pad grid.
    Polygon,
    /// An outline, a macro or a definition this build does not reduce.
    Other,
}

impl DrawShape {
    /// The family an aperture shape draws as.
    pub(crate) fn of(shape: &ApertureShape) -> Self {
        match shape {
            ApertureShape::Circle { .. } => Self::Round,
            ApertureShape::Rectangle { .. }
            | ApertureShape::RoundedRectangle { .. }
            | ApertureShape::HomePlate { .. } => Self::Rectangular,
            ApertureShape::Obround { .. } => Self::Obround,
            ApertureShape::Polygon { .. }
            | ApertureShape::Donut { .. }
            | ApertureShape::Thermal { .. }
            | ApertureShape::DPack { .. } => Self::Polygon,
            ApertureShape::Outline { .. }
            | ApertureShape::Macro { .. }
            | ApertureShape::Unsupported => Self::Other,
        }
    }

    /// The localisation key of the shape's name.
    pub(crate) const fn label_key(self) -> &'static str {
        match self {
            Self::Round => "strip-shape-round",
            Self::Rectangular => "strip-shape-rect",
            Self::Obround => "strip-shape-obround",
            Self::Polygon => "strip-shape-polygon",
            Self::Other => "strip-shape-other",
        }
    }
}

/// One aperture of the armed layer, as the picker lists it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ApertureChoice {
    /// D-code.
    pub(crate) code: u32,
    /// The shape the aperture draws.
    pub(crate) shape: DrawShape,
    /// Full width, millimetres.
    pub(crate) width_mm: f32,
    /// Full height, millimetres.
    pub(crate) height_mm: f32,
    /// The line width this aperture implies.
    pub(crate) line_width_mm: f32,
}

impl ApertureChoice {
    /// Reads one aperture into a row of the picker.
    pub(crate) fn of(aperture: &Aperture) -> Self {
        let (width_mm, height_mm) = size_mm(&aperture.shape);
        Self {
            code: aperture.code,
            shape: DrawShape::of(&aperture.shape),
            width_mm,
            height_mm,
            line_width_mm: line_width_mm(&aperture.shape),
        }
    }

    /// The size as the picker prints it, in the unit the user reads.
    pub(crate) fn size_text(&self, units_mil: bool) -> String {
        let scale = crate::unit_scale(units_mil) as f32;
        let unit = if units_mil { "mil" } else { "mm" };
        let width = self.width_mm * scale;
        let height = self.height_mm * scale;
        if self.width_mm <= 0.0 || self.height_mm <= 0.0 {
            format!("D{}", self.code)
        } else if (self.width_mm - self.height_mm).abs() < 0.000_5 {
            format!("D{} · {width:.2} {unit}", self.code)
        } else {
            format!("D{} · {width:.2} × {height:.2} {unit}", self.code)
        }
    }
}

/// The apertures a layer already owns that a line can reuse.
///
/// An aperture without a usable size - an unsupported definition or a macro
/// this build cannot reduce - has no width to copy, so it is left out rather
/// than offered as a row that would set nothing.
pub(crate) fn aperture_choices(layer: &Layer) -> Vec<ApertureChoice> {
    layer
        .apertures
        .values()
        .map(ApertureChoice::of)
        .filter(|choice| choice.line_width_mm > 0.0)
        .collect()
}

/// The shape a new flash aperture is built with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FlashShape {
    /// A circle from one diameter.
    #[default]
    Circle,
    /// A rectangle from width and height.
    Rectangle,
    /// A stadium from width and height.
    Obround,
    /// A regular polygon from one diameter.
    Polygon,
}

impl FlashShape {
    /// Every shape the strip offers, in the order the chips stand.
    pub(crate) const ALL: [Self; 4] = [Self::Circle, Self::Rectangle, Self::Obround, Self::Polygon];

    /// The localisation key of the shape's name.
    pub(crate) const fn label_key(self) -> &'static str {
        match self {
            Self::Circle => "strip-flash-circle",
            Self::Rectangle => "strip-flash-rectangle",
            Self::Obround => "strip-flash-obround",
            Self::Polygon => "strip-flash-polygon",
        }
    }

    /// Whether the shape reads two sizes rather than one diameter.
    pub(crate) const fn needs_height(self) -> bool {
        matches!(self, Self::Rectangle | Self::Obround)
    }
}

/// The new-aperture fields the flash strip keeps between sessions.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct FlashDraft {
    /// Shape the aperture is built with.
    pub(crate) shape: FlashShape,
    /// Full width, or the diameter of a circle or polygon, in millimetres.
    pub(crate) width_mm: f32,
    /// Full height of a rectangle or obround, in millimetres.
    pub(crate) height_mm: f32,
}

impl Default for FlashDraft {
    fn default() -> Self {
        Self {
            shape: FlashShape::Circle,
            width_mm: 1.5,
            height_mm: 1.0,
        }
    }
}

impl FlashDraft {
    /// The model shape this draft describes, clamped to a usable size.
    pub(crate) fn aperture_shape(self) -> ApertureShape {
        let width = size_nm(self.width_mm);
        let height = size_nm(self.height_mm);
        match self.shape {
            FlashShape::Circle => ApertureShape::Circle { diameter: width },
            FlashShape::Rectangle => ApertureShape::Rectangle {
                width,
                height,
                rotation: Deg::ZERO,
                corner: CornerStyle::Square,
                mirror: Mirror::None,
                corner_size: Nm::ZERO,
            },
            FlashShape::Obround => ApertureShape::Obround {
                width,
                height,
                rotation: Deg::ZERO,
            },
            FlashShape::Polygon => ApertureShape::Polygon {
                diameter: width,
                vertices: 8,
                rotation: Deg::ZERO,
            },
        }
    }

    /// Allocates the aperture on a layer through the model's own counter.
    pub(crate) fn alloc(self, layer: &mut Layer) -> u32 {
        layer.alloc_aperture(self.aperture_shape())
    }
}

/// A size as nanometres, with a zero or a non-finite field made usable.
fn size_nm(value: f32) -> Nm {
    let value = if value.is_finite() {
        value
    } else {
        SIZE_MIN_MM
    };
    Nm::from_mm(f64::from(value.clamp(SIZE_MIN_MM, SIZE_MAX_MM)))
}

/// An aperture shape's full width and height in millimetres.
fn size_mm(shape: &ApertureShape) -> (f32, f32) {
    let mm = |value: Nm| value.to_mm() as f32;
    match shape {
        ApertureShape::Circle { diameter } | ApertureShape::Polygon { diameter, .. } => {
            (mm(*diameter), mm(*diameter))
        }
        ApertureShape::Rectangle { width, height, .. }
        | ApertureShape::RoundedRectangle { width, height, .. }
        | ApertureShape::Obround { width, height, .. }
        | ApertureShape::HomePlate { width, height, .. } => (mm(*width), mm(*height)),
        ApertureShape::Donut { width, height, .. } => (mm(*width), mm(*height)),
        ApertureShape::Thermal { outer, .. } => (mm(*outer), mm(*outer)),
        ApertureShape::DPack { width, height, .. } => (mm(*width), mm(*height)),
        ApertureShape::Outline { .. }
        | ApertureShape::Macro { .. }
        | ApertureShape::Unsupported => (0.0, 0.0),
    }
}

/// The line width an aperture shape implies.
///
/// A circle draws at its diameter and a rectangle at its diagonal, the model's
/// own rule; a shape the model gives no stroke width for falls back to its
/// shorter side, so a pad still offers a number a line can use.
fn line_width_mm(shape: &ApertureShape) -> f32 {
    let stroke = shape.stroke_width().to_mm() as f32;
    if stroke > 0.0 {
        return stroke;
    }
    let (width, height) = size_mm(shape);
    if width > 0.0 && height > 0.0 {
        width.min(height)
    } else {
        0.0
    }
}

/// The row a pick in the aperture menu asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum AperturePick {
    /// A code the layer already owns.
    Choose(ApertureChoice),
    /// The free row: no D-code, so the tool's own width or a new aperture.
    Free,
}

impl Shell {
    /// The armed tool whose options the strip shows.
    pub(crate) fn armed_strip_tool(&self) -> Option<StripTool> {
        strip_for(
            self.tool_mode == ToolMode::Measure,
            self.trace_armed(),
            self.polygon_armed().then_some(self.ui.polygon.mode),
            self.round_armed().then_some(self.ui.round.kind),
            self.ui.flash.armed(),
        )
    }

    /// Whether the strip takes a band under the ribbon this frame.
    pub(crate) fn strip_visible(&self) -> bool {
        self.armed_strip_tool().is_some()
    }

    /// The layer the armed tool writes to, when it has one.
    fn strip_layer(&self, tool: StripTool) -> Option<usize> {
        let layer = match tool {
            StripTool::Measure => None,
            StripTool::Trace => self.ui.trace.layer,
            StripTool::Polygon(_) => self.ui.polygon.layer,
            StripTool::Circle | StripTool::Ellipse | StripTool::Arc => self.ui.round.layer,
            StripTool::Flash => self.ui.flash.layer,
        };
        layer.filter(|index| *index < self.board.layers.len())
    }

    /// The width of one draw tool, in millimetres.
    pub(crate) fn tool_width_mm(&self, tool: StripTool) -> f32 {
        match tool {
            StripTool::Measure | StripTool::Flash => 0.0,
            StripTool::Trace => self.ui.trace.width_mm,
            StripTool::Polygon(_) => self.ui.polygon.width_mm,
            StripTool::Circle | StripTool::Ellipse | StripTool::Arc => self.ui.round.width_mm,
        }
    }

    /// Sets one draw tool's width and remembers it for the next session.
    pub(crate) fn set_tool_width_mm(&mut self, tool: StripTool, mm: f32) {
        let mm = mm.clamp(WIDTH_MIN_MM, WIDTH_MAX_MM);
        match tool {
            StripTool::Measure | StripTool::Flash => return,
            StripTool::Trace => self.ui.trace.width_mm = mm,
            StripTool::Polygon(_) => self.ui.polygon.width_mm = mm,
            StripTool::Circle | StripTool::Ellipse | StripTool::Arc => {
                self.ui.round.width_mm = mm;
            }
        }
        self.layout.tool_widths.insert(tool.key().to_owned(), mm);
    }

    /// The aperture the tool's width comes from, if it took one.
    fn chosen_aperture(&self, tool: StripTool) -> Option<u32> {
        if tool == StripTool::Flash {
            return self.ui.flash.code;
        }
        self.layout.tool_apertures.get(tool.key()).copied()
    }

    /// The shape the armed tool would draw with.
    fn tool_shape(&self, tool: StripTool) -> DrawShape {
        let Some(code) = self.chosen_aperture(tool) else {
            return DrawShape::Round;
        };
        self.strip_layer(tool)
            .and_then(|index| self.board.layers.get(index))
            .and_then(|layer| layer.apertures.get(&code))
            .map_or(DrawShape::Round, |aperture| DrawShape::of(&aperture.shape))
    }

    /// Takes an aperture's width and shape for a tool.
    ///
    /// The chosen D-code is remembered per tool, so the next trace reuses the
    /// same pad aperture. A shape this build cannot size is refused instead of
    /// setting a zero width.
    pub(crate) fn choose_aperture(&mut self, tool: StripTool, choice: ApertureChoice) {
        if choice.line_width_mm <= 0.0 {
            return;
        }
        if tool == StripTool::Flash {
            self.choose_flash_code(choice.code);
            return;
        }
        self.layout
            .tool_apertures
            .insert(tool.key().to_owned(), choice.code);
        match tool {
            StripTool::Measure | StripTool::Flash => return,
            StripTool::Trace => self.ui.trace.aperture = Some(choice.code),
            StripTool::Polygon(_) => self.ui.polygon.aperture = Some(choice.code),
            StripTool::Circle | StripTool::Ellipse | StripTool::Arc => {
                self.ui.round.aperture = Some(choice.code);
            }
        }
        self.set_tool_width_mm(tool, choice.line_width_mm);
        self.remember_width(choice.line_width_mm);
    }

    /// Drops the chosen aperture: the tool draws at its own width again, and a
    /// flash falls back to a new aperture.
    fn strip_clear_aperture(&mut self, tool: StripTool) {
        self.layout.tool_apertures.remove(tool.key());
        match tool {
            StripTool::Measure => {}
            StripTool::Flash => {
                self.ui.flash.code = None;
                self.ui.flash.preview = None;
                self.layout.flash_code = None;
                self.saved = Some(self.localizer.tr("flash-choose-code"));
                self.refresh_overlay();
            }
            StripTool::Trace => self.ui.trace.aperture = None,
            StripTool::Polygon(_) => self.ui.polygon.aperture = None,
            StripTool::Circle | StripTool::Ellipse | StripTool::Arc => {
                self.ui.round.aperture = None;
            }
        }
    }

    /// Puts a width at the front of the two presets.
    fn remember_width(&mut self, mm: f32) {
        let rounded = (mm * 1000.0).round() / 1000.0;
        let previous = self.layout.width_presets;
        let mut list = vec![rounded];
        for preset in previous {
            if list.iter().all(|held| (held - preset).abs() > 0.000_5) {
                list.push(preset);
            }
        }
        self.layout.width_presets = [list[0], list.get(1).copied().unwrap_or(previous[1])];
    }

    /// Loads the values the layout remembers into the tool state.
    pub(crate) fn adopt_tool_defaults(&mut self) {
        self.ui.polygon.mode = self.layout.polygon_mode;
        let trace = self.layout.tool_widths.get(StripTool::Trace.key()).copied();
        self.ui.trace.width_mm = crate::draw::width_mm(trace, self.ui.trace.width_mm);
        let polygon = self
            .layout
            .tool_widths
            .get(StripTool::Polygon(PolygonMode::Basic).key())
            .copied();
        self.ui.polygon.width_mm = crate::draw::width_mm(polygon, self.ui.polygon.width_mm);
        let round = StripTool::from_round(self.ui.round.kind);
        let round = self.layout.tool_widths.get(round.key()).copied();
        self.ui.round.width_mm = crate::draw::width_mm(round, self.ui.round.width_mm);
        self.ui.trace.aperture = self
            .layout
            .tool_apertures
            .get(StripTool::Trace.key())
            .copied();
    }

    /// The strip's row: the tool's name and the settings it owns.
    pub(crate) fn tool_strip(&mut self, ui: &mut egui::Ui) {
        let Some(tool) = self.armed_strip_tool() else {
            return;
        };
        let theme = self.theme;
        let name = self.localizer.tr(tool.label_key());
        ui.horizontal_centered(|ui| {
            ui.label(
                egui::RichText::new(name)
                    .size(11.5)
                    .strong()
                    .color(theme.text_secondary()),
            );
            ui.separator();
            if tool == StripTool::Flash {
                self.stabilize_flash_code();
                self.strip_flash(ui);
            } else if tool.has_width() {
                self.strip_aperture(ui, tool);
                self.strip_width(ui, tool);
            }
            if let StripTool::Polygon(mode) = tool {
                self.strip_polygon(ui, mode);
            }
            if tool == StripTool::Arc {
                ui.label(
                    egui::RichText::new(self.localizer.tr("strip-arc-three-point"))
                        .size(10.5)
                        .color(theme.text_tertiary()),
                );
            }
        });
    }

    /// The flash strip: the pad's code, then a new aperture in place.
    fn strip_flash(&mut self, ui: &mut egui::Ui) {
        if let Some(pick) = self.aperture_menu(ui, StripTool::Flash) {
            match pick {
                AperturePick::Choose(choice) => self.choose_aperture(StripTool::Flash, choice),
                AperturePick::Free => self.strip_clear_aperture(StripTool::Flash),
            }
        }
        self.strip_flash_draft(ui);
    }

    /// Drops a remembered code the armed layer no longer owns.
    ///
    /// A layer switch can leave the flash tool holding a D-code that the new
    /// layer never defined; trusting it would make the next click fail, so the
    /// choice falls back to a new aperture and the status line says why.
    fn stabilize_flash_code(&mut self) {
        let Some(index) = self.ui.flash.layer else {
            return;
        };
        let Some(code) = self.ui.flash.code else {
            return;
        };
        let holds = self
            .board
            .layers
            .get(index)
            .is_some_and(|layer| layer.apertures.contains_key(&code));
        if holds {
            return;
        }
        self.ui.flash.code = None;
        self.ui.flash.preview = None;
        self.layout.flash_code = None;
        self.saved = Some(self.localizer.tr("strip-flash-fallback"));
        self.refresh_overlay();
    }

    /// The shape chips, the size fields and the "Add to layer" action.
    fn strip_flash_draft(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme;
        let scale = crate::unit_scale(self.units_mil) as f32;
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(self.localizer.tr("strip-flash-shape"))
                .size(10.0)
                .color(theme.text_tertiary()),
        );
        for shape in FlashShape::ALL {
            let label = self.localizer.tr(shape.label_key());
            if crate::widgets::toggle_chip(ui, theme, self.layout.flash_draft.shape == shape, label)
                .clicked()
            {
                self.layout.flash_draft.shape = shape;
            }
        }
        let mut width = self.layout.flash_draft.width_mm * scale;
        if self.size_field(
            ui,
            if self.layout.flash_draft.shape.needs_height() {
                "strip-flash-width"
            } else {
                "strip-flash-size"
            },
            &mut width,
        ) {
            self.layout.flash_draft.width_mm = width / scale;
        }
        if self.layout.flash_draft.shape.needs_height() {
            let mut height = self.layout.flash_draft.height_mm * scale;
            if self.size_field(ui, "strip-flash-height", &mut height) {
                self.layout.flash_draft.height_mm = height / scale;
            }
        }
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new(self.localizer.tr("strip-flash-add")).size(9.5),
                )
                .min_size(egui::vec2(0.0, 19.0)),
            )
            .clicked()
        {
            self.add_flash_aperture();
        }
    }

    /// One labelled size field; true when the value moved.
    fn size_field(&self, ui: &mut egui::Ui, label_key: &str, value: &mut f32) -> bool {
        let scale = crate::unit_scale(self.units_mil) as f32;
        let unit = if self.units_mil { "mil" } else { "mm" };
        let decimals = if self.units_mil { 3 } else { 2 };
        ui.label(
            egui::RichText::new(self.localizer.tr(label_key))
                .size(10.0)
                .color(self.theme.text_tertiary()),
        );
        ui.add(
            egui::DragValue::new(value)
                .speed(if self.units_mil { 0.01 } else { 0.005 })
                .range(SIZE_MIN_MM * scale..=SIZE_MAX_MM * scale)
                .max_decimals(decimals)
                .suffix(format!(" {unit}")),
        )
        .changed()
    }

    /// The aperture picker: the codes the armed layer already owns.
    fn strip_aperture(&mut self, ui: &mut egui::Ui, tool: StripTool) {
        if let Some(pick) = self.aperture_menu(ui, tool) {
            match pick {
                AperturePick::Choose(choice) => self.choose_aperture(tool, choice),
                AperturePick::Free => self.strip_clear_aperture(tool),
            }
        }
        ui.add_space(6.0);
    }

    /// Draws the picker and reports the row the user clicked.
    fn aperture_menu(&self, ui: &mut egui::Ui, tool: StripTool) -> Option<AperturePick> {
        let index = self.strip_layer(tool)?;
        let theme = self.theme;
        let choices = aperture_choices(&self.board.layers[index]);
        let selected = self
            .chosen_aperture(tool)
            .filter(|code| choices.iter().any(|choice| choice.code == *code));
        let free_key = if tool == StripTool::Flash {
            "strip-flash-new"
        } else {
            "strip-aperture-free"
        };
        let free = self.localizer.tr(free_key);
        let label = choices
            .iter()
            .find(|choice| Some(choice.code) == selected)
            .map_or(free.clone(), |choice| choice.size_text(self.units_mil));
        ui.label(
            egui::RichText::new(self.localizer.tr("strip-aperture"))
                .size(10.0)
                .color(theme.text_tertiary()),
        );
        let mut picked = None;
        egui::ComboBox::from_id_salt(("strip-aperture", tool.key()))
            .selected_text(label)
            .width(150.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(selected.is_none(), free).clicked() {
                    picked = Some(AperturePick::Free);
                }
                for choice in &choices {
                    let on = Some(choice.code) == selected;
                    let row = ui
                        .horizontal(|ui| {
                            glyph(ui, choice.shape, theme, 12.0);
                            ui.selectable_label(on, choice.size_text(self.units_mil))
                        })
                        .inner;
                    if row.clicked() {
                        picked = Some(AperturePick::Choose(*choice));
                    }
                }
            });
        picked
    }

    /// The width field, its shape and the two recent widths.
    fn strip_width(&mut self, ui: &mut egui::Ui, tool: StripTool) {
        let theme = self.theme;
        let scale = crate::unit_scale(self.units_mil) as f32;
        let unit = if self.units_mil { "mil" } else { "mm" };
        let decimals = if self.units_mil { 3 } else { 2 };
        ui.label(
            egui::RichText::new(self.localizer.tr("strip-width"))
                .size(10.0)
                .color(theme.text_tertiary()),
        );
        let mut shown = self.tool_width_mm(tool) * scale;
        let response = ui.add(
            egui::DragValue::new(&mut shown)
                .speed(if self.units_mil { 0.01 } else { 0.005 })
                .range(WIDTH_MIN_MM * scale..=WIDTH_MAX_MM * scale)
                .max_decimals(decimals)
                .suffix(format!(" {unit}")),
        );
        if response.changed() {
            let mm = shown / scale;
            self.set_tool_width_mm(tool, mm);
            self.remember_width(mm);
        }
        let shape = self.tool_shape(tool);
        glyph(ui, shape, theme, 12.0);
        ui.label(
            egui::RichText::new(self.localizer.tr(shape.label_key()))
                .size(10.0)
                .color(theme.text_tertiary()),
        );
        for preset in self.layout.width_presets {
            let text = format!("{:.2}", preset * scale);
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(text).size(9.5).monospace())
                        .min_size(egui::vec2(0.0, 19.0)),
                )
                .clicked()
            {
                self.set_tool_width_mm(tool, preset);
            }
        }
    }

    /// The polygon flow and how many segments its ring holds.
    fn strip_polygon(&mut self, ui: &mut egui::Ui, mode: PolygonMode) {
        let theme = self.theme;
        ui.add_space(6.0);
        for choice in [PolygonMode::Basic, PolygonMode::Contour] {
            let label = self.localizer.tr(choice.chip_key());
            if crate::widgets::toggle_chip(ui, theme, mode == choice, label).clicked() {
                self.ui.polygon.mode = choice;
                self.layout.polygon_mode = choice;
                self.saved = Some(self.polygon_status());
            }
        }
        let segments = self.ui.polygon.points.len();
        ui.label(
            egui::RichText::new(format!(
                "{}: {segments}",
                self.localizer.tr("strip-segments")
            ))
            .size(10.0)
            .color(theme.text_tertiary()),
        );
    }
}

/// A small drawing of the shape a line would take.
fn glyph(ui: &mut egui::Ui, shape: DrawShape, theme: Theme, side: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    let painter = ui.painter();
    let colour = theme.text_secondary();
    let inner = rect.shrink(side * 0.12);
    match shape {
        DrawShape::Round => {
            painter.circle_filled(inner.center(), inner.width() * 0.5, colour);
        }
        DrawShape::Rectangular => {
            painter.rect_filled(inner, egui::CornerRadius::ZERO, colour);
        }
        DrawShape::Obround => {
            painter.rect_filled(inner, egui::CornerRadius::same(4), colour);
        }
        DrawShape::Polygon => {
            let centre = inner.center();
            let radius = inner.width() * 0.5;
            let points = (0..6)
                .map(|step| {
                    let angle = std::f32::consts::TAU * step as f32 / 6.0;
                    centre + egui::vec2(angle.cos(), angle.sin()) * radius
                })
                .collect();
            painter.add(egui::Shape::convex_polygon(
                points,
                colour,
                egui::Stroke::NONE,
            ));
        }
        DrawShape::Other => {
            painter.circle_stroke(
                inner.center(),
                inner.width() * 0.5,
                egui::Stroke::new(1.2, colour),
            );
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{ApertureShape, Deg, Nm};

    #[test]
    fn the_strip_appears_only_for_the_armed_tool() {
        assert_eq!(strip_for(false, false, None, None, false), None);
        assert_eq!(
            strip_for(true, false, None, None, false),
            Some(StripTool::Measure)
        );
        assert_eq!(
            strip_for(false, true, None, None, false),
            Some(StripTool::Trace)
        );
        assert_eq!(
            strip_for(false, false, None, None, true),
            Some(StripTool::Flash)
        );
        assert_eq!(
            strip_for(false, false, Some(PolygonMode::Contour), None, false),
            Some(StripTool::Polygon(PolygonMode::Contour))
        );
        for kind in [RoundKind::Circle, RoundKind::Ellipse, RoundKind::Arc] {
            assert_eq!(
                strip_for(false, false, None, Some(kind), false),
                Some(StripTool::from_round(kind))
            );
        }
    }

    #[test]
    fn the_polygon_flow_shares_one_width_and_aperture() {
        let basic = StripTool::Polygon(PolygonMode::Basic);
        let contour = StripTool::Polygon(PolygonMode::Contour);
        assert_eq!(basic.key(), contour.key());
        assert_ne!(basic, contour);
    }

    #[test]
    fn a_chosen_aperture_sets_the_width_and_the_shape() {
        let round = Aperture {
            code: 12,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        };
        let choice = ApertureChoice::of(&round);
        assert_eq!(choice.code, 12);
        assert_eq!(choice.shape, DrawShape::Round);
        assert!((choice.line_width_mm - 0.5).abs() < 1e-6);

        let plate = Aperture {
            code: 13,
            shape: ApertureShape::Rectangle {
                width: Nm::new(1_600_000),
                height: Nm::new(800_000),
                rotation: Deg::ZERO,
                corner: etcharion_model::CornerStyle::Square,
                mirror: etcharion_model::Mirror::default(),
                corner_size: Nm::ZERO,
            },
        };
        let choice = ApertureChoice::of(&plate);
        assert_eq!(choice.shape, DrawShape::Rectangular);
        assert!((choice.line_width_mm - plate.shape.stroke_width().to_mm() as f32).abs() < 1e-5);
    }

    #[test]
    fn an_aperture_without_a_size_is_not_offered() {
        let mut layer = Layer::default();
        layer.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Unsupported,
            },
        );
        assert!(aperture_choices(&layer).is_empty());
    }

    #[test]
    fn the_picker_prints_one_size_for_a_round_aperture() {
        let choice = ApertureChoice::of(&Aperture {
            code: 10,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        });
        assert_eq!(choice.size_text(false), "D10 · 0.50 mm");
    }

    #[test]
    fn the_flash_draft_builds_each_offered_shape() {
        let circle = FlashDraft {
            shape: FlashShape::Circle,
            width_mm: 1.5,
            height_mm: 0.8,
        };
        assert!(matches!(
            circle.aperture_shape(),
            ApertureShape::Circle { diameter } if diameter == Nm::new(1_500_000)
        ));
        let plate = FlashDraft {
            shape: FlashShape::Rectangle,
            width_mm: 1.6,
            height_mm: 0.8,
        };
        assert!(matches!(
            plate.aperture_shape(),
            ApertureShape::Rectangle { width, height, .. }
                if width == Nm::new(1_600_000) && height == Nm::new(800_000)
        ));
        let stadium = FlashDraft {
            shape: FlashShape::Obround,
            ..circle
        };
        assert!(matches!(
            stadium.aperture_shape(),
            ApertureShape::Obround { width, .. } if width == Nm::new(1_500_000)
        ));
        let polygon = FlashDraft {
            shape: FlashShape::Polygon,
            ..circle
        };
        assert!(matches!(
            polygon.aperture_shape(),
            ApertureShape::Polygon { vertices: 8, .. }
        ));
    }

    #[test]
    fn a_zero_draft_size_is_made_usable_before_it_reaches_the_layer() {
        let draft = FlashDraft {
            width_mm: 0.0,
            height_mm: f32::NAN,
            ..FlashDraft::default()
        };
        let shape = draft.aperture_shape();
        assert_eq!(shape.stroke_width(), Nm::new(50_000));
    }
}
