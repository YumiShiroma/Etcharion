//! The 3D preview: a board solid with its copper on the visible face.
//!
//! The solid comes from `etcharion_project::export3d`, so the thickness is the
//! stackup's. Copper is copied out of a [`etcharion_render::Scene`] once per
//! board: a preview that rebuilt the scene every frame would cost more than the
//! 2D view it replaces. Only the outer copper layers are drawn; the inner ones
//! are inside the solid and would not be visible.

use etcharion_model::{Board, LayerKind, LayerSide};
use etcharion_render::Scene;

use super::*;

/// Orbit state owned by the shell.
#[derive(Clone, Copy)]
pub(crate) struct Orbit {
    /// Rotation around the vertical axis.
    pub(crate) yaw: f32,
    /// Tilt; positive looks from above.
    pub(crate) pitch: f32,
    /// Zoom multiplier.
    pub(crate) zoom: f32,
}

/// One filled triangle of a region.
#[derive(Clone, Copy)]
struct CopperTriangle {
    a: [f32; 2],
    b: [f32; 2],
    c: [f32; 2],
    colour: [f32; 4],
}

/// One trace or arc, as a capsule.
#[derive(Clone, Copy)]
struct CopperSegment {
    a: [f32; 2],
    b: [f32; 2],
    half_width: f32,
    colour: [f32; 4],
}

/// One flash, as a rounded box or a circle.
#[derive(Clone, Copy)]
struct CopperShape {
    centre: [f32; 2],
    half: [f32; 2],
    radius: f32,
    rotation: f32,
    colour: [f32; 4],
}

/// The copper of one outer layer, in millimetres.
#[derive(Clone, Default)]
struct Face {
    triangles: Vec<CopperTriangle>,
    segments: Vec<CopperSegment>,
    shapes: Vec<CopperShape>,
}

/// Top and bottom copper, extracted once from a built scene.
#[derive(Clone)]
pub(crate) struct Artwork {
    top: Face,
    bottom: Face,
    /// Where each board layer's copper landed, so a colour change can repaint
    /// it without rebuilding the artwork.
    layers: Vec<Option<ArtworkRange>>,
}

/// The slices one copper layer holds in the face it was copied into.
#[derive(Clone, Default)]
struct ArtworkRange {
    /// Whether the layer went to the top face.
    above: bool,
    /// Region triangles, in the draw colour.
    regions: std::ops::Range<usize>,
    /// Outline and macro flash triangles, in the flash colour.
    flashes: std::ops::Range<usize>,
    /// Traces and arcs, in the draw colour.
    segments: std::ops::Range<usize>,
    /// Flash instances, in the flash colour.
    shapes: std::ops::Range<usize>,
}

impl Artwork {
    /// Copies the outer copper out of a scene. Layer ranges have the same order
    /// as the board's layers.
    pub(crate) fn from_scene(scene: &Scene, board: &Board) -> Self {
        let mut artwork = Self {
            top: Face::default(),
            bottom: Face::default(),
            layers: Vec::new(),
        };
        for (index, range) in scene.layers.iter().enumerate() {
            let Some(layer) = board.layers.get(index) else {
                continue;
            };
            if layer.kind() != LayerKind::Copper {
                continue;
            }
            let (above, face) = match layer.side {
                LayerSide::Top => (true, &mut artwork.top),
                LayerSide::Bottom => (false, &mut artwork.bottom),
                LayerSide::Inner | LayerSide::None => continue,
            };
            let regions =
                &scene.triangles[range.triangles.start as usize..range.triangles.end as usize];
            let flashes = &scene.flash_triangles
                [range.flash_triangles.start as usize..range.flash_triangles.end as usize];
            let regions_at = face.triangles.len()..face.triangles.len() + regions.len() / 3;
            for [a, b, c] in regions.as_chunks::<3>().0 {
                face.triangles.push(CopperTriangle {
                    a: a.position,
                    b: b.position,
                    c: c.position,
                    colour: a.colour,
                });
            }
            let flashes_at = face.triangles.len()..face.triangles.len() + flashes.len() / 3;
            for [a, b, c] in flashes.as_chunks::<3>().0 {
                face.triangles.push(CopperTriangle {
                    a: a.position,
                    b: b.position,
                    c: c.position,
                    colour: a.colour,
                });
            }
            let segments =
                &scene.segments[range.segments.start as usize..range.segments.end as usize];
            let segments_at = face.segments.len()..face.segments.len() + segments.len();
            for segment in segments {
                face.segments.push(CopperSegment {
                    a: segment.a,
                    b: segment.b,
                    half_width: segment.half_width,
                    colour: segment.colour,
                });
            }
            let shapes = &scene.shapes[range.shapes.start as usize..range.shapes.end as usize];
            let shapes_at = face.shapes.len()..face.shapes.len() + shapes.len();
            for shape in shapes {
                face.shapes.push(CopperShape {
                    centre: shape.centre,
                    half: shape.half,
                    radius: shape.radius,
                    rotation: shape.rotation,
                    colour: shape.colour,
                });
            }
            artwork.layers.resize(index + 1, None);
            artwork.layers[index] = Some(ArtworkRange {
                above,
                regions: regions_at,
                flashes: flashes_at,
                segments: segments_at,
                shapes: shapes_at,
            });
        }
        artwork
    }

    /// Repaints one layer's copper in place.
    ///
    /// A colour is not geometry: the artwork keeps its triangles and only the
    /// colours of the layer's slice move, so a recolour does not rebuild the
    /// preview from the scene.
    pub(crate) fn recolour(&mut self, layer: usize, flash: [f32; 4], draw: [f32; 4]) {
        let Some(Some(range)) = self.layers.get(layer).cloned() else {
            return;
        };
        let face = if range.above {
            &mut self.top
        } else {
            &mut self.bottom
        };
        for triangle in &mut face.triangles[range.regions] {
            triangle.colour = draw;
        }
        for triangle in &mut face.triangles[range.flashes] {
            triangle.colour = flash;
        }
        for segment in &mut face.segments[range.segments] {
            segment.colour = draw;
        }
        for shape in &mut face.shapes[range.shapes] {
            shape.colour = flash;
        }
    }

    fn face_for(&self, from_above: bool) -> &Face {
        if from_above { &self.top } else { &self.bottom }
    }
}

/// Paints the solid and the copper of the face turned towards the camera.
///
/// Returns `false` when the board has no outline to extrude.
pub(crate) fn paint(
    painter: &egui::Painter,
    rect: egui::Rect,
    board: &Board,
    artwork: &Artwork,
    orbit: Orbit,
    theme: &Theme,
    localizer: &Localizer,
) -> bool {
    let mut mesh = etcharion_project::export3d::board_mesh(board);
    if mesh.vertices.is_empty() {
        return false;
    }
    let (min_z, max_z) = mesh
        .vertices
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), vertex| {
            (min.min(vertex[2] as f32), max.max(vertex[2] as f32))
        });
    let thickness = max_z - min_z;
    if thickness <= 0.0 {
        return false;
    }
    let width = mesh
        .vertices
        .iter()
        .map(|vertex| vertex[0] as f32)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), value| {
            (min.min(value), max.max(value))
        });
    let height = mesh
        .vertices
        .iter()
        .map(|vertex| vertex[1] as f32)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), value| {
            (min.min(value), max.max(value))
        });
    let exaggeration = exaggeration(thickness, width.1 - width.0, height.1 - height.0);
    for vertex in &mut mesh.vertices {
        vertex[2] *= f64::from(exaggeration);
    }

    let projection = Projection::fit(&mesh.vertices, rect, orbit);
    let from_above = orbit.pitch >= 0.0;
    paint_solid(
        painter,
        &mesh,
        &projection,
        thickness * exaggeration,
        from_above,
    );

    // Draw only the face the camera is on. Elevation is measured from the board
    // plane: positive looks down at the top, negative looks up from below, and
    // near zero is edge-on, where copper would paint a line across the
    // silhouette.
    if orbit.pitch.sin().abs() > 0.15 {
        let face = artwork.face_for(from_above);
        let z = if from_above {
            thickness * exaggeration
        } else {
            0.0
        };
        paint_copper(painter, face, &projection, z);
    }

    let stretch = if exaggeration > 1.05 {
        format!(" ×{exaggeration:.1}")
    } else {
        String::new()
    };
    painter.text(
        rect.left_top() + egui::vec2(12.0, 10.0),
        egui::Align2::LEFT_TOP,
        format!(
            "{} · {} {thickness:.2} mm{stretch}",
            localizer.tr("panel-3d-hint"),
            localizer.tr("panel-3d-thickness"),
        ),
        egui::FontId::proportional(10.5),
        theme.text_tertiary(),
    );
    true
}

/// Board thickness is invisible at preview scale, so the solid is stretched
/// until it reads as one. The export keeps the real z.
fn exaggeration(thickness: f32, width: f32, height: f32) -> f32 {
    let smallest = width.min(height).max(1.0);
    (smallest * 0.05 / thickness).clamp(1.0, 8.0)
}

/// World-to-screen for an orbit camera, fitted to the projected bounds.
struct Projection {
    centre: [f32; 3],
    sin_yaw: f32,
    cos_yaw: f32,
    sin_pitch: f32,
    cos_pitch: f32,
    scale: f32,
    mid: [f32; 2],
    screen: egui::Pos2,
}

impl Projection {
    fn fit(vertices: &[[f64; 3]], rect: egui::Rect, orbit: Orbit) -> Self {
        let centre = centroid(vertices);
        let (sin_yaw, cos_yaw) = orbit.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = orbit.pitch.sin_cos();
        let raw = |vertex: [f64; 3]| {
            let x = vertex[0] as f32 - centre[0];
            let y = vertex[1] as f32 - centre[1];
            let z = vertex[2] as f32 - centre[2];
            let x1 = x * cos_yaw - y * sin_yaw;
            let y1 = x * sin_yaw + y * cos_yaw;
            (
                [x1, y1 * sin_pitch - z * cos_pitch],
                y1 * cos_pitch + z * sin_pitch,
            )
        };
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for vertex in vertices {
            let (point, _) = raw(*vertex);
            min[0] = min[0].min(point[0]);
            min[1] = min[1].min(point[1]);
            max[0] = max[0].max(point[0]);
            max[1] = max[1].max(point[1]);
        }
        let width = (max[0] - min[0]).max(0.001);
        let height = (max[1] - min[1]).max(0.001);
        let scale = (rect.width() * 0.82 / width).min(rect.height() * 0.82 / height) * orbit.zoom;
        Self {
            centre,
            sin_yaw,
            cos_yaw,
            sin_pitch,
            cos_pitch,
            scale,
            mid: [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5],
            screen: rect.center(),
        }
    }

    fn project(&self, vertex: [f32; 3]) -> ([f32; 2], f32) {
        let x = vertex[0] - self.centre[0];
        let y = vertex[1] - self.centre[1];
        let z = vertex[2] - self.centre[2];
        let x1 = x * self.cos_yaw - y * self.sin_yaw;
        let y1 = x * self.sin_yaw + y * self.cos_yaw;
        (
            [x1, y1 * self.sin_pitch - z * self.cos_pitch],
            y1 * self.cos_pitch + z * self.sin_pitch,
        )
    }

    fn screen(&self, point: [f32; 2]) -> egui::Pos2 {
        egui::pos2(
            self.screen.x + (point[0] - self.mid[0]) * self.scale,
            self.screen.y - (point[1] - self.mid[1]) * self.scale,
        )
    }

    fn onto(&self, point: [f32; 2], z: f32) -> egui::Pos2 {
        self.screen(self.project([point[0], point[1], z]).0)
    }
}

fn centroid(vertices: &[[f64; 3]]) -> [f32; 3] {
    let mut sum = [0.0_f32; 3];
    for vertex in vertices {
        sum[0] += vertex[0] as f32;
        sum[1] += vertex[1] as f32;
        sum[2] += vertex[2] as f32;
    }
    let count = vertices.len().max(1) as f32;
    [sum[0] / count, sum[1] / count, sum[2] / count]
}

/// Draws the prism: two convex faces and the band between them.
///
/// The hull ring is convex, so each face is one polygon. Earcut triangles put a
/// diagonal across the face, and on the thin side triangles the anti-aliasing
/// feathering turned sharp corners into long spikes; a face polygon and a
/// stroked band have neither problem.
fn paint_solid(
    painter: &egui::Painter,
    mesh: &etcharion_project::export3d::Mesh,
    view: &Projection,
    thickness: f32,
    from_above: bool,
) {
    let count = mesh.vertices.len() / 2;
    if count < 3 {
        return;
    }
    let ring = |vertices: &[[f64; 3]]| -> Vec<egui::Pos2> {
        vertices
            .iter()
            .map(|vertex| {
                view.screen(
                    view.project([vertex[0] as f32, vertex[1] as f32, vertex[2] as f32])
                        .0,
                )
            })
            .collect()
    };
    let bottom = ring(&mesh.vertices[..count]);
    let top = ring(&mesh.vertices[count..]);

    let top_colour = egui::Color32::from_rgb(16, 36, 29);
    let bottom_colour = egui::Color32::from_rgb(9, 20, 16);
    let side_colour = egui::Color32::from_rgb(30, 71, 56);
    let band = (thickness * view.scale * view.cos_pitch.abs()).max(1.0);

    // Nearer face last. The band goes between them, so the silhouette reads as
    // a solid from any elevation.
    let (near, far, near_colour, far_colour) = if from_above {
        (top, bottom, top_colour, bottom_colour)
    } else {
        (bottom, top, bottom_colour, top_colour)
    };
    painter.add(egui::Shape::convex_polygon(
        far.clone(),
        far_colour,
        egui::Stroke::NONE,
    ));
    let band_ring = near
        .iter()
        .zip(&far)
        .map(|(near, far)| egui::pos2((near.x + far.x) * 0.5, (near.y + far.y) * 0.5))
        .collect::<Vec<_>>();
    painter.add(egui::Shape::closed_line(
        band_ring,
        egui::Stroke::new(band, side_colour),
    ));
    painter.add(egui::Shape::convex_polygon(
        near,
        near_colour,
        egui::Stroke::NONE,
    ));
}

fn paint_copper(painter: &egui::Painter, face: &Face, view: &Projection, z: f32) {
    for triangle in &face.triangles {
        let points = [
            view.onto(triangle.a, z),
            view.onto(triangle.b, z),
            view.onto(triangle.c, z),
        ];
        let colour = colour32(triangle.colour);
        painter.add(egui::Shape::convex_polygon(
            points.to_vec(),
            colour,
            // The same colour as a hairline closes the seam between two
            // triangles that earcut produced.
            egui::Stroke::new(1.0, colour),
        ));
    }
    for segment in &face.segments {
        let width = (2.0 * segment.half_width * view.scale).max(1.0);
        painter.line_segment(
            [view.onto(segment.a, z), view.onto(segment.b, z)],
            egui::Stroke::new(width, colour32(segment.colour)),
        );
    }
    for shape in &face.shapes {
        let colour = colour32(shape.colour);
        if (shape.half[0] - shape.half[1]).abs() < 1e-4
            && (shape.radius - shape.half[0]).abs() < 1e-3
        {
            painter.circle_filled(
                view.onto(shape.centre, z),
                (shape.half[0] * view.scale).max(1.0),
                colour,
            );
            continue;
        }
        let (sin, cos) = shape.rotation.sin_cos();
        let corners = [
            [-shape.half[0], -shape.half[1]],
            [shape.half[0], -shape.half[1]],
            [shape.half[0], shape.half[1]],
            [-shape.half[0], shape.half[1]],
        ]
        .map(|[x, y]| {
            [
                shape.centre[0] + x * cos - y * sin,
                shape.centre[1] + x * sin + y * cos,
            ]
        });
        painter.add(egui::Shape::convex_polygon(
            corners.map(|point| view.onto(point, z)).to_vec(),
            colour,
            egui::Stroke::NONE,
        ));
    }
}

fn colour32(colour: [f32; 4]) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        (colour[0].clamp(0.0, 1.0) * 255.0) as u8,
        (colour[1].clamp(0.0, 1.0) * 255.0) as u8,
        (colour[2].clamp(0.0, 1.0) * 255.0) as u8,
        (colour[3].clamp(0.0, 1.0) * 255.0) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Aperture, ApertureShape, Layer, Nm, ObjectKind, Point};

    fn board() -> Board {
        let mut board = Board::new();
        let mut outline = Layer::new("Edge", LayerKind::Outline, LayerSide::None);
        outline.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(0), Nm::new(0)),
                Point::new(Nm::new(50_000_000), Nm::new(0)),
                Point::new(Nm::new(50_000_000), Nm::new(30_000_000)),
                Point::new(Nm::new(0), Nm::new(30_000_000)),
            ],
            &[],
        );
        board.push(outline);

        let mut top = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        top.apertures.insert(
            10,
            Aperture {
                code: 10,
                shape: ApertureShape::Circle {
                    diameter: Nm::new(4_000_000),
                },
            },
        );
        top.add_object(
            ObjectKind::Flash,
            10,
            Nm::ZERO,
            &[Point::new(Nm::new(10_000_000), Nm::new(10_000_000))],
            &[],
        );
        top.add_object(
            ObjectKind::Trace,
            10,
            Nm::new(500_000),
            &[
                Point::new(Nm::new(10_000_000), Nm::new(10_000_000)),
                Point::new(Nm::new(30_000_000), Nm::new(10_000_000)),
            ],
            &[],
        );
        board.push(top);

        let mut bottom = Layer::new("B.Cu", LayerKind::Copper, LayerSide::Bottom);
        bottom.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(30_000_000), Nm::new(15_000_000)),
                Point::new(Nm::new(45_000_000), Nm::new(15_000_000)),
                Point::new(Nm::new(45_000_000), Nm::new(25_000_000)),
                Point::new(Nm::new(30_000_000), Nm::new(25_000_000)),
            ],
            &[],
        );
        board.push(bottom);

        let mut inner = Layer::new("In1.Cu", LayerKind::Copper, LayerSide::Inner);
        inner.add_object(
            ObjectKind::Region,
            0,
            Nm::ZERO,
            &[
                Point::new(Nm::new(1_000_000), Nm::new(1_000_000)),
                Point::new(Nm::new(5_000_000), Nm::new(1_000_000)),
                Point::new(Nm::new(5_000_000), Nm::new(5_000_000)),
            ],
            &[],
        );
        board.push(inner);
        board
    }

    #[test]
    fn a_recolour_repaints_the_artwork_without_rebuilding_it() {
        let board = board();
        let scene = Scene::build(&board);
        let mut artwork = Artwork::from_scene(&scene, &board);
        let copper = |artwork: &Artwork| {
            (
                artwork
                    .top
                    .triangles
                    .iter()
                    .map(|triangle| (triangle.a, triangle.b, triangle.c))
                    .collect::<Vec<_>>(),
                artwork
                    .top
                    .segments
                    .iter()
                    .map(|segment| (segment.a, segment.b, segment.half_width))
                    .collect::<Vec<_>>(),
                artwork
                    .top
                    .shapes
                    .iter()
                    .map(|shape| (shape.centre, shape.half, shape.radius, shape.rotation))
                    .collect::<Vec<_>>(),
                artwork.bottom.triangles.len(),
            )
        };
        let unmoved = copper(&artwork);

        artwork.recolour(1, [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0]);

        assert!(
            artwork
                .top
                .shapes
                .iter()
                .all(|shape| shape.colour == [0.0, 0.0, 1.0, 1.0]),
            "the pad takes the flash colour"
        );
        assert!(
            artwork
                .top
                .segments
                .iter()
                .all(|segment| segment.colour == [1.0, 1.0, 0.0, 1.0]),
            "the trace takes the draw colour"
        );
        assert_eq!(
            copper(&artwork),
            unmoved,
            "recolouring moves no copper of the preview"
        );
    }

    #[test]
    fn only_the_outer_copper_enters_the_preview() {
        let board = board();
        let scene = Scene::build(&board);
        let artwork = Artwork::from_scene(&scene, &board);
        assert_eq!(artwork.top.shapes.len(), 1);
        assert_eq!(artwork.top.segments.len(), 1);
        assert_eq!(artwork.bottom.triangles.len(), 2);
        assert!(artwork.top.triangles.is_empty());
    }

    #[test]
    fn a_thin_board_is_exaggerated_but_a_thick_one_is_not() {
        assert!(exaggeration(1.6, 100.0, 80.0) > 1.0);
        assert_eq!(exaggeration(20.0, 100.0, 80.0), 1.0);
        assert!(exaggeration(0.1, 100.0, 80.0) <= 8.0);
    }

    #[cfg(feature = "snapshots")]
    #[test]
    fn the_dark_3d_bottom_snapshot_matches() {
        let board = board();
        let artwork = Artwork::from_scene(&Scene::build(&board), &board);
        let localizer = Localizer::new("en").expect("localizer");
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(420.0, 300.0))
            .with_theme(egui::Theme::Dark)
            .wgpu()
            .build_ui(move |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter_at(rect);
                paint(
                    &painter,
                    rect,
                    &board,
                    &artwork,
                    Orbit {
                        yaw: 0.7,
                        pitch: -0.9,
                        zoom: 1.0,
                    },
                    &Theme::Dark,
                    &localizer,
                );
            });
        harness.run();
        harness.snapshot("scene3d_bottom_dark");
    }

    #[cfg(feature = "snapshots")]
    #[test]
    fn the_dark_3d_preview_snapshot_matches() {
        let board = board();
        let artwork = Artwork::from_scene(&Scene::build(&board), &board);
        let localizer = Localizer::new("en").expect("localizer");
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(420.0, 300.0))
            .with_theme(egui::Theme::Dark)
            .wgpu()
            .build_ui(move |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter_at(rect);
                paint(
                    &painter,
                    rect,
                    &board,
                    &artwork,
                    Orbit {
                        yaw: -0.7,
                        pitch: 0.9,
                        zoom: 1.0,
                    },
                    &Theme::Dark,
                    &localizer,
                );
            });
        harness.run();
        harness.snapshot("scene3d_dark");
    }
}
