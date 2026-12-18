//! One type scale for every Help page, and the two languages a label crosses.
//!
//! `help_page` used to pass a size to every call and each call added its own
//! spacing, so a long paragraph could breathe more than a short one and two
//! pages never quite matched. The page now has one role per kind of block — a
//! size, a line height and a family each, fixed here. One gap follows every
//! block and one gap opens a section, so the vertical rhythm is a constant
//! rather than a consequence of how much text a page happens to hold.
//!
//! The prose follows the guide's own reading language. A span between backticks
//! is an interface label — a command, a menu path, a field or a key — and the
//! operator sees it in the program's language, so it is resolved back to its
//! key and printed through the interface localiser.

use crate::*;

/// The widest a block may run, in points, on every page.
///
/// A narrow window uses what it has; a wide one stops here, so a page never
/// reads as a different column from its neighbour.
pub(crate) const MEASURE: f32 = 532.0;

/// The one gap above a section heading.
pub(crate) const SECTION_GAP: f32 = 20.0;

/// The one indent a numbered step starts its text at, in points.
pub(crate) const STEP_INDENT: f32 = 17.0;

/// One role in the page: everything a block needs to be laid out.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Role {
    /// Font size in points.
    pub(crate) size: f32,
    /// Distance between two baselines, in points.
    pub(crate) line_height: f32,
    /// Proportional for prose, monospace for a number or a label.
    pub(crate) family: egui::FontFamily,
}

impl Role {
    const fn new(size: f32, line_height: f32) -> Self {
        Self {
            size,
            line_height,
            family: egui::FontFamily::Proportional,
        }
    }

    const fn mono(size: f32, line_height: f32) -> Self {
        Self {
            size,
            line_height,
            family: egui::FontFamily::Monospace,
        }
    }

    /// The format one span of this role is painted with.
    pub(crate) fn format(&self, color: egui::Color32) -> egui::TextFormat {
        egui::TextFormat {
            font_id: egui::FontId::new(self.size, self.family.clone()),
            line_height: Some(self.line_height),
            color,
            ..egui::TextFormat::default()
        }
    }

    /// The inline label's role: the body's size less half a point.
    fn code(&self) -> Self {
        Self {
            size: self.size - 0.5,
            ..self.clone()
        }
    }

    /// The same role set in monospace, for a number.
    fn monospace(&self) -> Self {
        Self {
            family: egui::FontFamily::Monospace,
            ..self.clone()
        }
    }
}

/// The page title.
pub(crate) const TITLE: Role = Role::new(27.0, 33.0);
/// A section heading.
pub(crate) const HEADING: Role = Role::new(16.5, 22.0);
/// A body paragraph.
pub(crate) const BODY: Role = Role::new(13.5, 22.0);
/// A numbered step's text; the same role as the body it continues.
pub(crate) const STEP: Role = BODY;
/// The number in front of a step.
pub(crate) const STEP_NUMBER: Role = Role::mono(11.0, 22.0);
/// The "How to know it worked" caption.
pub(crate) const CHECK_LABEL: Role = Role::new(9.5, 14.0);
/// The line under that caption.
pub(crate) const CHECK: Role = Role::new(12.0, 18.0);
/// A term in the glossary.
pub(crate) const TERM: Role = Role::new(11.5, 16.0);
/// What the term means.
pub(crate) const MEANING: Role = Role::new(11.5, 16.0);
/// The numbered caption under a clip.
pub(crate) const CAPTION: Role = Role::new(10.0, 15.0);

/// One inline code chip, kept inside its row and clipped to the text block.
fn paint_chip(
    painter: &egui::Painter,
    clip: egui::Rect,
    left: f32,
    right: f32,
    top: f32,
    height: f32,
    color: egui::Color32,
) {
    let rect = egui::Rect::from_min_max(
        egui::pos2((left - 3.0).max(clip.left()), top),
        egui::pos2((right + 3.0).min(clip.right()), top + height),
    );
    if rect.width() > 0.0 && rect.height() > 0.0 {
        painter.rect_filled(rect, egui::CornerRadius::same(3), color);
    }
}

/// The two languages a guide spans: the prose's and the labels'.
#[derive(Clone, Copy)]
pub(crate) struct Guide<'a> {
    /// The Help window's own reading language.
    pub(crate) help: &'a Localizer,
    /// The program's language, for labels the operator sees elsewhere.
    pub(crate) interface: &'a Localizer,
}

impl Guide<'_> {
    /// One block in one role, with its inline labels resolved.
    ///
    /// No spacing is added here: the step row needs the same text inside a
    /// horizontal layout, where `add_space` would become a horizontal gap.
    pub(crate) fn paint(
        &self,
        ui: &mut egui::Ui,
        text: &str,
        role: Role,
        color: egui::Color32,
        accent: egui::Color32,
    ) {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = ui.available_width().min(MEASURE);
        for (index, span) in text.split('`').enumerate() {
            if span.is_empty() {
                continue;
            }
            if index % 2 == 1 {
                let label = self.label(span);
                job.append(&label, 0.0, role.code().format(accent));
            } else {
                job.append(span, 0.0, role.format(color));
            }
        }
        if job.is_empty() {
            return;
        }
        ui.label(egui::WidgetText::LayoutJob(std::sync::Arc::new(job)));
    }

    /// One block with quoted interface labels drawn as soft chips.
    ///
    /// The chips are painted behind the laid-out galley, fitted inside each
    /// line's box. A text-format background would be as tall as the line
    /// height and was expanded past the line bottom; the chip rectangle stays
    /// between the row's top and bottom so it never spills into the next line.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_code(
        &self,
        ui: &mut egui::Ui,
        text: &str,
        role: Role,
        color: egui::Color32,
        code_color: egui::Color32,
        code_bg: egui::Color32,
    ) {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = ui.available_width().min(MEASURE);
        let mut code_ranges = Vec::new();
        for (index, span) in text.split('`').enumerate() {
            if span.is_empty() {
                continue;
            }
            if index % 2 == 1 {
                let label = self.label(span);
                let start = job.text.len();
                job.append(&label, 0.0, role.code().format(code_color));
                code_ranges.push(start..job.text.len());
            } else {
                job.append(span, 0.0, role.format(color));
            }
        }
        if job.is_empty() {
            return;
        }
        let plain = job.text.clone();
        let galley = ui.painter().layout_job(job);
        let size = galley.size();
        let (response, painter) = ui.allocate_painter(size, egui::Sense::hover());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), plain.clone())
        });
        let origin = response.rect.min;
        let clip = response.rect;
        let code_size = role.code().size;
        let chip_height = (code_size * 1.45)
            .min((role.line_height - 2.0).max(12.0))
            .max(12.0);
        let mut byte = 0usize;
        for row in &galley.rows {
            let line_top = origin.y + row.pos.y;
            let chip_top = line_top + ((row.size.y - chip_height) * 0.5).max(0.0);
            let mut run: Option<(f32, f32)> = None;
            for glyph in &row.glyphs {
                let start = byte;
                byte += glyph.chr.len_utf8();
                if code_ranges.iter().any(|range| range.contains(&start)) {
                    let rect = glyph.logical_rect();
                    let left = origin.x + row.pos.x + rect.left();
                    let right = origin.x + row.pos.x + rect.right();
                    run = Some(match run {
                        Some((first, _)) => (first, right),
                        None => (left, right),
                    });
                } else if let Some((left, right)) = run.take() {
                    paint_chip(&painter, clip, left, right, chip_top, chip_height, code_bg);
                }
            }
            if let Some((left, right)) = run.take() {
                paint_chip(&painter, clip, left, right, chip_top, chip_height, code_bg);
            }
            if row.ends_with_newline {
                while byte < plain.len() && matches!(plain.as_bytes()[byte], b'\n' | b'\r') {
                    byte += 1;
                }
            }
        }
        painter.galley(origin, galley, color);
    }

    /// The number in front of a step, in the step indent's column.
    pub(crate) fn step_number(&self, ui: &mut egui::Ui, index: usize, accent: egui::Color32) {
        let mut job = egui::text::LayoutJob::default();
        job.append(
            &format!("{:02}", index + 1),
            0.0,
            STEP_NUMBER.format(accent),
        );
        ui.add_sized(
            [STEP_INDENT, STEP_NUMBER.line_height],
            egui::Label::new(egui::WidgetText::LayoutJob(std::sync::Arc::new(job))),
        );
    }

    /// A quoted interface label in the program's language.
    ///
    /// The same language on both sides is the common case and costs nothing.
    /// Otherwise the span is looked up as a whole, then as a menu path whose
    /// parts are labels of their own, then as a label with a suffix the guide
    /// spells out (`Apply to D…`, `Selected: N`). A span that is not an
    /// interface label — a key name, a file name, a command line — is itself.
    pub(crate) fn label(&self, span: &str) -> String {
        if self.help.language() == self.interface.language() {
            return span.to_owned();
        }
        if let Some(text) = self.through_key(span) {
            return text;
        }
        if span.contains(" → ") {
            return span
                .split(" → ")
                .map(|part| self.through_key(part).unwrap_or_else(|| part.to_owned()))
                .collect::<Vec<_>>()
                .join(" → ");
        }
        if let Some((key, len)) = self.help.leading_label(span) {
            return format!("{}{}", self.interface.tr(key), &span[len..]);
        }
        span.to_owned()
    }

    /// The span as the interface localiser prints the key it names.
    fn through_key(&self, span: &str) -> Option<String> {
        self.help
            .key_for_label(span)
            .map(|key| self.interface.tr(key))
    }
}

/// The caption under a clip: the gesture, the step it explains and the length
/// of one loop, in the page's own caption scale.
pub(crate) fn clip_caption(
    step: usize,
    steps: usize,
    caption: &str,
    duration: f32,
    theme: Theme,
    max_width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = max_width.max(80.0);
    job.append(caption, 0.0, CAPTION.format(theme.text_secondary()));
    job.append(
        &format!("   {step} / {steps} · {duration:.1} s"),
        0.0,
        CAPTION.monospace().format(theme.text_tertiary()),
    );
    job
}
