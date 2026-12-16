//! The status panel and its rows.

use crate::*;

/// One wrapped line of hint text at 12 points, with its leading.
pub(crate) const HINT_LINE_H: f32 = 16.0;

/// The padding the hint band keeps above and below its rows, in points.
pub(crate) const HINT_PAD: f32 = 8.0;

/// Lines the armed hint may wrap to before the band clamps and scrolls.
pub(crate) const HINT_MAX_LINES: usize = 2;

/// Slack the band keeps over its measured content.
///
/// The band is sized from the previous frame's content height; without the
/// point a rounding difference between two frames would raise the scroll bar
/// for one frame whenever the content sat exactly on the band's edge.
pub(crate) const HINT_FIT_SLACK: f32 = 1.0;

/// The rows the band keeps besides the hint: the selection line above and the
/// confirm line under an armed command.
const HINT_SIDE_ROWS: usize = 2;

/// The gaps between the band's rows.
const HINT_ROW_GAPS: f32 = 8.0;

/// Height the hint band needs when the armed hint wraps to `lines` lines.
///
/// The band pads itself above and below, so the last line never sits on the
/// panel's bottom edge however narrow the stack is dragged; a hint longer than
/// [`HINT_MAX_LINES`] is clamped and the band scrolls rather than grows over
/// the card above it.
pub(crate) fn hint_band_height(lines: usize) -> f32 {
    let lines = lines.clamp(1, HINT_MAX_LINES);
    HINT_PAD * 2.0 + HINT_LINE_H * (lines + HINT_SIDE_ROWS) as f32 + HINT_ROW_GAPS
}

/// An armed stage tool: one of the pointer modes or a panel editor.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum StageTool {
    /// Select, Pan and Measure.
    Mode(ToolMode),
    /// One of Panel mode's editing tools.
    Panel(crate::panels::PanelTool),
}

impl From<ToolMode> for StageTool {
    fn from(mode: ToolMode) -> Self {
        Self::Mode(mode)
    }
}

/// The hint a tool with no richer status line gives the status bar.
///
/// The armed commands — Trim's object cut, Draw trace, Add flash, Add polygon,
/// Add text, Move, the origin and every `Pending` command — already compose
/// their own lines with the data they carry. Select, Pan, Measure and every
/// panel editor said only what was selected, so they read as an arm that had
/// not taken. This maps the armed tool and the number of things it has
/// collected to one Fluent key and its arguments; `None` is the no-tool case
/// and says nothing.
pub(crate) fn stage_hint(
    tool: Option<StageTool>,
    count: usize,
) -> Option<(&'static str, Vec<(&'static str, String)>)> {
    Some(match tool? {
        // With picks on the board a click also takes one back out; the count
        // itself sits on the selection line just before this one.
        StageTool::Mode(ToolMode::Select) if count == 0 => ("select-armed", Vec::new()),
        StageTool::Mode(ToolMode::Select) => ("select-armed-picked", Vec::new()),
        StageTool::Mode(ToolMode::Pan) => ("pan-armed", Vec::new()),
        StageTool::Mode(ToolMode::Measure) => ("measure-armed", vec![("count", count.to_string())]),
        // Every panel tool names its click, its box, its count and the way out.
        StageTool::Panel(tool) => (tool.hint_key(), vec![("count", count.to_string())]),
    })
}

/// The localisation key an armed pending command prints as its own name.
///
/// Rotation names the direction being armed: clockwise for a non-negative
/// angle and anticlockwise otherwise.
pub(crate) fn pending_key(pending: Pending) -> &'static str {
    match pending {
        Pending::Copy => "action-copy",
        Pending::Rotate(degrees) if degrees >= 0.0 => "action-rotate-cw",
        Pending::Rotate(_) => "action-rotate-ccw",
        Pending::MirrorX => "action-mirror-x",
        Pending::MirrorY => "action-mirror-y",
        Pending::Delete => "action-delete",
        Pending::DeletePart => "part-delete",
        Pending::DrawFlash => "action-draw-flash",
        Pending::Oversize => "action-oversize",
        Pending::Align => "action-align",
        Pending::QuickPart => "action-quick-part",
        Pending::Connect => "action-connect",
        Pending::Net => "action-net",
        Pending::Via => "action-via",
        Pending::Trim(_) => "action-trim",
        Pending::StencilAperture => "action-stencil-aperture",
        Pending::CollectFiducials => "action-collect-fiducials",
    }
}

/// The localised name an armed pending command prints.
///
/// Rotation with the usual right angle keeps its 90° labels; any other angle
/// names the actual magnitude and direction.
pub(crate) fn pending_label(localizer: &Localizer, pending: Pending) -> String {
    match pending {
        Pending::Rotate(degrees) => crate::rotate::rotate_label(localizer, degrees),
        other => localizer.tr(pending_key(other)),
    }
}

/// The one line an armed stencil aperture writes in the status bar.
///
/// The command counts pads, not objects, and names the button that builds the
/// opening and the key that drops the set, so the line says all three before
/// the first pick.
pub(crate) fn stencil_aperture_line(localizer: &Localizer, count: usize) -> String {
    let pads = localizer.tr_args("stencil-aperture-count", &[("count", count.to_string())]);
    format!(
        "{}: {pads} · {} · {}",
        localizer.tr("action-stencil-aperture"),
        localizer.tr("stencil-aperture-confirm"),
        localizer.tr("stencil-aperture-cancel")
    )
}

/// The kind of an object, with its D-code when it has one.
fn object_note(kind: &str, aperture: u32) -> String {
    if aperture == 0 {
        kind.to_owned()
    } else {
        format!("D{aperture} · {kind}")
    }
}

impl Shell {
    /// The object the pointer picked last, named for the status line.
    fn primary_object_note(&self) -> Option<String> {
        let hit = self.selection?;
        let layer = self.board.layers.get(hit.layer)?;
        let object = layer.objects.get(hit.object)?;
        let kind = crate::object_info::object_kind_name(&self.localizer, object.kind);
        Some(object_note(&kind, object.aperture))
    }

    /// What an armed command still waits for, named for the status line.
    ///
    /// A command that collects objects also counts them: picks may be spread
    /// over the board, so the count is the only feedback that they landed in
    /// the same set. Align and Trim line count their own clicks instead.
    fn pending_prompt(&self, pending: Pending) -> String {
        if pending == Pending::Align {
            return self.align_prompt();
        }
        if pending == Pending::Trim(TrimMode::Line) {
            return self.trim_prompt();
        }
        if pending == Pending::Trim(TrimMode::Object) {
            return self.localizer.tr("trim-segment-prompt");
        }
        let count = if pending == Pending::DeletePart {
            self.editors.part_picks.len()
        } else if crate::commands::uses_filtered(pending) {
            // Count what the edit will act on, not the picks the filter hides.
            self.selection_list().len()
        } else {
            self.selection_count()
        };
        if count == 0 {
            self.localizer.tr("status-pending")
        } else {
            format!("{}: {count}", self.localizer.tr("status-picked"))
        }
    }

    /// The Board/Panel question the fiducial collection asks once a session.
    ///
    /// A built panel is a derived document; its fiducial layer lives on the
    /// source. The row names both views so the answer is a click, not a guess,
    /// and the same answer is reused until the session ends.
    fn fiducial_source_row(&mut self, ui: &mut egui::Ui) {
        if !self.ui.documents.fiducials.asking {
            return;
        }
        let question = self.localizer.tr("fiducial-source-question");
        let board = self.localizer.tr("fiducial-source-board");
        let panel = self.localizer.tr("fiducial-source-panel");
        let mut answer = None;
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(question)
                    .size(10.0)
                    .color(self.theme.warn()),
            );
            if ui.small_button(board).clicked() {
                answer = Some(crate::fiducials::FiducialSource::Board);
            }
            if ui.small_button(panel).clicked() {
                answer = Some(crate::fiducials::FiducialSource::Panel);
            }
        });
        if let Some(source) = answer {
            self.answer_fiducial_source(source);
        }
    }

    /// Draws the hint band and remembers the height its rows needed.
    ///
    /// The band is placed from that height next frame, so an armed command, a
    /// wrapped hint or the source question never scrolls inside a band stuck
    /// at the base size: the column gives it the room out of the panels above.
    /// A row that fits after the next frame is the only one that ever scrolls.
    pub(crate) fn draw_hint_band(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        width: f32,
        height: f32,
    ) {
        let frame = self.panel_frame();
        let mut content_h = 0.0_f32;
        egui::Area::new(egui::Id::new("cursor"))
            .fixed_pos(rect.left_top())
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.set_height(height);
                ui.set_clip_rect(rect);
                frame.show(ui, |ui| {
                    ui.set_min_height(height - 16.0);
                    let output = egui::ScrollArea::vertical()
                        .id_salt("status-scroll")
                        .max_height(height - 16.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.status_panel(ui));
                    content_h = output.content_size.y;
                });
            });
        // Padding and the point of slack, so the content fits its band exactly
        // and a rounding difference cannot raise the bar for one frame.
        let need = content_h + HINT_PAD * 2.0 + HINT_FIT_SLACK;
        if (need - self.ui.status_need_h).abs() > 0.5 {
            self.ui.status_need_h = need;
            ctx.request_repaint();
        }
    }

    /// The thin status line: selection, the armed command and the DFM state.
    ///
    /// The coordinates and the view controls live in the Coords panel above;
    /// this line answers "what will the next click do".
    pub(crate) fn status_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            self.status_selection(ui);
            self.hover_hint(ui);
        });
        self.fiducial_source_row(ui);
        self.stage_status(ui);
        if let Some(pending) = self.pending {
            ui.separator();
            if pending == Pending::StencilAperture {
                // The opening counts pads, not objects, and says the mouse
                // button that builds it.
                let line = stencil_aperture_line(&self.localizer, self.selection_count());
                ui.label(
                    egui::RichText::new(line)
                        .size(12.0)
                        .color(self.theme.accent_strong()),
                );
            } else {
                self.pending_status(ui, pending);
            }
        }
        self.cut_status(ui);
        self.origin_status(ui);
        self.trace_status_line(ui);
        if self.ui.move_copy.active() {
            ui.separator();
            ui.label(
                egui::RichText::new(self.move_copy_status())
                    .size(12.0)
                    .color(self.theme.accent()),
            );
        }
        if self.polygon_armed() {
            ui.separator();
            ui.label(
                egui::RichText::new(self.polygon_status())
                    .size(12.0)
                    .color(self.theme.accent()),
            );
        }
        if self.round_armed() {
            self.round_status_line(ui);
        }
        // The scene and the connectivity are built off this thread, so the line
        // says a refresh is running instead of freezing while it happens.
        if let Some(text) = self.refresh_status() {
            ui.separator();
            ui.label(
                egui::RichText::new(text)
                    .size(12.0)
                    .color(self.theme.accent()),
            );
        }
        if let Some(text) = self.text_status() {
            ui.separator();
            ui.label(
                egui::RichText::new(text)
                    .size(12.0)
                    .color(self.theme.accent()),
            );
        }
        if let Some(text) = self.flash_status() {
            ui.separator();
            ui.label(
                egui::RichText::new(text)
                    .size(12.0)
                    .color(self.theme.accent()),
            );
        }
        if let Some(text) = self.library_place_status() {
            ui.separator();
            ui.label(
                egui::RichText::new(text)
                    .size(12.0)
                    .color(self.theme.accent()),
            );
        }
        // The last command's report: what the edit did, which file was opened,
        // why a pick was refused. One line, truncated rather than wrapped.
        //
        // A truncated label shows its full text on hover by itself, so adding
        // `on_hover_text` here drew the same sentence twice: two tooltips, one
        // above the row and one below, looked like the row had multiplied.
        if let Some(note) = &self.saved {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(note)
                        .size(11.0)
                        .color(self.theme.text_secondary()),
                )
                .truncate(),
            );
        }
    }

    /// The Copy selection line, once at least one object has been picked.
    ///
    /// Copy's own status sentence carries the count and both gestures, so the
    /// pending row uses it instead of repeating the generic command pair.
    fn copy_selection_line(&self, count: usize) -> Option<String> {
        (count > 0).then(|| {
            self.localizer
                .tr_args("status-copy-select", &[("count", count.to_string())])
        })
    }

    /// The generic armed command's line: its name, the count and the way out.
    fn pending_status(&self, ui: &mut egui::Ui, pending: Pending) {
        if pending == Pending::Copy
            && let Some(line) = self.copy_selection_line(self.selection_list().len())
        {
            ui.label(
                egui::RichText::new(line)
                    .size(12.0)
                    .color(self.theme.accent_strong()),
            );
            return;
        }
        // The armed command names itself, then says what it still waits
        // for and how the set is finished.
        let picked = self.pending_prompt(pending);
        ui.label(
            egui::RichText::new(format!(
                "{}: {picked}",
                pending_label(&self.localizer, pending)
            ))
            .size(12.0)
            .color(self.theme.accent_strong()),
        );
        ui.label(
            egui::RichText::new(format!(
                "{} · {}",
                self.localizer.tr("status-confirm-right"),
                self.localizer.tr("status-cancel-esc")
            ))
            .size(12.0)
            .color(self.theme.text_tertiary()),
        );
    }

    /// The armed round tool's line: kind, layer, width, click and count.
    fn round_status_line(&self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(
            egui::RichText::new(self.round_status())
                .size(12.0)
                .color(self.theme.accent()),
        );
    }

    /// The tool mode that owns the line, unless a richer armed tool already
    /// speaks for the stage.
    ///
    /// A pending command, Move and every scene tool carry their own line; the
    /// generic hint must not draw a second one beside them.
    fn stage_tool(&self) -> Option<StageTool> {
        match self.armed() {
            // A panel editor is a stage tool of its own: it names the click,
            // the box and the count before the first pick.
            Some(Armed::Panel(tool)) => Some(StageTool::Panel(tool)),
            Some(Armed::Measure) => Some(StageTool::Mode(ToolMode::Measure)),
            // Every other owner composes a richer line of its own.
            Some(
                Armed::Pending(_)
                | Armed::Move
                | Armed::Trace
                | Armed::Polygon
                | Armed::Round(_)
                | Armed::Flash
                | Armed::Text
                | Armed::LibraryPlace
                | Armed::TrimObject
                | Armed::Origin(_),
            ) => None,
            // Nothing armed: Select or Pan names the plain stage.
            None => Some(StageTool::Mode(self.tool_mode)),
        }
    }

    /// Select, Pan, Measure and the panel editors name themselves before the
    /// first click.
    fn stage_status(&self, ui: &mut egui::Ui) {
        let count = match self.armed() {
            Some(Armed::Panel(_)) => self.ui.tab.pick_count(),
            Some(Armed::Measure) => self.measure.len(),
            _ => self.selection_list().len(),
        };
        self.tab_status(ui);
        let Some((key, args)) = stage_hint(self.stage_tool(), count) else {
            return;
        };
        ui.separator();
        ui.label(
            egui::RichText::new(self.localizer.tr_args(key, &args))
                .size(12.0)
                .color(self.theme.accent()),
        );
    }

    /// The armed trace tool: its layer and its points.
    ///
    /// The width is a setting of the options strip, not a field in the hint:
    /// the status line says what the next click does.
    fn trace_status_line(&mut self, ui: &mut egui::Ui) {
        if !self.trace_armed() {
            return;
        }
        ui.separator();
        ui.label(
            egui::RichText::new(format!(
                "{}: {}",
                self.localizer.tr("action-draw-trace"),
                self.trace_status()
            ))
            .size(12.0)
            .color(self.theme.accent_strong()),
        );
        ui.label(
            egui::RichText::new(format!(
                "{} · {}",
                self.localizer.tr("status-confirm-right"),
                self.localizer.tr("status-cancel-esc")
            ))
            .size(12.0)
            .color(self.theme.text_tertiary()),
        );
        // Enter is the other confirmation, for a keyboard-driven draw.
        if ui.ctx().input(|input| input.key_pressed(egui::Key::Enter)) {
            self.finish_trace();
        }
    }

    /// The selected tab's own keys, when no panel tool is armed.
    fn tab_status(&self, ui: &mut egui::Ui) {
        if self.ui.tab.armed_tool().is_none() && self.ui.tab.selected.is_some() {
            ui.separator();
            ui.label(
                egui::RichText::new(self.localizer.tr("tab-selected"))
                    .size(12.0)
                    .color(self.theme.accent()),
            );
        }
    }

    /// The object-mode cut's arm, with the gesture it waits for.
    fn cut_status(&self, ui: &mut egui::Ui) {
        if !self.ui.trim_object.armed {
            return;
        }
        ui.separator();
        let prompt = if self.ui.trim_object.pending.is_some() {
            "cut-region-second"
        } else {
            "cut-armed"
        };
        ui.label(
            egui::RichText::new(format!(
                "{}: {}",
                self.localizer.tr("action-trim"),
                self.localizer.tr(prompt)
            ))
            .size(12.0)
            .color(self.theme.accent_strong()),
        );
        ui.label(
            egui::RichText::new(self.localizer.tr("status-cancel-esc"))
                .size(12.0)
                .color(self.theme.text_tertiary()),
        );
    }

    /// The armed origin, with the gesture that sets it.
    fn origin_status(&self, ui: &mut egui::Ui) {
        let Some(kind) = self.origins_ui.pending else {
            return;
        };
        ui.separator();
        ui.label(
            egui::RichText::new(crate::origins_ui::origin_armed_text(&self.localizer, kind))
                .size(12.0)
                .color(self.theme.accent()),
        );
    }

    /// How many objects the selection holds, or a hint that there are none.
    fn status_selection(&mut self, ui: &mut egui::Ui) {
        let count = self.selection_count();
        let text = if count == 0 {
            self.localizer.tr("status-nothing-selected")
        } else {
            // The count alone leaves the next question - "count of what?" -
            // to the Info panel. The object the pointer picked last names it,
            // the way the hover hint names what is under the pointer.
            let mut text = format!("{}: {count}", self.localizer.tr("panel-selected"));
            if let Some(note) = self.primary_object_note() {
                text = format!("{text} · {note}");
            }
            text
        };
        ui.label(egui::RichText::new(text).size(12.0).color(if count == 0 {
            self.theme.text_tertiary()
        } else {
            self.theme.text_secondary()
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_armed_rotate_names_its_direction_in_both_locales() {
        assert_eq!(pending_key(Pending::Rotate(90.0)), "action-rotate-cw");
        assert_eq!(pending_key(Pending::Rotate(-90.0)), "action-rotate-ccw");
        assert_eq!(pending_key(Pending::Rotate(0.0)), "action-rotate-cw");
        let en = crate::test_support::english();
        assert_eq!(
            en.tr(pending_key(Pending::Rotate(90.0))),
            "Rotate 90° clockwise"
        );
        assert_eq!(
            en.tr(pending_key(Pending::Rotate(-90.0))),
            "Rotate 90° anticlockwise"
        );
        let ru = Localizer::new("ru").expect("the test locale loads");
        assert_eq!(
            ru.tr(pending_key(Pending::Rotate(90.0))),
            "Повернуть на 90° по часовой"
        );
        assert_eq!(
            ru.tr(pending_key(Pending::Rotate(-90.0))),
            "Повернуть на 90° против часовой"
        );
    }

    #[test]
    fn a_custom_rotate_angle_shows_its_magnitude_and_direction() {
        let en = crate::test_support::english();
        let ru = Localizer::new("ru").expect("the test locale loads");
        assert_eq!(
            pending_label(&en, Pending::Rotate(45.0)),
            "Rotate 45° clockwise"
        );
        assert_eq!(
            pending_label(&en, Pending::Rotate(-30.0)),
            "Rotate 30° anticlockwise"
        );
        assert_eq!(
            pending_label(&ru, Pending::Rotate(45.0)),
            "Повернуть на 45° по часовой"
        );
        assert_eq!(
            pending_label(&ru, Pending::Rotate(-30.0)),
            "Повернуть на 30° против часовой"
        );
    }

    #[test]
    fn copy_selection_hint_names_count_and_both_gestures() {
        for locale in ["en", "ru"] {
            let localizer = Localizer::new(locale).expect("the test locale loads");
            let text = localizer.tr_args("status-copy-select", &[("count", "5".to_owned())]);
            assert!(text.contains('5'), "{locale}: {text}");
            assert!(text.contains("Esc"), "{locale}: {text}");
            assert!(
                text.to_lowercase()
                    .contains(if locale == "ru" { "прав" } else { "right" }),
                "{locale}: {text}"
            );
        }
    }

    #[test]
    fn the_hint_band_grows_by_one_line_at_the_narrowest_width() {
        let one = hint_band_height(1);
        let two = hint_band_height(HINT_MAX_LINES);
        assert_eq!(two - one, HINT_LINE_H, "a second line costs one line");
        assert_eq!(
            hint_band_height(5),
            two,
            "a longer hint clamps and scrolls instead of growing the band"
        );
        // Selection, hint, confirm and the padding both ways, all inside a
        // band that the narrowest stack can still afford.
        assert_eq!(two, HINT_PAD * 2.0 + HINT_LINE_H * 4.0 + HINT_ROW_GAPS);
        assert!(two > 2.0 * HINT_PAD, "the band keeps its padding");
        assert!(one < two);
    }

    #[test]
    fn an_object_is_named_by_its_kind_and_code() {
        assert_eq!(object_note("площадка", 0), "площадка");
        assert_eq!(object_note("площадка", 12), "D12 · площадка");
    }

    #[test]
    fn every_tool_and_the_no_tool_case_is_covered() {
        for tool in [ToolMode::Select, ToolMode::Pan, ToolMode::Measure] {
            let (key, _) =
                stage_hint(Some(StageTool::Mode(tool)), 0).expect("an armed tool names itself");
            assert!(key.ends_with("-armed"), "{tool:?} answers with {key}");
        }
        for tool in crate::panels::PanelTool::ALL {
            let (key, _) = stage_hint(Some(StageTool::Panel(tool)), 0)
                .expect("an armed panel tool names itself");
            assert_eq!(key, tool.hint_key(), "{tool:?}");
        }
        assert!(stage_hint(None, 3).is_none(), "nothing armed says nothing");
    }

    #[test]
    fn the_selection_count_picks_the_select_sentence() {
        let (empty, args) =
            stage_hint(Some(StageTool::Mode(ToolMode::Select)), 0).expect("Select is armed");
        assert_eq!(empty, "select-armed");
        assert!(args.is_empty());

        let (picked, _) =
            stage_hint(Some(StageTool::Mode(ToolMode::Select)), 2).expect("Select is armed");
        assert_eq!(picked, "select-armed-picked");
    }

    #[test]
    fn arming_each_panel_tool_yields_the_hint_both_locales_have() {
        let mut tab = crate::panels::TabTool::default();
        for tool in crate::panels::PanelTool::ALL {
            tab.arm_tool(tool);
            let (key, args) = stage_hint(Some(StageTool::Panel(tool)), tab.pick_count())
                .expect("the armed panel tool names itself");
            assert_eq!(key, tool.hint_key());
            assert_eq!(args, vec![("count", "0".to_owned())]);
            for locale in ["en", "ru"] {
                let localizer = Localizer::new(locale).expect("the test locale loads");
                assert!(localizer.has(key), "{locale} is missing {key}");
            }
        }
    }

    #[test]
    fn the_measure_hint_counts_the_points_it_holds() {
        let (key, args) =
            stage_hint(Some(StageTool::Mode(ToolMode::Measure)), 1).expect("Measure is armed");
        assert_eq!(key, "measure-armed");
        assert_eq!(args, vec![("count", "1".to_owned())]);
    }

    #[test]
    fn the_english_hints_say_what_the_click_does() {
        let en = crate::test_support::english();
        let text = |tool, count| {
            let (key, args) =
                stage_hint(Some(StageTool::Mode(tool)), count).expect("the tool is armed");
            en.tr_args(key, &args)
        };
        assert_eq!(
            text(ToolMode::Select, 0),
            "Select: click an object or drag a box · Esc clears the selection"
        );
        assert_eq!(
            text(ToolMode::Pan, 0),
            "Pan: drag to move the view · Esc leaves the tool"
        );
        assert_eq!(
            text(ToolMode::Measure, 1),
            "Measure: click two points, 1 picked · Esc leaves the tool"
        );
    }

    #[test]
    fn the_stencil_aperture_names_itself_counts_pads_and_names_the_way_out() {
        let en = crate::test_support::english();
        assert_eq!(
            stencil_aperture_line(&en, 2),
            "Stencil aperture: 2 pads · right-click to confirm · Esc to cancel"
        );
        assert_eq!(
            stencil_aperture_line(&en, 0),
            "Stencil aperture: 0 pads · right-click to confirm · Esc to cancel",
            "the line still counts the empty set"
        );
        for locale in ["en", "ru"] {
            let localizer = Localizer::new(locale).expect("the test locale loads");
            for key in [
                "action-stencil-aperture",
                "stencil-aperture-count",
                "stencil-aperture-confirm",
                "stencil-aperture-cancel",
                "stencil-aperture-empty",
                "stencil-aperture-needs-pad",
            ] {
                assert!(localizer.has(key), "{locale} is missing {key}");
            }
            assert!(
                !stencil_aperture_line(&localizer, 1).is_empty(),
                "{locale} drew an empty line"
            );
        }
    }

    #[test]
    fn a_panel_hint_names_its_click_box_count_and_the_way_out() {
        let en = crate::test_support::english();
        for tool in crate::panels::PanelTool::ALL {
            let (key, args) =
                stage_hint(Some(StageTool::Panel(tool)), 2).expect("the panel tool is armed");
            let text = en.tr_args(key, &args);
            assert!(text.contains("click"), "{tool:?}: {text}");
            assert!(text.contains("box"), "{tool:?}: {text}");
            assert!(text.contains('2'), "{tool:?}: {text}");
            assert!(text.contains("right-click confirms"), "{tool:?}: {text}");
            assert!(text.contains("Esc cancels"), "{tool:?}: {text}");
        }
    }
}
