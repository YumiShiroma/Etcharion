//! The status panel and its rows.

use crate::*;

/// The hint a tool with no richer status line gives the status bar.
///
/// The armed commands — Cut, Draw trace, Add flash, Add polygon, Add text, Move,
/// the origin and every `Pending` command — already compose their own lines with
/// the data they carry. Select, Pan and Measure said only what was selected, so
/// they read as an arm that had not taken. This maps the armed `ToolMode` and
/// the number of things it has collected to one Fluent key and its arguments;
/// `None` is the no-tool case and says nothing.
pub(crate) fn stage_hint(
    tool: Option<ToolMode>,
    count: usize,
) -> Option<(&'static str, Vec<(&'static str, String)>)> {
    Some(match tool? {
        // With picks on the board a click also takes one back out; the count
        // itself sits on the selection line just before this one.
        ToolMode::Select if count == 0 => ("select-armed", Vec::new()),
        ToolMode::Select => ("select-armed-picked", Vec::new()),
        ToolMode::Pan => ("pan-armed", Vec::new()),
        ToolMode::Measure => ("measure-armed", vec![("count", count.to_string())]),
    })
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

    /// The thin status line: selection, the armed command and the DFM state.
    ///
    /// The coordinates and the view controls live in the Coords panel above;
    /// this line answers "what will the next click do".
    pub(crate) fn status_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            self.status_selection(ui);
            self.hover_hint(ui);
        });
        self.stage_status(ui);
        if let Some(pending) = self.pending {
            ui.separator();
            let key = match pending {
                Pending::Copy => "action-copy",
                Pending::Rotate(_) => "action-rotate",
                Pending::MirrorX => "action-mirror-x",
                Pending::MirrorY => "action-mirror-y",
                Pending::Delete => "action-delete",
                Pending::DrawFlash => "action-draw-flash",
                Pending::Oversize => "action-oversize",
                Pending::Align => "action-align",
                Pending::QuickPart => "action-quick-part",
                Pending::Connect => "action-connect",
                Pending::Net => "action-net",
                Pending::Via => "action-via",
                Pending::Cut => "action-cut",
            };
            // The armed command names itself, then says how many objects it
            // already holds and how the set is finished. Picks may be spread
            // over the board, so the count is the only feedback that they
            // landed in the same set.
            let count = self.selection_count();
            let picked = if pending == Pending::Align {
                // Alignment asks for one object per layer, in order.
                self.align_prompt()
            } else if count == 0 {
                self.localizer.tr("status-pending")
            } else {
                format!("{}: {count}", self.localizer.tr("status-picked"))
            };
            ui.label(
                egui::RichText::new(format!("{}: {picked}", self.localizer.tr(key)))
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
        self.cut_status(ui);
        self.origin_status(ui);
        self.trace_status_line(ui);
        if self.cursor.move_mode {
            ui.separator();
            // Armed, then live while the pointer drags: the offset is the one
            // the drop will commit.
            let text = if self.cursor.move_from.is_some() {
                format!(
                    "{}  Δ {:.3} × {:.3} mm",
                    self.localizer.tr("status-moving"),
                    self.cursor.move_delta[0],
                    self.cursor.move_delta[1]
                )
            } else if self.selection.is_some() || !self.multi_selection.is_empty() {
                self.localizer.tr("status-move")
            } else {
                self.localizer.tr("status-move-pick")
            };
            ui.label(
                egui::RichText::new(text)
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
    fn stage_tool(&self) -> Option<ToolMode> {
        let spoken = self.pending.is_some()
            || self.cursor.move_mode
            || self.origins_ui.pending.is_some()
            || self.ui.cut.armed
            || self.trace_armed()
            || self.polygon_armed()
            || self.round_armed()
            || self.ui.flash.armed()
            || self.ui.text.layer.is_some();
        (!spoken).then_some(self.tool_mode)
    }

    /// Select, Pan and Measure name themselves before the first click.
    fn stage_status(&self, ui: &mut egui::Ui) {
        let count = if self.tool_mode == ToolMode::Measure {
            self.measure.len()
        } else {
            self.selection_count()
        };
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

    /// The armed trace tool: its layer, its points and its width.
    fn trace_status_line(&mut self, ui: &mut egui::Ui) {
        if !self.trace_armed() {
            return;
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    self.localizer.tr("action-draw-trace"),
                    self.trace_status()
                ))
                .size(12.0)
                .color(self.theme.accent_strong()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::DragValue::new(&mut self.ui.trace.width_mm)
                        .speed(0.01)
                        .range(0.05..=5.0)
                        .max_decimals(3)
                        .suffix(" mm"),
                );
                ui.label(
                    egui::RichText::new(self.localizer.tr("status-trace-width"))
                        .size(10.0)
                        .color(self.theme.text_tertiary()),
                );
            });
        });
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

    /// The armed Cut tool, with the gesture it waits for.
    fn cut_status(&self, ui: &mut egui::Ui) {
        if !self.ui.cut.armed {
            return;
        }
        ui.separator();
        let prompt = if self.ui.cut.pending.is_some() {
            "cut-region-second"
        } else {
            "cut-armed"
        };
        ui.label(
            egui::RichText::new(format!(
                "{}: {}",
                self.localizer.tr("action-cut"),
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
    fn an_object_is_named_by_its_kind_and_code() {
        assert_eq!(object_note("площадка", 0), "площадка");
        assert_eq!(object_note("площадка", 12), "D12 · площадка");
    }

    #[test]
    fn every_tool_and_the_no_tool_case_is_covered() {
        for tool in [ToolMode::Select, ToolMode::Pan, ToolMode::Measure] {
            let (key, _) = stage_hint(Some(tool), 0).expect("an armed tool names itself");
            assert!(key.ends_with("-armed"), "{tool:?} answers with {key}");
        }
        assert!(stage_hint(None, 3).is_none(), "nothing armed says nothing");
    }

    #[test]
    fn the_selection_count_picks_the_select_sentence() {
        let (empty, args) = stage_hint(Some(ToolMode::Select), 0).expect("Select is armed");
        assert_eq!(empty, "select-armed");
        assert!(args.is_empty());

        let (picked, _) = stage_hint(Some(ToolMode::Select), 2).expect("Select is armed");
        assert_eq!(picked, "select-armed-picked");
    }

    #[test]
    fn the_measure_hint_counts_the_points_it_holds() {
        let (key, args) = stage_hint(Some(ToolMode::Measure), 1).expect("Measure is armed");
        assert_eq!(key, "measure-armed");
        assert_eq!(args, vec![("count", "1".to_owned())]);
    }

    #[test]
    fn the_english_hints_say_what_the_click_does() {
        let en = Localizer::new("en").expect("the test locale loads");
        let text = |tool, count| {
            let (key, args) = stage_hint(Some(tool), count).expect("the tool is armed");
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
}
