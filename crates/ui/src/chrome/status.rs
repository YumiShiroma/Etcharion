//! The pointer and snap readout in the status bar.

use crate::object_info::{layer_kind_name, object_kind_name};
use crate::*;
use etcharion_render::SnapKind;

/// One axis of the readout: the letter and its editable figure.
///
/// `slot` is the width the card can give the figure; the field shrinks with it
/// rather than running over the next axis, and clips a figure that still does
/// not fit. Returns what the field reported this frame, so the caller can tell
/// an operator edit from the readout's own write.
fn axis_readout(
    ui: &mut egui::Ui,
    letter: &str,
    value: &mut f32,
    theme: Theme,
    slot: f32,
    hint: &str,
) -> AxisField {
    let font = egui::FontId::proportional(crate::panels::COORD_LABEL_SIZE);
    let label_w = ui
        .painter()
        .layout_no_wrap(letter.to_owned(), font, theme.text_secondary())
        .size()
        .x;
    ui.allocate_ui_with_layout(
        egui::vec2(label_w, crate::panels::FIELD_HEIGHT),
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            ui.label(
                egui::RichText::new(letter)
                    .size(crate::panels::COORD_LABEL_SIZE)
                    .strong()
                    .color(theme.text_secondary()),
            );
        },
    );
    let response = crate::panels::field_area(ui, theme, |ui| {
        ui.style_mut().drag_value_text_style = egui::TextStyle::Monospace;
        ui.style_mut()
            .text_styles
            .insert(egui::TextStyle::Monospace, egui::FontId::monospace(16.0));
        // A fixed slot: the figure changes width as the pointer crosses a
        // 9.9999/10.0000 boundary, and a box that hugs its content would
        // breathe with it while the pointer moves.
        ui.add_sized(
            [slot, crate::panels::FIELD_VALUE_H],
            egui::DragValue::new(value)
                .speed(0.01)
                .max_decimals(4)
                .custom_formatter(|number, _| format!("{number:.4}")),
        )
    })
    .on_hover_text(hint);
    AxisField {
        changed: response.changed(),
        focused: response.has_focus(),
        dragged: response.dragged(),
        released: response.drag_stopped(),
    }
}

/// What one axis's field reported this frame.
struct AxisField {
    /// The figure differs from what the field held.
    changed: bool,
    /// The field holds the keyboard.
    focused: bool,
    /// A drag is pulling the figure.
    dragged: bool,
    /// A drag ended this frame.
    released: bool,
}

impl Shell {
    /// Pointer readout: the two coordinates.
    ///
    /// The numbers sit in their own field, larger than anything else in the
    /// card: a pad, a drill or a placement is checked against them, so they are
    /// what the eye should land on first. The unit is chosen on the card's
    /// header, and the grid step is the field beside this one.
    pub(crate) fn cursor_status(&mut self, ui: &mut egui::Ui, slot: f32) {
        let scale = crate::unit_scale(self.units_mil) as f32;
        // Stencil reads from its own datum when one is set; every other mode
        // keeps the project origin.
        let datum = crate::origins_ui::datum(self.mode, self.board.origins);
        let datum = [datum.x.to_mm() as f32, datum.y.to_mm() as f32];
        let cursor_relative = self
            .cursor
            .world
            .map(|world| crate::oriented::relative(world, datum));

        let shown = cursor_relative.map(|[x, y]| [x * scale, y * scale]);
        // A field nobody is editing follows the pointer; the entry is a way to go
        // somewhere, not a second copy of the last trip. While the card holds
        // the pointer or the keyboard, its figures are the operator's: writing
        // the pointer's position over them would make the readout overwrite the
        // value it is about to commit.
        let interactive = self.cursor.goto_edit.interactive();
        let pointer_down = ui.input(|input| input.pointer.any_down());
        let follows = !interactive && !pointer_down;
        if follows && let Some([x, y]) = shown {
            self.cursor.goto_x = x;
            self.cursor.goto_y = y;
        }
        let mut field = AxisField {
            changed: false,
            focused: false,
            dragged: false,
            released: false,
        };
        let theme = self.theme;
        // The card's tooltip does not depend on the two fields, so it is built
        // once for the card instead of again inside the row that draws it.
        let goto_hint = self.localizer.tr("panel-goto-hint");
        // Two figures and their letters share the card; a narrowed stack
        // squeezes the slots instead of the boxed figures running together.
        // Each value keeps its own field area; the letters and the row itself
        // stay outside so the border marks only the editable part.
        // The caller owns the readout row, so Grid step shares the same
        // horizontal and vertical alignment as X and Y.
        let x = axis_readout(ui, "X", &mut self.cursor.goto_x, theme, slot, &goto_hint);
        field.changed |= x.changed;
        field.focused |= x.focused;
        field.dragged |= x.dragged;
        field.released |= x.released;
        ui.add_space(10.0);
        let y = axis_readout(ui, "Y", &mut self.cursor.goto_y, theme, slot, &goto_hint);
        field.changed |= y.changed;
        field.focused |= y.focused;
        field.dragged |= y.dragged;
        field.released |= y.released;
        // Only an operator edit counts. While the card follows the pointer it
        // has just written the figure itself, so a `DragValue::changed` there is
        // the readout's own write, not a command; treating it as one is the loop
        // that moved the cursor while a finger was down.
        let operator = field.changed && !follows;
        let entered = ui.input(|input| input.key_pressed(egui::Key::Enter));
        let action = self.cursor.goto_edit.step(
            operator,
            field.focused,
            field.dragged,
            field.released,
            entered,
        );
        if action.begin {
            self.cursor.warp.begin_edit();
        }
        if action.follow {
            let world = [
                self.cursor.goto_x / scale + datum[0],
                self.cursor.goto_y / scale + datum[1],
            ];
            self.goto(world);
        }
        // The camera followed every frame; the pointer moves once, after the
        // edit ended. Enter is the direct cursor command and moves it even with
        // the Input setting off.
        if action.commit {
            self.commit_goto(ui.ctx(), entered);
        }
    }

    /// What sits under the pointer: the snap target and the stack position.
    ///
    /// This lives in the status line, not under the coordinates: it answers the
    /// same question the status line does — what the next click will act on.
    pub(crate) fn hover_hint(&self, ui: &mut egui::Ui) {
        if let Some(snap) = self.cursor.snap
            && let Some(layer) = self.board.layers.get(snap.hit.layer)
            && let Some(object) = layer.objects.get(snap.hit.object)
        {
            let kind = match snap.kind {
                SnapKind::Vertex => self.localizer.tr("snap-vertex"),
                SnapKind::Edge => self.localizer.tr("snap-edge"),
            };
            let name = if object.aperture == 0 {
                kind
            } else {
                format!("D{} · {kind}", object.aperture)
            };
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(name)
                    .size(12.0)
                    .color(self.theme.accent()),
            )
            .on_hover_text(format!(
                "{} · {} · {}",
                layer.name,
                layer_kind_name(&self.localizer, layer.kind()),
                object_kind_name(&self.localizer, object.kind)
            ));
        }
        if let Some((position, total)) = self.pick_cycle.position()
            && self
                .cursor
                .raw
                .is_some_and(|raw| self.pick_cycle.is_same(raw, *self.camera))
        {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!("{position}/{total}"))
                    .size(12.0)
                    .monospace()
                    .color(self.theme.text_secondary()),
            );
        }
    }
}
