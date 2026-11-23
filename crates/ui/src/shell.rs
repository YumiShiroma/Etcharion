//! Shell state transitions: rebuilds, jobs, layout heights and chrome frames.
//!
//! `lib.rs` keeps the types and `new`; everything that mutates or measures the
//! shell after construction lives here.

use std::time::{Duration, Instant};

use super::*;

impl Shell {
    /// Rebuilds the layer rows from the board, keeping visibility by name.
    pub(crate) fn rebuild_layers(&mut self) {
        let previous = self
            .layers
            .iter()
            .map(|layer| (layer.name.clone(), layer.visible))
            .collect::<std::collections::BTreeMap<_, _>>();

        self.layers = self
            .board
            .layers
            .iter()
            .map(|layer| {
                let visible = previous
                    .get(&layer.name)
                    .copied()
                    .unwrap_or_else(|| layer_row::default_visibility(layer.kind()));
                LayerRow::for_layer(layer, visible)
            })
            .collect();
        // The filter follows the stack: a new layer is pickable until the user
        // says otherwise, a removed one loses its flag.
        self.filter.layers.resize(self.layers.len(), true);
    }

    /// Applies the layer switches the layout remembers, by name.
    ///
    /// A row the file does not name keeps the switch its kind and the session
    /// gave it, so a board with new layers opens on their defaults.
    pub(crate) fn apply_layer_visibility(&mut self) {
        layer_row::apply_visibility(&mut self.layers, &self.layout.layer_visibility);
    }

    /// Records every row's switch, by name, so the next start agrees.
    ///
    /// Only a switch the user made is recorded: DFM's temporary isolate and
    /// its restore are a view of a finding, not a setting.
    pub(crate) fn remember_layer_visibility(&mut self) {
        self.layout.layer_visibility = layer_row::remember_visibility(&self.layers);
    }

    /// Recomputes which net each object is on for the board in front.
    ///
    /// The frame calls this once, but a load, a document switch and a panel
    /// build call it as well: the panels drawn later in that same frame must not
    /// show the previous board's nets. Both caches key on the board itself, so a
    /// second call for the same board costs nothing.
    pub(crate) fn refresh_nets(&mut self) {
        self.net_cache.refresh(&self.board);
        self.net_report.refresh(&self.board);
    }

    /// Rebuilds the scene, the pick index and the GPU buffers after an edit.
    pub(crate) fn rebuild(&mut self) {
        self.scene = Scene::build_with(&self.board, &self.ui.drill.hidden);
        let gpu = BoardGpu::new(
            &self.render_state.device,
            &self.render_state.queue,
            self.render_state.target_format,
            &self.scene,
        );
        self.buffers = Some(gpu.buffers());
        self.frame.bounds = gpu.bounds();
        self.frame.objects = self.board.object_count();
        self.index = PickIndex::build(&self.board);
        self.rebuild_layers();
        if let Ok(mut pending) = self.pending_gpu.lock() {
            *pending = Some(gpu);
        }
        self.refresh_overlay();
    }

    /// Whether a colour change belongs to the step the current press opened.
    ///
    /// A picker reports a change on every frame of a drag, so the frames of one
    /// press fold into one undo step; the step closes as soon as the pointer is
    /// up, which keeps two separate recolours two steps.
    pub(crate) fn colour_coalesce(&mut self, ui: &egui::Ui) -> bool {
        let down = ui.input(|input| input.pointer.any_down());
        if !down {
            self.ui.colour_step_open = false;
        }
        down && self.ui.colour_step_open
    }

    /// Applies new colours to layers as one history step and one repaint each.
    ///
    /// A colour is not geometry: the scene keeps its vertices and only their
    /// colour words move, the pick index does not describe colour at all, and
    /// the board revision — the key of every per-board cache — does not move,
    /// so nothing is extracted, rebuilt or re-run for a hue. `coalesce` folds
    /// the frames of a picker drag into the step it began.
    pub(crate) fn apply_layer_colours(
        &mut self,
        edits: &[(usize, etcharion_model::LayerColors)],
        coalesce: bool,
    ) {
        if edits.is_empty() {
            return;
        }
        if !self
            .board
            .recolour_layers(&mut self.history, edits, coalesce)
        {
            return;
        }
        self.ui.colour_step_open = true;
        for &(layer, _) in edits {
            self.recolour(layer);
        }
    }

    /// Repaints one layer after a colour change.
    ///
    /// The cached scene is patched and that layer's vertices are rewritten where
    /// they already are on the GPU; no pipeline, scene or pick index is built,
    /// because a colour is a property of the eye, not of the copper.
    pub(crate) fn recolour(&mut self, layer: usize) {
        let Some(model) = self.board.layers.get(layer) else {
            return;
        };
        let (flash, draw) = (model.colors.flash, model.colors.draw);
        self.scene.recolour(layer, linear(flash), linear(draw));
        if let Some(buffers) = &self.buffers {
            buffers.recolour(&self.render_state.queue, &self.scene, layer);
        }
    }

    /// Arms a command for the objects the user is about to pick.
    ///
    /// The tool comes first: arming switches to the select tool and clears any
    /// move in progress, so the next clicks add objects to the command's set
    /// instead of starting something else.
    pub(crate) fn arm_pending(&mut self, command: Pending) {
        if self.panel_read_only() {
            return;
        }
        // A command replaces a draw gesture: two owners of the next click would
        // make the right button ambiguous. Placement, text, the object cut and
        // an origin pick own clicks the same way, so a command leaves them too:
        // a stale arm would swallow the marks the command is waiting for.
        self.leave_trace();
        self.leave_polygon();
        self.leave_round();
        self.leave_flash_place();
        self.leave_trim();
        if let Pending::Trim(mode) = command {
            // Arming stores the mode the tool will run and drops any line end
            // the previous gesture had collected.
            self.ui.trim.switch(mode);
        }
        if self.text_armed() {
            self.leave_text_tool();
        }
        self.leave_trim_object();
        self.origins_ui.pending = None;
        self.cancel_move();
        self.tool_mode = ToolMode::Select;
        // The command comes before its objects: whatever was selected before
        // the command was chosen belongs to the previous task, not this one.
        // The route is the one decision every entry point shares, and it hands
        // back an empty collection by construction.
        let route = commands::route(command.into(), self.picks());
        debug_assert_eq!(route.pending, command);
        self.clear_selection();
        let (primary, multi) = route.picks.into_selection();
        self.selection = primary;
        self.multi_selection = multi;
        if command == Pending::Align {
            self.ui.align.reference_object = None;
            self.ui.align.source_object = None;
        }
        self.pending = Some(command);
    }

    /// Routes a command from any entry point through the one arming decision.
    pub(crate) fn arm_command(&mut self, command: Command) {
        self.arm_pending(command.pending());
    }

    /// Arms the move tool: its objects are picked or boxed after the tool.
    pub(crate) fn arm_move(&mut self) {
        if self.panel_read_only() {
            return;
        }
        self.pending = None;
        self.leave_trace();
        self.leave_polygon();
        self.leave_round();
        self.clear_selection();
        self.cursor.move_mode = true;
        self.tool_mode = ToolMode::Select;
    }

    /// Runs the command that was waiting for its objects.
    ///
    /// Called when the right button confirms the picks, never on a single pick:
    /// a command that needs several objects must not fire after the first one.
    pub(crate) fn apply_pending(&mut self) {
        let Some(command) = self.pending else {
            return;
        };
        // Alignment counts its own picks: one object per layer, and the right
        // button only confirms when both are there.
        if command == Pending::Align && !self.align_ready() {
            self.saved = Some(self.localizer.tr("align-pick-more"));
            return;
        }
        // A trim line needs both clicks before the right button can apply it;
        // one end stays armed so the missing click can still land.
        if command == Pending::Trim(TrimMode::Line) && !self.trim_ready() {
            self.saved = Some(self.localizer.tr("trim-needs-two"));
            return;
        }
        if let Some(key) = commands::refusal(command, self.selection_count()) {
            self.saved = Some(self.localizer.tr(key));
            return;
        }
        self.pending = None;
        match command {
            Pending::Copy => self.copy_selected(),
            Pending::Rotate(degrees) => self.edit_selected(EditAction::Rotate(degrees), 0.0),
            Pending::MirrorX => self.edit_selected(EditAction::MirrorX, 0.0),
            Pending::MirrorY => self.edit_selected(EditAction::MirrorY, 0.0),
            Pending::Delete => {
                self.delete_selected_objects();
            }
            Pending::DrawFlash => self.draw_selection_to_flash(),
            Pending::Oversize => self.apply_oversize(),
            Pending::Align => self.apply_align(),
            Pending::QuickPart => self.begin_quick_part(),
            Pending::Connect => self.open_connect_repair(),
            Pending::Net => self.open_net_repair(),
            Pending::Via => self.open_via_repair(),
            Pending::Trim(TrimMode::Object) => self.open_cut_repair(),
            Pending::Trim(TrimMode::Line) => self.apply_trim_line(),
        }
    }

    /// How many objects the collection holds, primary included.
    pub(crate) fn selection_count(&self) -> usize {
        self.picks().count()
    }

    /// Applies an edit command to the collected objects, as one undo step.
    ///
    /// This is the apply step, not an entry point: only [`Self::apply_pending`]
    /// calls it, after the operator has picked the objects and confirmed them.
    /// Nudge and widen are the exceptions — they adjust whatever the operator
    /// has already collected, like a property field, and have no arm of their
    /// own.
    pub(crate) fn edit_selected(&mut self, action: EditAction, amount: f32) {
        if self.panel_read_only() {
            return;
        }
        let targets = self.selection_list();
        let Some(&(layer, object)) = targets.first() else {
            // Command first, objects second: remember it for the next pick.
            let pending = match action {
                EditAction::Rotate(degrees) => Some(Pending::Rotate(degrees)),
                EditAction::MirrorX => Some(Pending::MirrorX),
                EditAction::MirrorY => Some(Pending::MirrorY),
                EditAction::Nudge(..) | EditAction::Widen(_) => None,
            };
            if let Some(pending) = pending {
                self.arm_pending(pending);
            }
            return;
        };
        // Rotate and mirror turn around the space origin, the point the user
        // sets in Origins, not around the selection: a group keeps its place
        // relative to the board datum when it is rotated or flipped.
        let pivot = self.board.origins.space();
        let step = (f64::from(amount) * 1_000_000.0) as i64;

        let result = match action {
            EditAction::Rotate(degrees) => etcharion_ops::rotate_many(
                &mut self.board,
                &mut self.history,
                &targets,
                pivot,
                degrees,
            ),
            EditAction::MirrorX => etcharion_ops::mirror_many(
                &mut self.board,
                &mut self.history,
                &targets,
                pivot,
                false,
            ),
            EditAction::MirrorY => etcharion_ops::mirror_many(
                &mut self.board,
                &mut self.history,
                &targets,
                pivot,
                true,
            ),
            EditAction::Nudge(dx, dy) => etcharion_ops::translate_many(
                &mut self.board,
                &mut self.history,
                &targets,
                etcharion_model::Nm::new((f64::from(dx) * 1_000_000.0) as i64),
                etcharion_model::Nm::new((f64::from(dy) * 1_000_000.0) as i64),
            ),
            EditAction::Widen(sign) => {
                let width = self.board.layers[layer].objects[object].width;
                let next =
                    etcharion_model::Nm::new((width.get() + i64::from(sign) * step).max(1_000));
                etcharion_ops::set_width(&mut self.board, &mut self.history, layer, &[object], next)
            }
        };

        if result.is_ok() {
            self.rebuild();
        }
    }

    /// Turns the selected traces and regions into flashes of their apertures.
    ///
    /// One commit per layer: the command is per layer by nature, and a selection
    /// that spans layers is rare.
    pub(crate) fn draw_selection_to_flash(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let targets = self.selection_list();
        let changed =
            crate::draw::commit_flash(&mut self.board, &mut self.history, &targets).unwrap_or(0);
        if changed > 0 {
            self.selection = None;
            self.multi_selection.clear();
            self.rebuild();
            self.saved = Some(format!("{changed} → flash"));
        } else {
            // A region builds an aperture from its outline; a line needs one
            // already, and this selection had nothing convertible.
            self.saved = Some(self.localizer.tr("status-draw-flash-none"));
        }
    }

    /// Duplicates the selected object in place and selects the copy.
    pub(crate) fn copy_selected(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let Some((layer, object)) = self.selection_targets() else {
            self.arm_pending(Pending::Copy);
            return;
        };
        if let Ok(copy) =
            etcharion_ops::duplicate(&mut self.board, &mut self.history, layer, object)
        {
            self.selection = Some(Hit {
                layer,
                object: copy,
            });
            self.multi_selection.clear();
            self.cursor.move_mode = true;
            self.tool_mode = ToolMode::Select;
            self.rebuild();
            self.saved = Some(self.localizer.tr("status-copied"));
        }
    }

    /// The current selection, primary first and without duplicates.
    pub(crate) fn selected_hits(&self) -> Vec<Hit> {
        self.picks().hits()
    }

    /// Findings that pass the checklist's filter and search, in report order.
    pub(crate) fn filtered_findings(&self) -> Vec<usize> {
        let Some(report) = self.dfm.as_ref() else {
            return Vec::new();
        };
        let needle = self.ui.dfm.search.trim().to_lowercase();
        let filter = self.dfm_filter;
        let text = &self.ui.dfm.search_text;
        report
            .findings
            .iter()
            .enumerate()
            .filter(|(_, finding)| filter.is_none_or(|severity| finding.severity == severity))
            .filter(|(index, _)| {
                needle.is_empty()
                    || text
                        .get(*index)
                        .is_some_and(|haystack| haystack.contains(&needle))
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Installs a DFM report, with the search text its findings are looked up
    /// by. The text belongs to the report, so it is built here and never
    /// rebuilt while the report stays in force.
    pub(crate) fn set_dfm(&mut self, report: Option<etcharion_dfm::Report>) {
        self.ui.dfm.search_text = report.as_ref().map(finding_search_text).unwrap_or_default();
        self.ui.dfm.report_epoch = self.ui.dfm.report_epoch.wrapping_add(1);
        // A report that is gone has no key; an arriving one brought its own.
        self.ui.dfm.report_key = self.ui.dfm.report_key.filter(|_| report.is_some());
        self.dfm = report;
    }

    /// Centres the camera on a point without changing the zoom.
    pub(crate) fn focus_point(&mut self, point: etcharion_model::Point) {
        self.camera.centre = [point.x.get() as f32 / 1e6, point.y.get() as f32 / 1e6];
        self.frame.needs_fit = false;
        self.refresh_overlay();
    }

    /// Arms the pointer warp for the rest of the session after a gesture.
    ///
    /// Only a button or the wheel counts. A pointer move does not: a
    /// compositor delivers one when it maps the window and puts the pointer
    /// inside it, and arming on that would arm the warp before the owner has
    /// touched anything.
    pub(crate) fn note_pointer_gesture(&mut self, ctx: &egui::Context) {
        let gesture = ctx.input(|input| pointer::arms_warp(&input.events, self.frame.frames));
        self.cursor.warp_armed |= gesture;
    }

    /// Forgets a pending warp and waits for the next gesture after a load.
    ///
    /// A board that arrives replaces everything the previous one put on screen,
    /// and a warp asked for there must not follow the pointer onto the new one.
    pub(crate) fn disarm_warp(&mut self) {
        self.cursor.warp_pending = None;
        self.cursor.warp_armed = false;
    }

    /// Decides whether the pointer warp asked for last frame may go, and sends it.
    ///
    /// The pointer belongs to the owner until a gesture asks for it, and even
    /// then only the board may receive it. Four things are checked here, and
    /// nothing is sent before all of them hold: the pointer is in the window,
    /// it is over the stage rect the shell computed rather than over a panel,
    /// dock or window, the point the request aims at is on the canvas, and the
    /// gesture and warm-up rules of `pointer::should_warp` allow it. A request
    /// that fails is dropped, so a refusal costs the gesture nothing.
    ///
    /// The layer under the pointer names the owner because the board is painted
    /// on the background layer and every panel is an `Area` above it. The warp
    /// itself is sent from here rather than by `goto`: a command sent beside
    /// the guard is a command the guard never saw.
    pub(crate) fn settle_warp(&mut self, ctx: &egui::Context) {
        let Some(target) = self.cursor.warp_pending.take() else {
            return;
        };
        let pointer = ctx.input(|input| input.pointer.hover_pos());
        let Some(pointer) = pointer else {
            return;
        };
        let over_panel = ctx
            .layer_id_at(pointer)
            .is_some_and(|layer| pointer::is_interface_layer(layer.order));
        let in_stage = self.frame.fit_target.contains(pointer);
        let over_canvas = self
            .cursor
            .canvas
            .is_some_and(|rect| rect.contains(egui::pos2(target[0], target[1])));
        if !pointer::should_warp(
            self.cursor.warp_armed,
            true,
            over_canvas,
            in_stage,
            over_panel,
            self.frame.frames,
        ) {
            return;
        }
        let arrived = (pointer.x - target[0]).abs() <= 4.0 && (pointer.y - target[1]).abs() <= 4.0;
        // On Wayland the portable request is refused by protocol, so a wlroots
        // helper does the move; Windows, macOS and X11 honour the request
        // themselves and must not have a second process nudging the pointer.
        if pointer::needs_helper(pointer::is_wayland(), true, arrived) {
            self.warp_through_helper(ctx, pointer, target);
        } else if !arrived {
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorPosition(egui::pos2(
                target[0], target[1],
            )));
        }
    }

    /// Asks a `wlrctl` or `ydotool` helper to move the pointer to `target`.
    ///
    /// `wlrctl pointer move` takes a displacement, and a displacement needs no
    /// window origin: both numbers are in the same space, so their difference is
    /// what moves the pointer from where it is to the target.
    fn warp_through_helper(&mut self, ctx: &egui::Context, pointer: egui::Pos2, target: [f32; 2]) {
        let scale = ctx.pixels_per_point();
        let delta = [
            (target[0] - pointer.x) * scale,
            (target[1] - pointer.y) * scale,
        ];
        match pointer::warp(delta) {
            Ok(tool) => {
                self.saved = Some(format!(
                    "{}: {tool}",
                    self.localizer.tr("status-warp-helper")
                ))
            }
            Err(reason) => {
                self.saved = Some(format!(
                    "{}: {reason}",
                    self.localizer.tr("status-warp-blocked")
                ));
            }
        }
    }

    /// Puts the cursor on a world point and leaves the warp request for the shell.
    ///
    /// The camera centres on the point, so it lands in the middle of the view
    /// and the pointer has an obvious place to arrive at. Nothing is sent from
    /// here: `settle_warp` reads the request one frame later and refuses it
    /// while the pointer is over a panel or off the stage, so the guards cover
    /// the warp itself and not a helper beside it.
    pub(crate) fn goto(&mut self, world: [f32; 2], ctx: &egui::Context) {
        // A coordinate asked for is a coordinate looked at: the camera centres on
        // it, so the point lands in the middle of the view and the pointer has an
        // obvious place to arrive at. Keeping the view still would leave the
        // target somewhere at the edge, or off screen.
        self.camera.centre = world;
        self.refresh_overlay();
        let rect = ctx.content_rect();
        let view = crate::view::View::new(*self.camera, rect, self.editors.ppp);
        let point = view.screen(world);
        self.cursor.world = Some(world);
        self.cursor.snap = None;
        self.cursor.warp_pending = self.cursor.warp_armed.then_some([point.x, point.y]);
    }

    /// Focuses one finding: its layer alone, the camera on the spot, and the
    /// rule's other findings marked on the board.
    pub(crate) fn locate_finding(&mut self, index: usize) {
        let Some(report) = self.dfm.as_ref() else {
            return;
        };
        let Some(finding) = report.findings.get(index) else {
            return;
        };
        let layer = finding.layer.clone();
        let rule = finding.rule.clone();
        let first = finding.sites.first();
        let position = first.map_or(
            [
                finding.position_nm[0] as f32 / 1e6,
                finding.position_nm[1] as f32 / 1e6,
            ],
            |site| {
                [
                    site.position_nm[0] as f32 / 1e6,
                    site.position_nm[1] as f32 / 1e6,
                ]
            },
        );
        if self.mode != Mode::Dfm {
            // The data dock lists findings in every mode; only DFM isolates the
            // layer and marks the rule, the rest just look at the spot.
            self.camera.centre = position;
            self.camera.scale = (self.frame.fit_scale * 10.0).max(1.0);
            self.selected_finding = Some(index);
            return;
        }
        if self.ui.dfm.hidden_before.is_none() {
            self.ui.dfm.hidden_before = Some(self.layers.iter().map(|row| row.visible).collect());
        }
        if let Some(target) = self.board.layers.iter().position(|row| row.name == layer) {
            for (position, row) in self.layers.iter_mut().enumerate() {
                // The outline stays: without it there is no edge to measure the
                // finding against.
                let outline = self
                    .board
                    .layers
                    .get(position)
                    .is_some_and(|layer| layer.kind() == LayerKind::Outline);
                row.visible = position == target || outline;
            }
        }
        self.camera.centre = position;
        self.camera.scale = (self.frame.fit_scale * 10.0).max(1.0);
        self.selection = None;
        self.multi_selection.clear();
        self.selected_finding = Some(index);
        self.ui.dfm.open_rule = Some(rule);
        self.ui.dfm.locate = Some(index);
        self.ui.dfm.site = 0;
        self.refresh_overlay();
    }

    /// Ends the focus and gives the hidden layers back.
    pub(crate) fn leave_locate(&mut self) {
        if let Some(saved) = self.ui.dfm.hidden_before.take() {
            for (row, visible) in self.layers.iter_mut().zip(saved) {
                row.visible = visible;
            }
        }
        self.ui.dfm.locate = None;
        self.refresh_overlay();
    }

    /// Moves to the next or previous spot inside the located finding.
    pub(crate) fn step_site(&mut self, delta: isize) -> bool {
        let Some(index) = self.ui.dfm.locate else {
            return false;
        };
        let Some(finding) = self
            .dfm
            .as_ref()
            .and_then(|report| report.findings.get(index))
        else {
            return false;
        };
        let count = finding.sites.len();
        if count < 2 {
            return false;
        }
        let next = if delta < 0 {
            (self.ui.dfm.site + count - 1) % count
        } else {
            (self.ui.dfm.site + 1) % count
        };
        self.ui.dfm.site = next;
        let site = &finding.sites[next];
        self.camera.centre = [
            site.position_nm[0] as f32 / 1e6,
            site.position_nm[1] as f32 / 1e6,
        ];
        true
    }

    /// Moves to the next or previous finding in the filtered list.
    pub(crate) fn step_finding(&mut self, delta: isize) {
        let list = self.filtered_findings();
        if list.is_empty() {
            return;
        }
        let current = self
            .ui
            .dfm
            .locate
            .or(self.selected_finding)
            .and_then(|index| list.iter().position(|other| *other == index));
        let position = match (current, delta < 0) {
            (Some(at), false) => (at + 1) % list.len(),
            (Some(at), true) => (at + list.len() - 1) % list.len(),
            (None, false) => 0,
            (None, true) => list.len() - 1,
        };
        self.locate_finding(list[position]);
    }

    /// The name waivers are filed under: the board part of the window title.
    pub(crate) fn board_key(&self) -> String {
        self.title
            .split_once("— ")
            .map_or_else(|| "board".to_owned(), |(_, name)| name.trim().to_owned())
    }

    /// Reloads the saved waivers when the open board changes.
    ///
    /// Waivers belong to a board, so switching boards must not carry one board's
    /// decisions into another; the report on screen is re-marked at the same
    /// time so a waiver that does not apply stops looking accepted.
    pub(crate) fn sync_waivers(&mut self) {
        if !std::mem::take(&mut self.ui.dfm.book_loaded) {
            self.ui.waiver_book = waiver_book::WaiverBook::load();
        }
        // The title and the layer-name hash are read by the book alone, and both
        // can only move when the board does: a load or a document switch gives a
        // new identity, a rename bumps the revision. The cheap test is therefore
        // the board itself, not two strings rebuilt to compare against the last
        // ones.
        let key = (self.board.identity(), self.board.revision());
        if self.ui.dfm.waiver_key == Some(key) {
            return;
        }
        let name = self.board_key();
        let signature = crate::waiver_book::board_signature(&self.board);
        self.ui.dfm.waiver_key = Some(key);
        self.ui.dfm.board = name.clone();
        self.ui.dfm.signature = signature.clone();
        self.ui.dfm.waivers = self.ui.waiver_book.resolve(&signature, &name);
        if let Some(report) = &mut self.dfm {
            report.waived.clear();
            report.apply_waivers(&self.ui.dfm.waivers);
        }
    }

    /// Forgets the waivers accepted on this board.
    pub(crate) fn clear_waivers(&mut self) {
        let board = self.ui.dfm.board.clone();
        let signature = self.ui.dfm.signature.clone();
        self.ui.dfm.waivers.clear();
        self.ui.waiver_book.clear_board(&signature, &board);
        if let Some(report) = &mut self.dfm {
            report.waived.clear();
        }
        self.ui.dfm.waiver_open = false;
        self.saved = Some(self.localizer.tr("dfm-waivers-cleared"));
    }

    /// Selects the top layer of one kind and makes it visible and pickable.
    pub(crate) fn focus_layer_kind(&mut self, kind: LayerKind) {
        let index = self
            .board
            .layers
            .iter()
            .enumerate()
            .find(|(_, layer)| {
                layer.kind() == kind && layer.side == etcharion_model::LayerSide::Top
            })
            .or_else(|| {
                self.board
                    .layers
                    .iter()
                    .enumerate()
                    .find(|(_, layer)| layer.kind() == kind)
            })
            .map(|(index, _)| index);
        let Some(index) = index else {
            return;
        };
        self.active_layer = Some(index);
        if let Some(row) = self.layers.get_mut(index) {
            row.visible = true;
        }
        if let Some(allowed) = self.filter.layers.get_mut(index) {
            *allowed = true;
        }
        self.remember_layer_visibility();
        let name = self
            .board
            .layers
            .get(index)
            .map_or_else(String::new, |layer| layer.name.clone());
        self.saved = Some(format!(
            "{}: {name}",
            crate::object_info::layer_kind_name(&self.localizer, kind)
        ));
    }

    /// Runs the default DFM profile and opens the findings list.
    pub(crate) fn run_dfm(&mut self) {
        // A report describes the source board; the panel is a derived document
        // and is not checked.
        if self.ui.documents.active == crate::documents::DocumentId::Panel {
            self.set_mode(Mode::Dfm);
        }
        // DFM mode has the issue list in its own panel; the floating window is
        // for CAM and the other modes.
        self.menus.show_dfm = self.mode != Mode::Dfm;
        self.start_job(JobKind::Dfm);
    }

    /// Extracts connectivity in the background.
    pub(crate) fn extract_nets(&mut self) {
        self.start_job(JobKind::Nets);
    }

    /// Starts one background job unless another is already running.
    ///
    /// The board is cloned for the worker. That clone is the temporary price of
    /// not having the columnar snapshot the architecture intends; it is still
    /// far cheaper than blocking the render thread for the whole extraction.
    pub(crate) fn start_job(&mut self, kind: JobKind) {
        if self.frame.job_rx.is_some() {
            // Clicking Extract and then Run used to drop the run silently and
            // leave the old report on screen; the second request waits instead.
            self.ui.dfm.queued_job = Some(kind);
            self.saved = Some(self.localizer.tr("job-queued"));
            return;
        }
        let board = self.board.snapshot();
        let profile = if kind == JobKind::Dfm {
            match self.current_profile() {
                Some(profile) => Some(profile),
                None => {
                    self.saved = Some(self.localizer.tr("dfm-profile-missing"));
                    return;
                }
            }
        } else {
            None
        };
        let (tx, rx) = crossbeam_channel::bounded(1);
        let spawned = std::thread::Builder::new()
            .name(match kind {
                JobKind::Dfm => "dfm".to_owned(),
                JobKind::Nets => "netlist".to_owned(),
            })
            .spawn(move || {
                // A rule that panics must not look like a worker that walked
                // off: the message reaches the status line, and the UI lives.
                let work = std::panic::AssertUnwindSafe(|| match (kind, profile) {
                    (JobKind::Dfm, Some(profile)) => {
                        let netlist = etcharion_netlist::extract(&board);
                        let nets = netlist.net_map();
                        JobResult::Dfm(etcharion_dfm::run_with_nets(&board, &profile, Some(&nets)))
                    }
                    (JobKind::Dfm, None) => JobResult::Failed("DFM profile is missing".to_owned()),
                    (JobKind::Nets, _) => {
                        let netlist = etcharion_netlist::extract(&board);
                        JobResult::Nets {
                            count: netlist.nets.len(),
                            objects: netlist.connected_objects(),
                        }
                    }
                });
                let result = std::panic::catch_unwind(work).unwrap_or_else(|payload| {
                    let message = payload
                        .downcast_ref::<&str>()
                        .map(|text| (*text).to_owned())
                        .or_else(|| payload.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "unknown panic".to_owned());
                    JobResult::Failed(format!("worker panicked: {message}"))
                });
                let _ = tx.send(result);
            });
        match spawned {
            Ok(_) => {
                self.frame.job = Some(kind);
                self.frame.job_started = Some(Instant::now());
                self.frame.job_key = Some(self.board.key());
                self.frame.job_rx = Some(rx);
            }
            Err(error) => self.saved = Some(format!("job: {error}")),
        }
    }

    /// Delivers a finished job and schedules the next poll while one is busy.
    pub(crate) fn poll_jobs(&mut self, ctx: &egui::Context) {
        let result = self.frame.job_rx.as_ref().map(|rx| rx.try_recv());
        match result {
            Some(Ok(JobResult::Dfm(mut report))) => {
                report.apply_waivers(&self.ui.dfm.waivers);
                // The key comes from the job, not from the board in front: an
                // edit while the worker ran keeps the findings stale.
                self.ui.dfm.report_key = self.frame.job_key;
                self.leave_locate();
                self.ui.dfm.open_rule = report.findings.first().map(|first| first.rule.clone());
                self.set_dfm(Some(report));
                self.selected_finding = Some(0);
                self.finish_job();
            }
            Some(Ok(JobResult::Nets { count, objects })) => {
                self.nets = Some(count);
                self.saved = Some(format!("{count} nets · {objects} objects"));
                self.finish_job();
            }
            Some(Ok(JobResult::Failed(message))) => {
                self.saved = Some(format!("job: {message}"));
                self.finish_job();
            }
            Some(Err(crossbeam_channel::TryRecvError::Empty)) => {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            Some(Err(crossbeam_channel::TryRecvError::Disconnected)) => {
                self.saved = Some("job: worker stopped without a result".to_owned());
                self.finish_job();
            }
            None => {}
        }
    }

    pub(crate) fn finish_job(&mut self) {
        self.frame.job_rx = None;
        self.frame.job = None;
        self.frame.job_started = None;
        self.frame.job_key = None;
        if let Some(next) = self.ui.dfm.queued_job.take() {
            self.start_job(next);
        }
    }
    /// Estimated height of the left stack for the current mode and content.
    pub(crate) fn left_height(&self, stage_height: f32, gap: f32, status_height: f32) -> f32 {
        // One lowercased needle per frame; each row keeps its own lowercased
        // name, so the search never touches the layer text itself.
        let needle = self.filters.layer.trim().to_lowercase();
        let filtered = |layer: &LayerRow| needle.is_empty() || layer.name_lower.contains(&needle);
        let wanted = match self.mode {
            Mode::Cam => {
                // The table is flat now: one line per layer, no group headings,
                // so the estimate is the header, the filter and the rows.
                let rows = self.layers.iter().filter(|layer| filtered(layer)).count();
                16.0 + 34.0 + 30.0 + rows as f32 * 26.0 + 10.0
            }
            // DFM owns the column down to Coords: a content-sized card left a
            // hole between it and the coordinates, which read as a broken stack.
            Mode::Dfm => (stage_height - gap - status_height).max(140.0),
            Mode::Panelize => crate::panels::PANEL_HEIGHT,
            // Stencil owns the column down to Coords like DFM: the settings
            // sit at the top and the four-layer list needs the rest.
            Mode::Stencil => (stage_height - gap - status_height).max(200.0),
        };
        // The layer list never asks for the space the status block owns.
        wanted.clamp(140.0, (stage_height - gap - status_height).max(140.0))
    }
    /// The opaque console frame every panel uses.
    pub(crate) fn panel_frame(&self) -> egui::Frame {
        egui::Frame::NONE
            .fill(self.theme.panel())
            .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
            .corner_radius(egui::CornerRadius::same(7))
            .inner_margin(egui::Margin::same(8))
            .shadow(egui::epaint::Shadow {
                offset: [0, 18],
                blur: 40,
                spread: 2,
                color: egui::Color32::from_black_alpha(110),
            })
    }
    /// The top bar frame: the same surface, with symmetric side padding.
    pub(crate) fn topbar_frame(&self) -> egui::Frame {
        self.panel_frame()
            .inner_margin(egui::Margin::symmetric(16, 0))
    }
    /// The tool-options strip: the panel surface with short vertical padding.
    pub(crate) fn strip_frame(&self) -> egui::Frame {
        self.panel_frame()
            .inner_margin(egui::Margin::symmetric(12, 3))
    }
    /// The keys a row prints for an action, empty when the action has none.
    pub(crate) fn shortcut_hint(&self, shortcut: crate::shortcuts::Shortcut) -> Option<String> {
        let text = crate::shortcuts::label(shortcut, &self.layout.shortcut_overrides);
        (!text.is_empty()).then_some(text)
    }

    /// The same, for a row that may have no binding at all.
    pub(crate) fn shortcut_hint_or_blank(
        &self,
        shortcut: Option<crate::shortcuts::Shortcut>,
    ) -> String {
        shortcut
            .and_then(|shortcut| self.shortcut_hint(shortcut))
            .unwrap_or_default()
    }

    /// An uppercase panel title with a right-aligned count.
    pub(crate) fn panel_header(&self, ui: &mut egui::Ui, key: &str, meta: &str) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(self.localizer.tr(key).to_uppercase())
                    .size(10.5)
                    .color(self.theme.text_tertiary()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !meta.is_empty() {
                    ui.label(
                        egui::RichText::new(meta)
                            .size(9.5)
                            .color(self.theme.text_tertiary()),
                    );
                }
            });
        });
        ui.separator();
    }
    /// First visible copper layer, or the first copper layer at all.
    pub(crate) fn target_layer(&self) -> Option<usize> {
        if let Some(index) = self.active_layer
            && index < self.board.layers.len()
        {
            return Some(index);
        }
        self.layers
            .iter()
            .position(|layer| layer.kind() == LayerKind::Copper && layer.visible)
            .or_else(|| {
                self.board
                    .layers
                    .iter()
                    .position(|layer| layer.kind() == LayerKind::Copper)
            })
    }
}

/// The text the checklist search matches a finding against, lowercased once.
///
/// It holds the same three fields, in the same order, that the search used to
/// format per finding per frame, so the same findings pass the same query.
pub(crate) fn finding_search_text(report: &etcharion_dfm::Report) -> Vec<String> {
    report
        .findings
        .iter()
        .map(|finding| {
            format!("{} {} {}", finding.rule, finding.layer, finding.message).to_lowercase()
        })
        .collect()
}
