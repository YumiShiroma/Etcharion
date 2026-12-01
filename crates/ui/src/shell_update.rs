//! The frame loop: timing, shortcuts, stage, panels and windows.
//!
//! `lib.rs` keeps the types; this module is the one trait implementation that
//! turns a frame into calls on the shell.

use std::time::{Duration, Instant};

use super::*;

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // A `--frames` run that has asked to close must not draw or count a
        // frame that arrived with the close event; the window is already going.
        if self.frame.closing {
            return;
        }
        self.handle_close_request(ui.ctx());
        self.poll_gpu(ui.ctx());
        self.poll_load();
        self.poll_write(ui.ctx());
        if self.frame.closing {
            return;
        }
        self.poll_io(ui.ctx());
        self.poll_refresh(ui.ctx());
        // A warp has to be asked for: the first button or wheel after a load is
        // what arms one, never the window opening.
        self.note_pointer_gesture(ui.ctx());
        // The selection filter asks which net an object belongs to on every
        // hover; the answers are rebuilt here, once per board and revision.
        self.refresh_nets();
        self.frame_start(ui);
        self.sync_waivers();
        if self.mode != Mode::Dfm && self.ui.dfm.locate.is_some() {
            self.leave_locate();
        }

        let ctx = ui.ctx().clone();
        let screen = ctx.content_rect();
        let pixels_per_point = ctx.pixels_per_point();
        let layout = self.layout.clone();
        let strip = self.strip_visible();
        let visible = layout.visible_rect_with(screen, true, strip);
        self.frame.fit_target = visible;
        self.editors.ppp = pixels_per_point;
        if self.frame.last_screen != Some(screen) {
            self.frame.last_screen = Some(screen);
            self.frame.needs_fit = true;
        }
        // A fit on a window the compositor has not sized yet, or on a board that
        // has not arrived, leaves a scale for nothing: wait for both.
        if self.frame.needs_fit && crate::canvas::fit_ready(self.frame.bounds, visible) {
            self.fit();
            self.frame.needs_fit = false;
        }

        // The canvas and its grid live on the background layer, under every
        // panel and under the board callback.
        {
            let painter = ctx.layer_painter(egui::LayerId::background());
            painter.rect_filled(screen, 0.0, self.theme.background());
        }

        self.canvas(ui, pixels_per_point);
        self.loading_card(&ctx, visible);
        self.writing_card(&ctx, visible);

        self.draw_stage(&ctx, screen, &layout);
        self.draw_recovery_overlay(&ctx, visible);
        self.draw_windows(&ctx);
        self.draw_unsaved_prompt(&ctx);
        self.frame_end(ui);
    }

    /// Called instead of [`Self::ui`] while eframe considers the window
    /// hidden. It still ticks the watch, so a resume is noticed and logged
    /// even when no egui pass runs, and it never requests a frame of its own:
    /// a logic pass that always asked for another would spin while hidden.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_gpu(ctx);
    }

    fn on_exit(&mut self) {
        if self.ui.documents.active == crate::documents::DocumentId::Panel {
            self.layout.panel_camera = Some(crate::documents::camera_value(*self.camera));
        }
        let write = self.layout.save();
        if let Err(error) = write {
            // The window is going: stderr is the only line left to report on.
            eprintln!("{}", self.settings_write_failed(&error));
        }
        let mut times: Vec<Duration> = self.frame.frame_times.iter().copied().collect();
        times.sort_unstable();
        let median = times
            .get(times.len() / 2)
            .copied()
            .unwrap_or(Duration::ZERO);
        let fps = if median.is_zero() {
            0.0
        } else {
            1.0 / median.as_secs_f64()
        };
        println!(
            "adapter: {}\nobjects: {}\ndrawn instances: {}\nframes: {}\nmedian frame: {:.3} ms ({:.1} fps)\nlit pixels: {}/{}\nD-code labels: {}",
            self.frame.adapter,
            self.frame.objects,
            self.frame.drawn_instances,
            self.frame.frames,
            median.as_secs_f64() * 1_000.0,
            fps,
            self.frame.lit_pixels.0,
            self.frame.lit_pixels.1,
            self.frame.labels_drawn,
        );
    }
}

impl Shell {
    /// The status-line sentence for a settings or book write that failed.
    pub(crate) fn settings_write_failed(&self, error: &str) -> String {
        self.localizer.tr_args(
            "status-settings-write-failed",
            &[("error", error.to_owned())],
        )
    }

    /// Names a refused write; a successful one leaves the line as it was.
    pub(crate) fn report_write(&mut self, write: Result<(), String>) {
        if let Err(error) = write {
            self.saved = Some(self.settings_write_failed(&error));
        }
    }

    /// Writes the layout now, for a path that closes or restarts the window.
    ///
    /// Best effort: the caller goes on, but a refused write is named on the
    /// status line instead of being dropped.
    pub(crate) fn save_layout_now(&mut self) {
        let write = self.layout.save();
        self.report_write(write);
    }
}

impl Shell {
    /// Timing, theme, jobs, dropped files and shortcuts.
    fn frame_start(&mut self, ui: &mut egui::Ui) {
        let now = Instant::now();
        self.frame.frames += 1;
        if let Some(previous) = self.frame.last_frame {
            self.frame
                .frame_times
                .push_back(now.duration_since(previous));
            // The median is read once, on exit; a viewer left open overnight
            // must not grow a sample per frame for ever.
            if self.frame.frame_times.len() > crate::shell_state::FRAME_SAMPLES {
                self.frame.frame_times.pop_front();
            }
        }
        self.frame.last_frame = Some(now);

        let scale = self.layout.ui_scale.clamp(0.8, 1.4);
        if (ui.ctx().zoom_factor() - scale).abs() > 0.001 {
            ui.ctx().set_zoom_factor(scale);
        }
        if self.applied_theme != Some(self.theme) {
            self.theme.apply(ui.ctx());
            self.applied_theme = Some(self.theme);
        }
        self.poll_jobs(ui.ctx());
        if let Some(path) = ui.ctx().input(|input| {
            input
                .raw
                .dropped_files
                .first()
                .map(|file| file.path().to_path_buf())
        }) {
            // A template dropped while the profile window is open belongs to
            // its import row; anything else opens as a board.
            if self.ui.profiles.open && crate::files::is_template_file(&path) {
                self.ui.profiles.template_path = path.display().to_string();
                self.ui.profiles.template_note = None;
            } else {
                self.open_board(path);
            }
        }
        let modifiers = ui.ctx().input(|input| input.modifiers);
        // A binding being recorded must not fire anything: the key pressed for
        // a row is the key the table is listening for, not a command.
        let keys = if self.preferences.capture.is_some() {
            crate::shortcuts::Shortcuts::default()
        } else {
            let typing = ui.ctx().egui_wants_keyboard_input();
            ui.ctx().input(|input| {
                shortcuts_with(
                    &self.layout.shortcut_overrides,
                    |key| input.key_pressed(key),
                    input.modifiers,
                    typing,
                )
            })
        };

        // Escape leaves a field before it does anything else: with the pointer
        // in a text box every shortcut is suppressed, and a key that cannot
        // leave the box leaves the operator with no keyboard at all.
        let focused = ui.ctx().memory(|memory| memory.focused());
        if focused.is_some() && keys.has(crate::shortcuts::Shortcut::CloseWindows) {
            if let Some(id) = focused {
                ui.ctx().memory_mut(|memory| memory.surrender_focus(id));
            }
        } else {
            self.apply_shortcuts(keys, modifiers);
        }
        if std::mem::take(&mut self.rebuild_request) {
            self.rebuild_gpu(ui.ctx(), "shortcut");
        }
        if std::mem::take(&mut self.launch.restart_request) {
            self.manual_restart(ui.ctx());
        }
    }

    /// The chrome, the left and right stacks, and the edge stubs.
    fn draw_stage(&mut self, ctx: &egui::Context, screen: egui::Rect, layout: &Layout) {
        let outer = layout::CHROME_MARGIN;
        let gap = layout::CHROME_GAP;
        // Every mode draws the one ribbon arrangement, the panel assembly
        // included. The options strip is part of its band: it is counted here
        // and reserved by `Layout::visible_rect_with`, so arming a tool does
        // not resize the board.
        let strip = self.strip_visible();
        let stage = egui::Rect::from_min_max(
            egui::pos2(
                screen.min.x + outer,
                screen.min.y
                    + outer
                    + layout.topbar_h
                    + gap
                    + layout.toolbar_h
                    + gap
                    + layout.strip_band(strip),
            ),
            egui::pos2(screen.max.x - outer, screen.max.y - outer),
        );
        let left_width = layout.left.effective_width();
        let right_width = layout.right.effective_width();
        self.draw_splitters(ctx, screen, stage, left_width, right_width, layout);
        self.draw_topbar(ctx, screen, layout);
        self.draw_toolbar(ctx, screen, layout);
        if strip {
            self.draw_tool_strip(ctx, screen, layout);
        }
        self.draw_left_stack(ctx, stage, left_width, layout);
        self.draw_right_stack(ctx, screen, stage, right_width, layout);
        self.edge_stub(ctx, screen, stage.min.y, true);
        self.edge_stub(ctx, screen, stage.min.y, false);
    }

    /// The two draggable dividers.
    ///
    /// A divider answers the layer stack, not its own rectangle: the layer at
    /// the pointer decides whether the strip may take the drag, so a floating
    /// window over the strip keeps the pointer it took, and a drag that
    /// crosses one is dropped instead of resizing the panel behind it. The
    /// strip itself sits on the foreground order, above the panels it borders
    /// and below every window.
    fn draw_splitters(
        &mut self,
        ctx: &egui::Context,
        screen: egui::Rect,
        stage: egui::Rect,
        left_width: f32,
        right_width: f32,
        layout: &Layout,
    ) {
        let outer = layout::CHROME_MARGIN;
        let stage_height = stage.height().max(1.0);
        let pointer = ctx.input(|input| input.pointer.hover_pos());
        let under = pointer.and_then(|pos| ctx.layer_id_at(pos));
        if !layout.left.collapsed {
            let splitter = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("split-left"));
            egui::Area::new(egui::Id::new("split-left"))
                .fixed_pos(egui::pos2(stage.min.x + left_width - 3.0, stage.min.y))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(6.0, stage_height), egui::Sense::drag());
                    let may = pointer::splitter_may_drag(under, splitter, response.dragged());
                    let lit = may && (response.hovered() || response.dragged());
                    ui.painter().rect_filled(
                        rect,
                        0.0,
                        if lit {
                            self.theme.accent_line()
                        } else {
                            egui::Color32::TRANSPARENT
                        },
                    );
                    if lit {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    if may && response.dragged() {
                        let delta = ui.ctx().input(|input| input.pointer.delta().x);
                        self.layout.left.width = (self.layout.left.width + delta)
                            .clamp(layout::SIDE_MIN, layout::SIDE_MAX);
                    }
                });
        }
        if !layout.right.collapsed {
            let splitter =
                egui::LayerId::new(egui::Order::Foreground, egui::Id::new("split-right"));
            egui::Area::new(egui::Id::new("split-right"))
                .fixed_pos(egui::pos2(
                    screen.max.x - outer - right_width - 3.0,
                    stage.min.y,
                ))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(6.0, stage_height), egui::Sense::drag());
                    let may = pointer::splitter_may_drag(under, splitter, response.dragged());
                    let lit = may && (response.hovered() || response.dragged());
                    ui.painter().rect_filled(
                        rect,
                        0.0,
                        if lit {
                            self.theme.accent_line()
                        } else {
                            egui::Color32::TRANSPARENT
                        },
                    );
                    if lit {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    if may && response.dragged() {
                        let delta = ui.ctx().input(|input| input.pointer.delta().x);
                        self.layout.right.width = (self.layout.right.width - delta)
                            .clamp(layout::SIDE_MIN, layout::SIDE_MAX);
                    }
                });
        }
    }

    /// File, Edit, Tools, View, Help and the mode chips.
    fn draw_topbar(&mut self, ctx: &egui::Context, screen: egui::Rect, layout: &Layout) {
        let outer = layout::CHROME_MARGIN;
        egui::Area::new(egui::Id::new("topbar"))
            .fixed_pos(egui::pos2(screen.min.x + outer, screen.min.y + outer))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width((screen.width() - outer * 2.0).max(1.0));
                ui.set_height(layout.topbar_h);
                self.topbar_frame().show(ui, |ui| {
                    ui.spacing_mut().button_padding = egui::vec2(10.0, 5.0);
                    self.top_bar(ui);
                });
            });
    }

    /// The tool ribbon under the top bar.
    fn draw_toolbar(&mut self, ctx: &egui::Context, screen: egui::Rect, layout: &Layout) {
        let outer = layout::CHROME_MARGIN;
        let gap = layout::CHROME_GAP;
        let panel_frame = self.panel_frame();
        // The band is the current mode's row plus its padding, centred on the
        // screen; the width preference only caps a long ribbon, and a row that
        // cannot fit is clamped to the window and scrolled by the row itself.
        let (content, padding) = self.ribbon_measurement(ctx, screen);
        let cap = match layout.toolbar_width {
            ToolbarWidth::Full | ToolbarWidth::Strip => f32::INFINITY,
            ToolbarWidth::Left | ToolbarWidth::Centered => 980.0,
        };
        let (toolbar_x, toolbar_width) =
            crate::chrome::toolbar::band_span(screen, content, padding, cap, outer);
        self.ui.toolbar_w = toolbar_width;
        if toolbar_width <= 0.0 {
            return;
        }
        egui::Area::new(egui::Id::new("toolbar"))
            .fixed_pos(egui::pos2(
                toolbar_x,
                screen.min.y + outer + layout.topbar_h + gap,
            ))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(toolbar_width);
                ui.set_height(layout.toolbar_h);
                panel_frame.show(ui, |ui| {
                    ui.set_min_width((toolbar_width - 16.0).max(1.0));
                    self.toolbar(ui);
                });
            });
    }

    /// The tool-options strip, in the band the stage already reserved.
    ///
    /// Its width is the row's own measured content width, clamped to the screen
    /// and to the layout's minimum, and it is centred on the screen. The
    /// estimate from `needed_width` is only the floor for a tool's first frame;
    /// after that the row is measured and the band follows it at once, holding
    /// its width only against sub-two-point jitter. The height is
    /// the layout's, not the row's: the stage was fitted before this frame drew
    /// it.
    fn draw_tool_strip(&mut self, ctx: &egui::Context, screen: egui::Rect, layout: &Layout) {
        let outer = layout::CHROME_MARGIN;
        let gap = layout::CHROME_GAP;
        let tool = self.armed_strip_tool();
        let estimate = tool.map_or(0.0, crate::tool_strip::needed_width);
        let previous = match (tool, self.ui.strip_measured_tool) {
            (Some(tool), Some(prev)) if prev == tool => Some((prev, self.ui.strip_applied_w)),
            _ => None,
        };
        // The character estimate is a floor only while a tool has no
        // measurement of its own; afterwards the measured row rules.
        let floor = if previous.is_some() {
            layout.strip_min_w
        } else {
            layout.strip_min_w.max(estimate)
        };
        let width = match tool {
            Some(tool) => layout::next_strip_width(
                previous,
                tool,
                self.ui.strip_measured_w,
                floor,
                screen.width(),
                outer,
            ),
            None => floor,
        };
        let (x, width) = layout::strip_span(screen, width, outer);
        let y = screen.min.y + outer + layout.topbar_h + gap + layout.toolbar_h + gap;
        let frame = self.strip_frame();
        let padding = crate::tool_strip::STRIP_PADDING;
        let mut row_w = 0.0_f32;
        egui::Area::new(egui::Id::new("tool-strip"))
            .fixed_pos(egui::pos2(x, y))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.set_height(layout.strip_h);
                frame.show(ui, |ui| {
                    // The row is a fixed band, so a row wider than the ribbon
                    // scrolls inside it instead of widening the area and
                    // shifting its centre right.
                    ui.set_width((width - padding).max(1.0));
                    egui::ScrollArea::horizontal()
                        .auto_shrink(false)
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            self.tool_strip(ui);
                            // The row's own width, before the scroll area's
                            // min width pads it out to the band.
                            row_w = ui.min_rect().width();
                            ui.set_min_width((width - padding).max(1.0));
                        });
                });
            });
        if let Some(tool) = tool {
            self.ui.strip_measured_w = row_w + padding;
            self.ui.strip_applied_w = width;
            self.ui.strip_measured_tool = Some(tool);
        }
    }

    /// The mode panel and the status panel on the left.
    fn draw_left_stack(
        &mut self,
        ctx: &egui::Context,
        stage: egui::Rect,
        left_width: f32,
        layout: &Layout,
    ) {
        let gap = layout::CHROME_GAP;
        let stage_height = stage.height().max(1.0);
        let panel_frame = self.panel_frame();
        if !layout.left.collapsed {
            // The sketch's left column: layers on top, Coords under them, and a
            // thin status line at the bottom for the armed command.
            // Both bottom bands are content-sized. The hint pays for two
            // wrapped lines and pads itself, and the card keeps every row at a
            // narrow width; a band shorter than either clipped its text on the
            // panel's bottom edge.
            let status_height = crate::panels::hint_band_height(crate::panels::HINT_MAX_LINES);
            let coords_height = 168.0_f32.max(crate::panels::card_min_height(left_width));
            let reserved = status_height + gap + coords_height;
            // Coords belongs to the bottom of the column: it sits on the hint,
            // and the layer list takes what is above it. A tall window with
            // three layers used to leave a strip of board between them.
            let stack = layout::left_stack(stage, gap, status_height, coords_height);
            let left_height = self
                .left_height(stage_height, gap, reserved)
                .min(stack.layers);
            let layers_rect =
                egui::Rect::from_min_size(stage.left_top(), egui::vec2(left_width, left_height));
            egui::Area::new(egui::Id::new("layers"))
                .fixed_pos(stage.left_top())
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    ui.set_width(left_width);
                    ui.set_height(left_height);
                    // The panel owns this rect and nothing else: a long layer
                    // list scrolls inside it instead of drawing over the
                    // status panel below.
                    ui.set_clip_rect(layers_rect);
                    panel_frame.show(ui, |ui| {
                        ui.set_min_height(left_height - 16.0);
                        match self.mode {
                            Mode::Dfm => self.dfm_panel(ui),
                            Mode::Panelize => self.panelize_panel(ui),
                            Mode::Stencil => self.stencil_panel(ui),
                            _ => self.layer_panel(ui),
                        }
                    });
                });

            let coords_y = stack.coords_y;
            let coords_rect = egui::Rect::from_min_size(
                egui::pos2(stage.min.x, coords_y),
                egui::vec2(left_width, coords_height),
            );
            egui::Area::new(egui::Id::new("coords"))
                .fixed_pos(egui::pos2(stage.min.x, coords_y))
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    ui.set_width(left_width);
                    ui.set_height(coords_height);
                    ui.set_clip_rect(coords_rect);
                    panel_frame.show(ui, |ui| {
                        ui.set_min_height(coords_height - 16.0);
                        self.coords_panel(ui);
                    });
                });

            let status_y = stack.status_y;
            let status_rect = egui::Rect::from_min_size(
                egui::pos2(stage.min.x, status_y),
                egui::vec2(left_width, status_height),
            );
            egui::Area::new(egui::Id::new("cursor"))
                .fixed_pos(egui::pos2(stage.min.x, status_y))
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    ui.set_width(left_width);
                    ui.set_height(status_height);
                    ui.set_clip_rect(status_rect);
                    panel_frame.show(ui, |ui| {
                        ui.set_min_height(status_height - 16.0);
                        // The status block is dense and will grow; it scrolls
                        // rather than drawing outside its own panel.
                        egui::ScrollArea::vertical()
                            .id_salt("status-scroll")
                            .max_height(status_height - 16.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.status_panel(ui));
                    });
                });
        }
    }

    /// Info Selected on top and, under it, the selection filter or the DFM checks.
    fn draw_right_stack(
        &mut self,
        ctx: &egui::Context,
        screen: egui::Rect,
        stage: egui::Rect,
        right_width: f32,
        layout: &Layout,
    ) {
        let outer = layout::CHROME_MARGIN;
        let gap = layout::CHROME_GAP;
        let stage_height = stage.height().max(1.0);
        let panel_frame = self.panel_frame();
        if !layout.right.collapsed {
            let right_x = screen.max.x - outer - right_width;
            // The reference dock takes half the column; the inspector gets the
            // other half and its own estimate only decides the split when the
            // window is very short.
            // The dock takes half the column and the inspector the rest, so the
            // gap between them is the standard one and neither leaves a strip of
            // bare board behind.
            // DFM's right side is the Checklist alone, as the sketch shows; the
            // other modes keep the data dock under the inspector.
            let checklist = self.mode == Mode::Dfm;
            let table_wanted = if checklist {
                0.0
            } else {
                (stage_height * 0.5).max(180.0)
            };
            let right_height = if checklist {
                stage_height
            } else {
                (stage_height - gap - table_wanted).max(160.0)
            };
            egui::Area::new(egui::Id::new("inspector"))
                .fixed_pos(egui::pos2(right_x, stage.min.y))
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    ui.set_width(right_width);
                    ui.set_max_width(right_width);
                    ui.set_height(right_height);
                    panel_frame.show(ui, |ui| {
                        ui.set_width(right_width - 18.0);
                        // The frame covers the whole half: a content-sized panel
                        // left the board showing between it and the dock below.
                        ui.set_min_height((right_height - 18.0).max(40.0));
                        if checklist {
                            // The checklist scrolls its list only: the selected
                            // finding stays pinned to the bottom of the panel.
                            ui.set_height((right_height - 18.0).max(40.0));
                            self.inspector_panel(ui);
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("inspector-scroll")
                                .max_height(right_height - 16.0)
                                .max_width(right_width - 18.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    self.inspector_panel(ui);
                                });
                        }
                    });
                });

            if checklist {
                return;
            }
            let table_y = stage.max.y - table_wanted;
            let table_height = table_wanted;
            egui::Area::new(egui::Id::new("table"))
                .fixed_pos(egui::pos2(right_x, table_y))
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    ui.set_width(right_width);
                    ui.set_max_width(right_width);
                    ui.set_height(table_height);
                    panel_frame.show(ui, |ui| {
                        ui.set_width(right_width - 18.0);
                        egui::ScrollArea::vertical()
                            .id_salt("table-scroll")
                            .max_height(table_height - 16.0)
                            .max_width(right_width - 18.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                self.data_panel(ui);
                            });
                    });
                });
        }
    }

    /// Every floating window, drawn after the chrome.
    fn draw_windows(&mut self, ctx: &egui::Context) {
        self.command_palette(ctx);
        self.file_window(ctx);
        self.preferences_window(ctx);

        if self.menus.show_help {
            self.help_window(ctx);
        }

        if self.menus.show_shortcuts {
            self.shortcuts_window(ctx);
        }

        if self.menus.show_workspaces {
            self.workspaces_window(ctx);
        }

        self.draw_tool_windows(ctx);
    }

    /// The editors and panels that open over the board, in draw order.
    fn draw_tool_windows(&mut self, ctx: &egui::Context) {
        if self.editors.aperture_state.editor_open {
            self.aperture_editor(ctx);
        }

        if self.editors.aperture_state.manager_open {
            self.aperture_library_window(ctx);
        }

        if self.editors.aperture_state.import_open {
            self.aperture_import_window(ctx);
        }

        if self.ui.stencil_paste.open {
            self.stencil_aperture_window(ctx);
        }

        if self.editors.show_footprint_editor {
            self.footprint_editor(ctx);
        }

        if self.ui.parts_open {
            self.parts_window(ctx);
        }

        if self.menus.show_stackup {
            self.stackup_window(ctx);
        }

        if self.menus.show_film {
            self.film_window(ctx);
        }

        if self.ui.oversize.open {
            self.oversize_window(ctx);
        }

        if self.ui.recognition.open {
            self.recognition_window(ctx);
        }

        if self.ui.align.open {
            self.align_window(ctx);
        }

        if self.ui.measure_ui.popup {
            self.measure_popup(ctx);
        }

        if self.ui.text.open {
            self.text_window(ctx);
        }

        if self.ui.quick.open || self.ui.quick.warning {
            self.quick_window(ctx);
        }

        if self.ui.reports.open {
            self.reports_window(ctx);
        }

        if self.ui.frames.open {
            self.frame_library_window(ctx);
        }

        if self.ui.frames.import_open {
            self.frame_import_window(ctx);
        }

        if self.ui.export.open {
            self.export_window(ctx);
        }

        if self.ui.print.open {
            self.print_window(ctx);
        }

        if self.ui.profiles.open {
            self.profile_window(ctx);
        }

        if self.ui.net.open {
            self.net_window(ctx);
        }

        if self.ui.via.open {
            self.via_window(ctx);
        }

        if self.ui.connect.open {
            self.connect_window(ctx);
        }

        if self.ui.trim_object.open {
            self.cut_window(ctx);
        }

        if self.menus.show_dfm {
            self.dfm_window(ctx);
        }

        self.about_window(ctx);
    }

    /// The card that covers the empty board while a load runs.
    fn loading_card(&mut self, ctx: &egui::Context, stage: egui::Rect) {
        let Some(path) = self.files.loader.label.clone() else {
            return;
        };
        let elapsed = self
            .files
            .loader
            .started
            .map_or(0.0, |started| started.elapsed().as_secs_f32());
        let mut cancel = false;
        let id = egui::Id::new("loading");
        egui::Area::new(id)
            // A card reports a job, it does not own the board: it hangs over
            // the canvas at the bottom of the stage, in the background order
            // that lies under every panel and window but over the board.
            .order(egui::Order::Background)
            .fixed_pos(layout::card_rect(stage, card_size(ctx, id), layout::CARD_MARGIN).min)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(self.theme.panel())
                    .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
                    .corner_radius(egui::CornerRadius::same(7))
                    .inner_margin(egui::Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_max_width((stage.width() * 0.5).max(240.0));
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(18.0));
                            ui.label(
                                egui::RichText::new(self.localizer.tr("status-loading"))
                                    .size(13.0)
                                    .color(self.theme.text()),
                            );
                        });
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(path)
                                    .size(10.0)
                                    .monospace()
                                    .color(self.theme.text_tertiary()),
                            )
                            .truncate(),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{elapsed:.0} s"))
                                    .size(10.0)
                                    .monospace()
                                    .color(self.theme.text_tertiary()),
                            );
                            if ui.button(self.localizer.tr("cancel")).clicked() {
                                cancel = true;
                            }
                        });
                    });
            });
        if cancel {
            // The thread cannot be stopped mid-parse, but its answer is no
            // longer wanted: drop the channel and free the interface.
            self.files.loader.rx = None;
            self.files.loader.label = None;
            self.files.loader.started = None;
            self.files.loader.paths.clear();
            self.files.dialog = FileDialog::None;
            self.saved = Some(self.localizer.tr("status-cancelled").to_owned());
        }
        // The spinner animates, so the empty window keeps repainting while the
        // worker reads.
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    /// The card for a write that is still running.
    fn writing_card(&mut self, ctx: &egui::Context, stage: egui::Rect) {
        let Some(progress) = self.files.writer.progress.clone() else {
            return;
        };
        let label = self.files.writer.label.clone().unwrap_or_default();
        let elapsed = self
            .files
            .writer
            .started
            .map_or(0.0, |started| started.elapsed().as_secs_f32());
        let total = progress.total();
        let done = progress.done();
        let mut cancel = false;
        let id = egui::Id::new("writing");
        egui::Area::new(id)
            // The write card used to sit in the window's top-right corner,
            // over Info selected; it belongs to the job and the stage, not to
            // the window, so it hangs at the bottom of the canvas instead.
            // The background order keeps it over the board and under every
            // panel, window and menu.
            .order(egui::Order::Background)
            .fixed_pos(layout::card_rect(stage, card_size(ctx, id), layout::CARD_MARGIN).min)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(self.theme.panel())
                    .stroke(egui::Stroke::new(1.0, self.theme.panel_stroke()))
                    .corner_radius(egui::CornerRadius::same(7))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_max_width(260.0);
                        ui.horizontal(|ui| {
                            if total == 0 {
                                ui.add(egui::Spinner::new().size(14.0));
                            }
                            ui.label(
                                egui::RichText::new(self.localizer.tr("status-writing"))
                                    .size(11.5)
                                    .color(self.theme.text()),
                            );
                        });
                        if total > 0 {
                            ui.add(
                                egui::ProgressBar::new(done as f32 / total as f32)
                                    .desired_width(230.0)
                                    .show_percentage(),
                            );
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(label)
                                    .size(9.5)
                                    .monospace()
                                    .color(self.theme.text_tertiary()),
                            )
                            .truncate(),
                        );
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{elapsed:.0} s"))
                                    .size(10.0)
                                    .monospace()
                                    .color(self.theme.text_tertiary()),
                            );
                            if total > 0 && ui.button(self.localizer.tr("cancel")).clicked() {
                                cancel = true;
                            }
                        });
                    });
            });
        if cancel {
            progress.cancel();
            self.files.writer.rx = None;
            self.files.writer.progress = None;
            self.files.writer.label = None;
            self.files.writer.started = None;
            self.saved = Some(self.localizer.tr("status-cancelled").to_owned());
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    /// Saves the layout, settles a warp and honours `--frames`.
    fn frame_end(&mut self, ui: &mut egui::Ui) {
        self.settle_warp(ui.ctx());
        self.layout.theme = self.theme.name().to_owned();
        self.layout.mode = self.mode;
        self.layout.panel_spec = self.editors.panel_spec.clone();
        if self.layout != self.persisted && self.unsaved.as_ref() != Some(&self.layout) {
            let path = crate::layout::config_path();
            let write = crate::layout_io::save_automatically(
                &self.layout,
                &mut self.persisted,
                path.as_deref(),
            );
            if let Err(error) = write {
                // `persisted` still holds the copy on disk, so the guard above
                // retries on the next edit rather than on every frame.
                self.saved = Some(self.settings_write_failed(&error));
                self.unsaved = Some(self.layout.clone());
            } else {
                self.unsaved = None;
            }
        }

        if finish_frame(ui.ctx(), self.frame.exit_after, self.frame.frames) {
            self.frame.closing = true;
        }
        // The watchdog may only wake a loop that still owes a frame; an idle
        // window that owes nothing is left alone.
        self.gpu_watch
            .set_expecting(ui.ctx().has_requested_repaint());
    }
}

/// Ends one frame and asks for another only when the frame loop owes it.
///
/// egui repaints on input by itself, and everything that animates or waits —
/// help clips, job and worker polls, the About confirmation, a pointer warp,
/// the GPU watchdog — asks where it lives. The end of a frame owns exactly one
/// request: a `--frames` measurement must render N frames, so each of the
/// first N−1 asks for the next and the Nth closes the window. An idle window
/// therefore asks for nothing and the compositor can leave it alone.
///
/// Returns true on the frame that asked the window to close.
fn finish_frame(ctx: &egui::Context, exit_after: Option<u32>, frames: u64) -> bool {
    let Some(limit) = exit_after else {
        return false;
    };
    if frames >= u64::from(limit) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        true
    } else {
        ctx.request_repaint();
        false
    }
}

#[cfg(test)]
#[path = "frame_end_tests.rs"]
mod tests;

/// The size a card had when it was last laid out, or zero before its first.
///
/// A card is placed by a rect, and the rect needs the size before the content
/// exists. egui hides an area on the frame that measures it, so the zero
/// estimate is never seen, and the next frame places the measured card.
fn card_size(ctx: &egui::Context, id: egui::Id) -> egui::Vec2 {
    ctx.memory(|memory| memory.area_rect(id))
        .map_or(egui::Vec2::ZERO, |rect| rect.size())
}
