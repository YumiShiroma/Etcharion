//! The egui shell.
//!
//! The board is drawn by a wgpu paint callback into the same render pass as the
//! interface, so there is no widget compositing between the viewport and the
//! panels. Everything the shell needs from the renderer is a [`BoardGpu`] in the
//! callback resources and a [`Camera`] per frame.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor, wgpu};
use etcharion_i18n::Localizer;
use etcharion_model::{Board, LayerKind, Nm, ObjectKind, Point};
use etcharion_ops::History;
use etcharion_render::{
    BoardGpu, Camera, GpuPreference, Hit, PickIndex, Scene, default_visibility, layer_colour,
};

/// Options for the shell.
#[derive(Clone, Debug)]
pub struct ViewOptions {
    /// Which GPU to ask for.
    pub preference: GpuPreference,
    /// Window title.
    pub title: String,
    /// Interface language.
    pub language: String,
    /// Request vertical sync.
    pub vsync: bool,
    /// Close the window after this many frames and print a summary, for
    /// measurement runs.
    pub exit_after: Option<u32>,
    /// Multiplier applied to the fit scale, so a run can start zoomed in.
    pub zoom: f32,
    /// Show D-code labels at startup.
    pub labels: bool,
    /// Sources that came with the board, for saving a project.
    pub sources: Vec<etcharion_project::SourceFile>,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            preference: GpuPreference::default(),
            title: "Etcharion".to_owned(),
            language: "en".to_owned(),
            vsync: true,
            exit_after: None,
            zoom: 1.0,
            labels: false,
            sources: Vec::new(),
        }
    }
}

/// One editing action from a menu item or a key.
#[derive(Copy, Clone, Debug, PartialEq)]
enum EditAction {
    /// Rotate by degrees around the object centre.
    Rotate(f64),
    /// Mirror across the vertical axis.
    MirrorX,
    /// Mirror across the horizontal axis.
    MirrorY,
    /// Delete the objects.
    Delete,
    /// Move by millimetres.
    Nudge(f32, f32),
    /// Widen (+) or narrow (-) by a step.
    Widen(i8),
}

/// Interface palette.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Theme {
    /// Dark grey, the default.
    Dark,
    /// Near-black with a warmer accent.
    Midnight,
    /// Light background for print-like review.
    Light,
}

impl Theme {
    /// Applies the palette to an egui context.
    pub fn apply(self, ctx: &egui::Context) {
        let mut visuals = match self {
            Self::Dark | Self::Midnight => egui::Visuals::dark(),
            Self::Light => egui::Visuals::light(),
        };
        if self == Self::Midnight {
            visuals.panel_fill = egui::Color32::from_rgb(10, 11, 16);
            visuals.window_fill = egui::Color32::from_rgb(14, 16, 22);
        }
        ctx.set_visuals(visuals);
    }

    /// Viewport background behind the board.
    #[must_use]
    pub fn background(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(13, 15, 20),
            Self::Midnight => egui::Color32::from_rgb(8, 9, 13),
            Self::Light => egui::Color32::from_rgb(232, 234, 238),
        }
    }

    /// Next palette in the cycle.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Dark => Self::Midnight,
            Self::Midnight => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

/// Everything the shell needs to describe one layer.
struct LayerRow {
    name: String,
    kind: LayerKind,
    side: etcharion_model::LayerSide,
    visible: bool,
    objects: usize,
    apertures: Vec<(u32, usize)>,
}

/// Opens the shell on a board and blocks until the window closes.
///
/// # Errors
///
/// Returns a message when the wgpu render state is unavailable, the localisation
/// bundle cannot be loaded, or the window cannot be created.
pub fn run(board: Board, options: ViewOptions) -> Result<(), String> {
    let localizer = Localizer::new(&options.language).map_err(|error| error.to_string())?;

    let mut wgpu_options = egui_wgpu::WgpuConfiguration::default();
    wgpu_options.surface.present_mode = if options.vsync {
        wgpu::PresentMode::AutoVsync
    } else {
        wgpu::PresentMode::AutoNoVsync
    };
    if let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = wgpu::Backends::VULKAN;
        setup.power_preference = wgpu::PowerPreference::HighPerformance;
        let preference = options.preference;
        setup.native_adapter_selector =
            Some(Arc::new(move |adapters: &[wgpu::Adapter], _surface| {
                adapters
                    .iter()
                    .enumerate()
                    .min_by_key(|(index, adapter)| {
                        (preference.rank(adapter.get_info().device_type), *index)
                    })
                    .map(|(_, adapter)| adapter.clone())
                    .ok_or_else(|| "no Vulkan adapter is available".to_owned())
            }));
    }

    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(options.title.clone())
            .with_inner_size([1600.0, 900.0])
            .with_app_id("etcharion"),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options,
        ..Default::default()
    };

    eframe::run_native(
        "etcharion",
        native,
        Box::new(move |cc| {
            let app =
                Shell::new(cc, board, localizer, &options).map_err(|error| error.to_string())?;
            Ok(Box::new(app))
        }),
    )
    .map_err(|error| error.to_string())
}

struct Shell {
    localizer: Localizer,
    layers: Vec<LayerRow>,
    camera: Camera,
    fps: f32,
    last_frame: Option<Instant>,
    adapter: String,
    objects: usize,
    drawn_instances: usize,
    lit_pixels: (u32, u32),
    bounds: [f32; 4],
    viewport: [f32; 2],
    board: Board,
    index: PickIndex,
    render_state: egui_wgpu::RenderState,
    selection: Option<Hit>,
    measure: Vec<[f32; 2]>,
    measure_mode: bool,
    show_labels: bool,
    labels_drawn: u64,
    theme: Theme,
    show_tables: bool,
    dfm: Option<etcharion_dfm::Report>,
    show_dfm: bool,
    show_stackup: bool,
    tables_tab: usize,
    saved: Option<String>,
    title: String,
    sources: Vec<etcharion_project::SourceFile>,
    show_about: bool,
    frames: u64,
    frame_times: Vec<Duration>,
    exit_after: Option<u32>,
    object_count: usize,
    history: History,
    rebuild_ms: f64,
}

impl Shell {
    fn new(
        cc: &eframe::CreationContext<'_>,
        board: Board,
        localizer: Localizer,
        options: &ViewOptions,
    ) -> Result<Self, String> {
        let render_state = cc
            .wgpu_render_state
            .as_ref()
            .ok_or_else(|| "the wgpu render state is unavailable".to_owned())?;

        let scene = Scene::build(&board);
        let gpu = BoardGpu::new(
            &render_state.device,
            &render_state.queue,
            render_state.target_format,
            &scene,
        );

        let lit_pixels = gpu.verify(&render_state.device, &render_state.queue);
        let visible = default_visibility(gpu.layers());
        let drawn_instances = gpu.drawn_instances();
        let adapter_info = render_state.adapter.get_info();
        let adapter = format!(
            "{} [{:?}, {}]",
            adapter_info.name,
            adapter_info.backend,
            if adapter_info.driver_info.is_empty() {
                adapter_info.driver.clone()
            } else {
                adapter_info.driver_info.clone()
            }
        );

        let bounds = gpu.bounds();
        let mut camera = Camera::fit(bounds, [1600.0, 900.0]);
        if options.zoom > 0.0 {
            camera.scale *= options.zoom;
        }

        let index_started = Instant::now();
        let index = PickIndex::build(&board);
        let index_ms = index_started.elapsed().as_secs_f64() * 1_000.0;
        println!("pick index: {} objects in {index_ms:.0} ms", index.len());

        let layers = board
            .layers
            .iter()
            .zip(visible.iter())
            .map(|(layer, visible)| {
                let mut counts: std::collections::BTreeMap<u32, usize> =
                    std::collections::BTreeMap::new();
                for object in &layer.objects {
                    *counts.entry(object.aperture).or_default() += 1;
                }
                LayerRow {
                    name: layer.name.clone(),
                    kind: layer.kind,
                    side: layer.side,
                    visible: *visible,
                    objects: layer.len(),
                    apertures: counts.into_iter().collect(),
                }
            })
            .collect::<Vec<_>>();

        let objects = board.object_count();

        render_state.renderer.write().callback_resources.insert(gpu);
        let render_state: egui_wgpu::RenderState = (*render_state).clone();

        Ok(Self {
            localizer,
            layers,
            camera,
            fps: 0.0,
            last_frame: None,
            adapter,
            objects,
            drawn_instances,
            lit_pixels,
            bounds,
            viewport: [1600.0, 900.0],
            board,
            index,
            render_state,
            selection: None,
            measure: Vec::new(),
            measure_mode: false,
            show_labels: options.labels,
            labels_drawn: 0,
            theme: Theme::Dark,
            show_tables: false,
            dfm: None,
            show_dfm: false,
            show_stackup: false,
            tables_tab: 0,
            saved: None,
            title: options.title.clone(),
            sources: options.sources.clone(),
            history: History::new(100),
            rebuild_ms: 0.0,
            show_about: false,
            frames: 0,
            frame_times: Vec::new(),
            exit_after: options.exit_after,
            object_count: objects,
        })
    }

    fn fit(&mut self) {
        let viewport = self.viewport;
        self.camera = Camera::fit(self.bounds, viewport);
    }

    /// Draws D-code labels for flashes in the viewport.
    ///
    /// Labels appear only when a millimetre is at least 25 points wide, which
    /// is the zoom where a pad actually has room for its D-code on screen. The
    /// index does the culling, so the cost scales with what is visible, not
    /// with the board.
    fn draw_labels(&mut self, ui: &egui::Ui, rect: egui::Rect, pixels_per_point: f32) {
        let points_per_mm = self.camera.scale / pixels_per_point;
        if points_per_mm < 25.0 {
            return;
        }

        let half = [
            rect.width() * pixels_per_point * 0.5 / self.camera.scale,
            rect.height() * pixels_per_point * 0.5 / self.camera.scale,
        ];
        let min = Point::new(
            Nm::new(((self.camera.centre[0] - half[0]) * 1_000_000.0) as i64),
            Nm::new(((self.camera.centre[1] - half[1]) * 1_000_000.0) as i64),
        );
        let max = Point::new(
            Nm::new(((self.camera.centre[0] + half[0]) * 1_000_000.0) as i64),
            Nm::new(((self.camera.centre[1] + half[1]) * 1_000_000.0) as i64),
        );

        let visible = self.visible_flags();
        let hits = self.index.query(
            &self.board,
            min,
            max,
            &visible,
            Some(ObjectKind::Flash),
            2000,
        );

        self.labels_drawn += hits.len() as u64;
        let painter = ui.painter();
        let painter = painter.clone();
        for hit in hits {
            let Some(layer) = self.board.layers.get(hit.layer) else {
                continue;
            };
            let Some(object) = layer.objects.get(hit.object) else {
                continue;
            };
            let Some(centre) = layer.object_points(object).first() else {
                continue;
            };
            let world = [
                centre.x.get() as f32 / 1_000_000.0,
                centre.y.get() as f32 / 1_000_000.0,
            ];
            let screen = egui::pos2(
                rect.min.x + (world[0] - self.camera.centre[0]) * points_per_mm,
                rect.min.y + (self.camera.centre[1] - world[1]) * points_per_mm,
            );
            if !rect.contains(screen) {
                continue;
            }
            let [r, g, b, _] = layer_colour(layer.kind, layer.side);
            painter.text(
                screen + egui::vec2(4.0, -2.0),
                egui::Align2::LEFT_BOTTOM,
                format!("D{}", object.aperture),
                egui::FontId::monospace(9.0),
                egui::Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8),
            );
        }
    }

    fn refresh_overlay(&mut self) {
        let mut lines: Vec<([f32; 2], [f32; 2])> = Vec::new();

        if let Some(hit) = self.selection
            && let Some(layer) = self.board.layers.get(hit.layer)
            && let Some(object) = layer.objects.get(hit.object)
            && let Some(bounds) = layer.object_bounds_geometry(object)
        {
            let min = [
                bounds.min().x.get() as f32 / 1_000_000.0,
                bounds.min().y.get() as f32 / 1_000_000.0,
            ];
            let max = [
                bounds.max().x.get() as f32 / 1_000_000.0,
                bounds.max().y.get() as f32 / 1_000_000.0,
            ];
            lines.push(([min[0], min[1]], [max[0], min[1]]));
            lines.push(([max[0], min[1]], [max[0], max[1]]));
            lines.push(([max[0], max[1]], [min[0], max[1]]));
            lines.push(([min[0], max[1]], [min[0], min[1]]));
        }

        if self.measure.len() == 2 {
            lines.push((self.measure[0], self.measure[1]));
        }

        let mut renderer = self.render_state.renderer.write();
        if let Some(gpu) = renderer.callback_resources.get_mut::<BoardGpu>() {
            gpu.set_overlay(&self.render_state.device, &self.render_state.queue, &lines);
        }
    }

    fn selection_targets(&self) -> Option<(usize, usize)> {
        self.selection.map(|hit| (hit.layer, hit.object))
    }

    fn pivot_of(&self, layer: usize, object: usize) -> Point {
        self.board
            .layers
            .get(layer)
            .and_then(|layer| layer.objects.get(object).map(|o| layer.object_bounds(o)))
            .flatten()
            .map_or(Point::ORIGIN, |bounds| bounds.centre())
    }

    /// Rebuilds the scene, the pick index and the GPU buffers after an edit.
    fn rebuild(&mut self) {
        let started = Instant::now();
        let scene = Scene::build(&self.board);
        let gpu = BoardGpu::new(
            &self.render_state.device,
            &self.render_state.queue,
            self.render_state.target_format,
            &scene,
        );
        self.bounds = gpu.bounds();
        self.index = PickIndex::build(&self.board);
        self.render_state
            .renderer
            .write()
            .callback_resources
            .insert(gpu);
        self.rebuild_ms = started.elapsed().as_secs_f64() * 1_000.0;
        self.refresh_overlay();
    }

    fn edit_selected(&mut self, action: EditAction, amount: f32) {
        let Some((layer, object)) = self.selection_targets() else {
            return;
        };
        let pivot = self.pivot_of(layer, object);
        let step = (f64::from(amount) * 1_000_000.0) as i64;

        let result = match action {
            EditAction::Rotate(degrees) => etcharion_ops::rotate(
                &mut self.board,
                &mut self.history,
                layer,
                &[object],
                pivot,
                degrees,
            ),
            EditAction::MirrorX => etcharion_ops::mirror(
                &mut self.board,
                &mut self.history,
                layer,
                &[object],
                pivot,
                false,
            ),
            EditAction::MirrorY => etcharion_ops::mirror(
                &mut self.board,
                &mut self.history,
                layer,
                &[object],
                pivot,
                true,
            ),
            EditAction::Delete => {
                etcharion_ops::delete(&mut self.board, &mut self.history, layer, &[object])
            }
            EditAction::Nudge(dx, dy) => etcharion_ops::translate(
                &mut self.board,
                &mut self.history,
                layer,
                &[object],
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
            if action == EditAction::Delete {
                self.selection = None;
            }
            self.rebuild();
        }
    }

    /// Pours the selected layer, or the first visible copper layer.
    fn pour(&mut self) {
        let target = self.selection.map(|hit| hit.layer).or_else(|| {
            self.layers
                .iter()
                .position(|layer| layer.kind == LayerKind::Copper && layer.visible)
        });
        let Some(layer) = target else {
            return;
        };
        if etcharion_ops::pour_layer(&mut self.board, &mut self.history, layer).is_ok() {
            self.selection = None;
            self.rebuild();
        }
    }

    /// Draws the stackup as an isometric stack of slabs.
    ///
    /// This is a diagram, not a render: the board outline is projected once and
    /// each stackup row is a parallelogram at its own height. It answers "how
    /// thick is what I am looking at" without a second GPU path.
    fn stackup_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_stackup;
        egui::Window::new(self.localizer.tr("action-stackup"))
            .open(&mut open)
            .default_size([520.0, 460.0])
            .show(ctx, |ui| {
                let bounds = self.bounds;
                let width = (bounds[2] - bounds[0]).max(0.1) as f64;
                let height = (bounds[3] - bounds[1]).max(0.1) as f64;
                let total = self.board.stackup.total_thickness().get().max(1) as f64 / 1e6;
                // The side wall is exaggerated, otherwise a 1.6 mm board on a
                // 200 mm panel is a line.
                let vertical = (height * 0.6).max(total * 12.0);

                let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                let scale = (rect.width() as f64 * 0.55 / (width + height * 0.5))
                    .min(rect.height() as f64 * 0.7 / (height * 0.9 + vertical));

                let project = |x: f64, y: f64, z: f64| -> egui::Pos2 {
                    let sx = (x + y * 0.5) * scale;
                    let sy = (y * 0.45 - z) * scale;
                    egui::pos2(
                        rect.center().x + sx as f32 - (width * 0.75 * scale) as f32,
                        rect.center().y + sy as f32 + (vertical * 0.45 * scale) as f32,
                    )
                };

                let mut elevation = 0.0;
                for row in &self.board.stackup.layers {
                    let thickness = row.thickness_nm.max(0) as f64 / 1e6;
                    let bottom = elevation;
                    let top = elevation + thickness.max(total * 0.02) * 12.0;
                    let colour = match row.kind {
                        etcharion_model::StackupKind::Copper => {
                            let layer = row
                                .layer_index
                                .and_then(|index| self.board.layers.get(index));
                            match layer {
                                Some(layer) => {
                                    let [r, g, b, _] = layer_colour(layer.kind, layer.side);
                                    egui::Color32::from_rgb(
                                        (r * 255.0) as u8,
                                        (g * 255.0) as u8,
                                        (b * 255.0) as u8,
                                    )
                                }
                                None => egui::Color32::from_rgb(200, 140, 40),
                            }
                        }
                        etcharion_model::StackupKind::Dielectric => {
                            egui::Color32::from_rgb(70, 74, 82)
                        }
                    };

                    let corners = [
                        project(0.0, 0.0, top),
                        project(width, 0.0, top),
                        project(width, height, top),
                        project(0.0, height, top),
                    ];
                    let lower = [
                        project(0.0, 0.0, bottom),
                        project(width, 0.0, bottom),
                        project(width, height, bottom),
                        project(0.0, height, bottom),
                    ];
                    painter.add(egui::Shape::convex_polygon(
                        corners.to_vec(),
                        colour,
                        egui::Stroke::new(0.6, egui::Color32::from_black_alpha(120)),
                    ));
                    // Front edge, so rows read as slabs.
                    painter.add(egui::Shape::convex_polygon(
                        vec![lower[1], corners[1], corners[2], lower[2]],
                        colour.gamma_multiply(0.75),
                        egui::Stroke::NONE,
                    ));
                    elevation = top;
                }

                ui.allocate_space(egui::Vec2::ZERO);
                painter.text(
                    rect.left_bottom() + egui::vec2(8.0, -8.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("{:.3} mm", total),
                    egui::FontId::monospace(11.0),
                    egui::Color32::LIGHT_GRAY,
                );
            });
        self.show_stackup = open;
    }

    /// Runs the default DFM profile and opens the findings list.
    fn run_dfm(&mut self) {
        let profile = match etcharion_dfm::Profile::built_in("jlcpcb") {
            Ok(profile) => profile,
            Err(_) => return,
        };
        self.dfm = Some(etcharion_dfm::run(&self.board, &profile));
        self.show_dfm = true;
    }

    fn dfm_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_dfm;
        egui::Window::new(self.localizer.tr("action-dfm"))
            .open(&mut open)
            .default_size([620.0, 420.0])
            .show(ctx, |ui| {
                let Some(report) = self.dfm.as_ref() else {
                    return;
                };
                ui.label(format!(
                    "{}: {} findings",
                    report.profile,
                    report.findings.len()
                ));
                ui.separator();
                let mut jump: Option<[i64; 2]> = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("dfm").striped(true).show(ui, |ui| {
                        for finding in &report.findings {
                            if ui.button(format!("{:?}", finding.severity)).clicked() {
                                jump = Some(finding.position_nm);
                            }
                            ui.label(&finding.rule);
                            ui.label(&finding.layer);
                            ui.label(format!(
                                "{:.4} / {:.4} mm",
                                finding.measured_nm as f64 / 1e6,
                                finding.limit_nm as f64 / 1e6
                            ));
                            ui.label(&finding.message);
                            ui.end_row();
                        }
                    });
                });
                if let Some(position) = jump {
                    self.camera.centre = [position[0] as f32 / 1e6, position[1] as f32 / 1e6];
                    self.camera.scale = self.camera.scale.max(40.0);
                }
            });
        self.show_dfm = open;
    }

    fn save_project(&mut self) {
        let stem = self
            .title
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        let path = std::path::PathBuf::from(format!("{stem}.etcharion"));
        match etcharion_project::write(&path, &self.title, &self.sources) {
            Ok(()) => {
                self.saved = Some(format!(
                    "{}: {}",
                    self.localizer.tr("status-saved"),
                    path.display()
                ));
            }
            Err(error) => {
                self.saved = Some(format!("save failed: {error}"));
            }
        }
    }

    fn tables_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_tables;
        egui::Window::new(self.localizer.tr("action-tables"))
            .open(&mut open)
            .default_size([520.0, 420.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tables_tab, 0, self.localizer.tr("tab-layers"));
                    ui.selectable_value(
                        &mut self.tables_tab,
                        1,
                        self.localizer.tr("tab-apertures"),
                    );
                });
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.tables_tab == 0 {
                        egui::Grid::new("layers").striped(true).show(ui, |ui| {
                            for layer in &self.layers {
                                ui.label(&layer.name);
                                ui.label(format!("{:?}", layer.kind));
                                ui.label(format!("{:?}", layer.side));
                                ui.label(format!("{}", layer.objects));
                                ui.end_row();
                            }
                        });
                    } else {
                        egui::Grid::new("apertures").striped(true).show(ui, |ui| {
                            for layer in &self.layers {
                                for (code, count) in &layer.apertures {
                                    ui.label(&layer.name);
                                    ui.label(format!("D{code}"));
                                    ui.label(format!("{count}"));
                                    ui.end_row();
                                }
                            }
                        });
                    }
                });
            });
        self.show_tables = open;
    }

    fn visible_flags(&self) -> Vec<bool> {
        self.layers.iter().map(|layer| layer.visible).collect()
    }

    fn layer_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading(self.localizer.tr("panel-layers"));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for layer in &mut self.layers {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut layer.visible, "");
                    let [r, g, b, _] = layer_colour(layer.kind, etcharion_model::LayerSide::None);
                    let colour = egui::Color32::from_rgb(
                        (r * 255.0) as u8,
                        (g * 255.0) as u8,
                        (b * 255.0) as u8,
                    );
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 1.0, colour);
                    ui.label(&layer.name);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!("{}", layer.objects));
                    });
                });
            }
        });
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        self.frames += 1;
        if let Some(previous) = self.last_frame {
            self.frame_times.push(now.duration_since(previous));
            let delta = now.duration_since(previous).as_secs_f32();
            if delta > 0.0 {
                let instant = 1.0 / delta;
                self.fps = if self.fps == 0.0 {
                    instant
                } else {
                    self.fps * 0.9 + instant * 0.1
                };
            }
        }
        self.last_frame = Some(now);

        self.theme.apply(ui.ctx());

        let modifiers = ui.ctx().input(|input| input.modifiers);
        if ui.ctx().input(|input| input.key_pressed(egui::Key::Z)) && modifiers.command {
            {
                let undone = if modifiers.shift {
                    self.history.redo(&mut self.board)
                } else {
                    self.history.undo(&mut self.board)
                };
                if undone.is_some() {
                    self.rebuild();
                }
            }
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::Delete))
            || ui
                .ctx()
                .input(|input| input.key_pressed(egui::Key::Backspace))
        {
            self.edit_selected(EditAction::Delete, 0.0);
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::R)) && !modifiers.command {
            self.edit_selected(
                EditAction::Rotate(if modifiers.shift { -90.0 } else { 90.0 }),
                0.0,
            );
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::X)) && !modifiers.command {
            self.edit_selected(EditAction::MirrorX, 0.0);
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::Y)) && !modifiers.command {
            self.edit_selected(EditAction::MirrorY, 0.0);
        }
        let nudge = if modifiers.shift { 1.0 } else { 0.1 };
        if ui
            .ctx()
            .input(|input| input.key_pressed(egui::Key::ArrowLeft))
        {
            self.edit_selected(EditAction::Nudge(-nudge, 0.0), 0.0);
        }
        if ui
            .ctx()
            .input(|input| input.key_pressed(egui::Key::ArrowRight))
        {
            self.edit_selected(EditAction::Nudge(nudge, 0.0), 0.0);
        }
        if ui
            .ctx()
            .input(|input| input.key_pressed(egui::Key::ArrowUp))
        {
            self.edit_selected(EditAction::Nudge(0.0, nudge), 0.0);
        }
        if ui
            .ctx()
            .input(|input| input.key_pressed(egui::Key::ArrowDown))
        {
            self.edit_selected(EditAction::Nudge(0.0, -nudge), 0.0);
        }
        if ui.ctx().input(|input| {
            input.key_pressed(egui::Key::Plus) || input.key_pressed(egui::Key::Equals)
        }) {
            self.edit_selected(EditAction::Widen(1), 0.05);
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::Minus)) {
            self.edit_selected(EditAction::Widen(-1), 0.05);
        }

        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(self.localizer.tr("menu-file"), |ui| {
                    if ui.button(self.localizer.tr("action-save")).clicked() {
                        self.save_project();
                    }
                    ui.separator();
                    if ui.button(self.localizer.tr("action-quit")).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button(self.localizer.tr("menu-edit"), |ui| {
                    if ui.button(self.localizer.tr("action-undo")).clicked()
                        && self.history.undo(&mut self.board).is_some()
                    {
                        self.rebuild();
                    }
                    if ui.button(self.localizer.tr("action-redo")).clicked()
                        && self.history.redo(&mut self.board).is_some()
                    {
                        self.rebuild();
                    }
                    ui.separator();
                    if ui.button(self.localizer.tr("action-rotate")).clicked() {
                        self.edit_selected(EditAction::Rotate(90.0), 0.0);
                    }
                    if ui.button(self.localizer.tr("action-mirror-x")).clicked() {
                        self.edit_selected(EditAction::MirrorX, 0.0);
                    }
                    if ui.button(self.localizer.tr("action-mirror-y")).clicked() {
                        self.edit_selected(EditAction::MirrorY, 0.0);
                    }
                    if ui.button(self.localizer.tr("action-delete")).clicked() {
                        self.edit_selected(EditAction::Delete, 0.0);
                    }
                    ui.separator();
                    if ui.button(self.localizer.tr("action-pour")).clicked() {
                        self.pour();
                    }
                });
                ui.menu_button(self.localizer.tr("menu-view"), |ui| {
                    if ui.button(self.localizer.tr("action-fit")).clicked() {
                        self.fit();
                    }
                    ui.checkbox(&mut self.show_labels, self.localizer.tr("action-labels"));
                });
                ui.menu_button(self.localizer.tr("menu-tools"), |ui| {
                    if ui.button(self.localizer.tr("action-dfm")).clicked() {
                        self.run_dfm();
                    }
                    if ui.button(self.localizer.tr("action-stackup")).clicked() {
                        self.show_stackup = true;
                    }
                });
                ui.menu_button(self.localizer.tr("menu-help"), |ui| {
                    if ui.button(self.localizer.tr("action-about")).clicked() {
                        self.show_about = true;
                    }
                });
            });
        });

        egui::Panel::left("layers")
            .resizable(true)
            .default_size(240.0)
            .show(ui, |ui| self.layer_panel(ui));

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{}: {}",
                    self.localizer.tr("status-gpu"),
                    self.adapter
                ));
                ui.separator();
                ui.label(format!("{:.0} fps", self.fps));
                ui.separator();
                ui.label(format!(
                    "{}: {} / {}",
                    self.localizer.tr("status-objects"),
                    self.objects,
                    self.drawn_instances
                ));

                if let Some(hit) = self.selection
                    && let Some(layer) = self.board.layers.get(hit.layer)
                    && let Some(object) = layer.objects.get(hit.object)
                {
                    ui.separator();
                    ui.label(format!(
                        "{}: {} · D{} · {:?}",
                        self.localizer.tr("status-selection"),
                        layer.name,
                        object.aperture,
                        object.kind
                    ));
                }

                ui.separator();
                ui.label(format!(
                    "{}: {} · {:.0} ms",
                    self.localizer.tr("status-history"),
                    self.history.depth(),
                    self.rebuild_ms
                ));

                if let Some(saved) = &self.saved {
                    ui.separator();
                    ui.label(saved);
                }

                if self.measure.len() == 2 {
                    let dx = self.measure[1][0] - self.measure[0][0];
                    let dy = self.measure[1][1] - self.measure[0][1];
                    ui.separator();
                    ui.label(format!(
                        "{}: {:.3} mm",
                        self.localizer.tr("status-measure"),
                        dx.hypot(dy)
                    ));
                }
            });
        });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(self.theme.background()))
            .show(ui, |ui| {
                let available = ui.available_size();
                let (rect, response) =
                    ui.allocate_exact_size(available, egui::Sense::click_and_drag());
                let pixels_per_point = ui.ctx().pixels_per_point();
                let viewport = [
                    rect.width() * pixels_per_point,
                    rect.height() * pixels_per_point,
                ];
                self.viewport = viewport;

                if response.dragged() {
                    let delta = response.drag_delta();
                    self.camera
                        .pan([delta.x * pixels_per_point, delta.y * pixels_per_point]);
                }

                if let Some(pointer) = response.hover_pos() {
                    let scroll = ui.ctx().input(|input| input.smooth_scroll_delta.y);
                    if scroll != 0.0 {
                        let anchor = [
                            (pointer.x - rect.min.x) * pixels_per_point,
                            (pointer.y - rect.min.y) * pixels_per_point,
                        ];
                        self.camera
                            .zoom_at(anchor, viewport, 1.001_5_f32.powf(scroll));
                    }
                }

                if ui.input(|input| input.key_pressed(egui::Key::F)) {
                    self.camera = Camera::fit(self.bounds, viewport);
                }

                ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                    rect,
                    BoardPaint {
                        camera: self.camera,
                        size_points: [rect.width(), rect.height()],
                        visible: self.visible_flags(),
                    },
                ));

                if ui.input(|input| input.key_pressed(egui::Key::L)) {
                    self.show_labels = !self.show_labels;
                }
                if ui.input(|input| input.key_pressed(egui::Key::M)) {
                    self.measure_mode = !self.measure_mode;
                    self.measure.clear();
                    self.refresh_overlay();
                }
                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    self.selection = None;
                    self.measure.clear();
                    self.refresh_overlay();
                }

                if self.show_labels {
                    self.draw_labels(ui, rect, pixels_per_point);
                }

                if response.clicked()
                    && let Some(pointer) = response.interact_pointer_pos()
                {
                    let anchor = [
                        (pointer.x - rect.min.x) * pixels_per_point,
                        (pointer.y - rect.min.y) * pixels_per_point,
                    ];
                    let world = self.camera.screen_to_world(anchor, viewport);
                    if self.measure_mode {
                        if self.measure.len() >= 2 {
                            self.measure.clear();
                        }
                        self.measure.push(world);
                    } else {
                        let point = Point::new(
                            Nm::new((world[0] * 1_000_000.0) as i64),
                            Nm::new((world[1] * 1_000_000.0) as i64),
                        );
                        let tolerance = ((4.0 / self.camera.scale) * 1_000_000.0) as i64;
                        self.selection =
                            self.index
                                .pick(&self.board, point, tolerance, &self.visible_flags());
                    }
                    self.refresh_overlay();
                }
            });

        if self.show_stackup {
            self.stackup_window(ui.ctx());
        }

        if self.show_dfm {
            self.dfm_window(ui.ctx());
        }

        if self.show_tables {
            self.tables_window(ui.ctx());
        }

        if self.show_about {
            let mut open = true;
            egui::Window::new(self.localizer.tr("about-title"))
                .open(&mut open)
                .show(ui.ctx(), |ui| {
                    ui.label(format!("Etcharion {}", env!("CARGO_PKG_VERSION")));
                    ui.label(&self.adapter);
                    ui.label(format!(
                        "{} {}x{}",
                        self.localizer.tr("about-verify"),
                        self.lit_pixels.0,
                        self.lit_pixels.1
                    ));
                });
            self.show_about = open;
        }

        if let Some(limit) = self.exit_after
            && self.frames >= u64::from(limit)
        {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        ui.ctx().request_repaint();
    }

    fn on_exit(&mut self) {
        let mut times = self.frame_times.clone();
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
            self.adapter,
            self.object_count,
            self.drawn_instances,
            self.frames,
            median.as_secs_f64() * 1_000.0,
            fps,
            self.lit_pixels.0,
            self.lit_pixels.1,
            self.labels_drawn,
        );
    }
}

struct BoardPaint {
    camera: Camera,
    size_points: [f32; 2],
    visible: Vec<bool>,
}

impl CallbackTrait for BoardPaint {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(gpu) = resources.get::<BoardGpu>() {
            let ppp = screen_descriptor.pixels_per_point;
            gpu.write_camera(
                queue,
                self.camera,
                [self.size_points[0] * ppp, self.size_points[1] * ppp],
            );
        }
        Vec::new()
    }

    fn paint(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(gpu) = resources.get::<BoardGpu>() else {
            return;
        };
        let viewport = info.viewport_in_pixels();
        pass.set_viewport(
            viewport.left_px as f32,
            viewport.top_px as f32,
            viewport.width_px as f32,
            viewport.height_px as f32,
            0.0,
            1.0,
        );
        gpu.draw(pass, &self.visible);
    }
}
