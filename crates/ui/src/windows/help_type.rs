//! One type scale for every Help page.
//!
//! `help_page` used to pass a size to every call and each call added its own
//! spacing, so a long paragraph could breathe more than a short one and two
//! pages never quite matched. The page now has one role per kind of block — a
//! size, a line height and a family each, fixed here. One gap follows every
//! block and one gap opens a section, so the vertical rhythm is a constant
//! rather than a consequence of how much text a page happens to hold.
//!
//! The prose follows the guide's own reading language. A span between backticks
//! is a label the page sets in monospace at the body size less half a point.

use crate::*;

/// The widest a block may run, in points, on every page.
///
/// A narrow window uses what it has; a wide one stops here, so a page never
/// reads as a different column from its neighbour.
pub(crate) const MEASURE: f32 = 600.0;

/// The one gap above a section heading.
pub(crate) const SECTION_GAP: f32 = 14.0;

/// The one gap after a block: a paragraph, a step, a check line, a definition.
pub(crate) const BLOCK_GAP: f32 = 6.0;

/// The one indent a numbered step starts its text at, in points.
pub(crate) const STEP_INDENT: f32 = 22.0;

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
pub(crate) const TITLE: Role = Role::new(17.0, 24.0);
/// A section heading.
pub(crate) const HEADING: Role = Role::new(12.5, 18.0);
/// A body paragraph.
pub(crate) const BODY: Role = Role::new(11.5, 17.0);
/// A numbered step's text; the same role as the body it continues.
pub(crate) const STEP: Role = BODY;
/// The number in front of a step.
pub(crate) const STEP_NUMBER: Role = Role::mono(9.5, 17.0);
/// The "How to know it worked" caption.
pub(crate) const CHECK_LABEL: Role = Role::new(9.5, 14.0);
/// The line under that caption.
pub(crate) const CHECK: Role = Role::new(10.5, 16.0);
/// A term in the glossary.
pub(crate) const TERM: Role = Role::new(10.5, 15.0);
/// What the term means.
pub(crate) const MEANING: Role = Role::new(10.5, 15.0);
/// The numbered caption under a clip.
pub(crate) const CAPTION: Role = Role::new(9.5, 14.0);

/// The language a guide is written in.
#[derive(Clone, Copy)]
pub(crate) struct Guide<'a> {
    /// The Help window's own reading language.
    pub(crate) help: &'a Localizer,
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
                job.append(span, 0.0, role.code().format(accent));
            } else {
                job.append(span, 0.0, role.format(color));
            }
        }
        if job.is_empty() {
            return;
        }
        ui.label(egui::WidgetText::LayoutJob(std::sync::Arc::new(job)));
    }

    /// One block and the one gap that follows it.
    pub(crate) fn block(
        &self,
        ui: &mut egui::Ui,
        text: &str,
        role: Role,
        color: egui::Color32,
        accent: egui::Color32,
    ) {
        self.paint(ui, text, role, color, accent);
        ui.add_space(BLOCK_GAP);
    }

    /// The number in front of a step, in the step indent's column.
    pub(crate) fn step_number(&self, ui: &mut egui::Ui, index: usize, accent: egui::Color32) {
        let mut job = egui::text::LayoutJob::default();
        job.append(&(index + 1).to_string(), 0.0, STEP_NUMBER.format(accent));
        ui.add_sized(
            [STEP_INDENT, STEP_NUMBER.line_height],
            egui::Label::new(egui::WidgetText::LayoutJob(std::sync::Arc::new(job))),
        );
    }
}

/// The numbered caption under a clip, in the same scale as the page.
pub(crate) fn clip_caption(ui: &mut egui::Ui, number: usize, caption: &str, theme: Theme) {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &number.to_string(),
        0.0,
        CAPTION.monospace().format(theme.accent()),
    );
    job.append(
        &format!(" — {caption}"),
        0.0,
        CAPTION.format(theme.text_secondary()),
    );
    ui.label(egui::WidgetText::LayoutJob(std::sync::Arc::new(job)));
}
