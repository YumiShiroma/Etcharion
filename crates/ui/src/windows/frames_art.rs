//! The drawing of a stencil frame wherever the interface shows it.
//!
//! The library thumbnail, the card's preview and the canvas placement all read
//! the same `FrameArtwork`. Painting is a function of numbers — a layer, a
//! rectangle and a colour — so a rectangle and a referenced Gerber are exercised
//! without a shell or a GPU.

use crate::frame_book::FrameEntry;
use crate::panels::layers::colour32;
use crate::view::View;
use crate::*;

/// The colours one frame thumbnail is drawn with.
pub(crate) struct ThumbInk {
    /// The field inside the 1-point border.
    pub(crate) field: egui::Color32,
    /// The border, the accent while the frame is chosen.
    pub(crate) border: egui::Color32,
    /// The contour itself.
    pub(crate) contour: egui::Color32,
    /// The centre cross.
    pub(crate) cross: egui::Color32,
    /// The dot at the centre.
    pub(crate) accent: egui::Color32,
}

/// Draws a frame's contour into `rect` with its centre cross.
///
/// `None` keeps the field, the border and the cross: a chosen entry whose file
/// cannot be read still occupies the same square. Returns the number of
/// contour segments painted, so a test can tell a drawing from an empty field.
pub(crate) fn paint_thumbnail(
    painter: &egui::Painter,
    rect: egui::Rect,
    layer: Option<&etcharion_model::Layer>,
    ink: &ThumbInk,
) -> usize {
    painter.rect_filled(rect, 5.0, ink.field);
    painter.rect_stroke(
        rect,
        5.0,
        egui::Stroke::new(1.0, ink.border),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink(5.0);
    let segments = paint_scaled(painter, inner, layer, ink.contour);
    let centre = inner.center();
    painter.line_segment(
        [
            centre + egui::vec2(-6.0, 0.0),
            centre + egui::vec2(6.0, 0.0),
        ],
        egui::Stroke::new(1.0, ink.cross),
    );
    painter.line_segment(
        [
            centre + egui::vec2(0.0, -6.0),
            centre + egui::vec2(0.0, 6.0),
        ],
        egui::Stroke::new(1.0, ink.cross),
    );
    painter.circle_filled(centre, 1.6, ink.accent);
    segments
}

/// The placeholder contour: a dashed edge and the centre cross.
///
/// It marks an entry that has no drawing to show — the empty card and a broken
/// reference — without pretending to be the frame's own artwork.
pub(crate) fn paint_placeholder(
    painter: &egui::Painter,
    rect: egui::Rect,
    ink: &ThumbInk,
) -> usize {
    painter.rect_filled(rect, 5.0, ink.field);
    painter.rect_stroke(
        rect,
        5.0,
        egui::Stroke::new(1.0, ink.border),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink(8.0);
    let dash = 3.0;
    let mut painted = 0;
    let mut x = inner.left();
    while x < inner.right() {
        let end = (x + dash).min(inner.right());
        for y in [inner.top(), inner.bottom()] {
            painter.line_segment(
                [egui::pos2(x, y), egui::pos2(end, y)],
                egui::Stroke::new(1.0, ink.contour),
            );
            painted += 1;
        }
        x += dash * 2.0;
    }
    let mut y = inner.top();
    while y < inner.bottom() {
        let end = (y + dash).min(inner.bottom());
        for x in [inner.left(), inner.right()] {
            painter.line_segment(
                [egui::pos2(x, y), egui::pos2(x, end)],
                egui::Stroke::new(1.0, ink.contour),
            );
            painted += 1;
        }
        y += dash * 2.0;
    }
    let centre = inner.center();
    painter.line_segment(
        [
            centre + egui::vec2(-6.0, 0.0),
            centre + egui::vec2(6.0, 0.0),
        ],
        egui::Stroke::new(1.0, ink.cross),
    );
    painter.line_segment(
        [
            centre + egui::vec2(0.0, -6.0),
            centre + egui::vec2(0.0, 6.0),
        ],
        egui::Stroke::new(1.0, ink.cross),
    );
    painted + 2
}

/// Draws a layer's centrelines scaled into `rect`, centred on the layer origin.
fn paint_scaled(
    painter: &egui::Painter,
    rect: egui::Rect,
    layer: Option<&etcharion_model::Layer>,
    ink: egui::Color32,
) -> usize {
    let Some(layer) = layer else {
        return 0;
    };
    let Some(bounds) = layer.bounds() else {
        return 0;
    };
    let width = bounds.width().get().max(1) as f32;
    let height = bounds.height().get().max(1) as f32;
    let scale = (rect.width() / width).min(rect.height() / height);
    let to_screen = |point: etcharion_model::Point| {
        egui::pos2(
            rect.center().x + point.x.get() as f32 * scale,
            rect.center().y - point.y.get() as f32 * scale,
        )
    };
    let stroke = egui::Stroke::new(1.2, ink);
    let mut painted = 0;
    for object in &layer.objects {
        for pair in layer.object_points(object).windows(2) {
            painter.line_segment([to_screen(pair[0]), to_screen(pair[1])], stroke);
            painted += 1;
        }
    }
    painted
}

/// Draws a frame layer centred on `datum`, in millimetres of world space.
pub(crate) fn paint_placed(
    painter: &egui::Painter,
    view: View,
    layer: &etcharion_model::Layer,
    datum: Point,
    ink: egui::Color32,
) {
    let offset = [
        datum.x.get() as f64 / 1_000_000.0,
        datum.y.get() as f64 / 1_000_000.0,
    ];
    let world = |point: etcharion_model::Point| {
        [
            offset[0] + point.x.get() as f64 / 1_000_000.0,
            offset[1] + point.y.get() as f64 / 1_000_000.0,
        ]
    };
    let stroke = egui::Stroke::new(1.2, ink);
    for object in &layer.objects {
        for pair in layer.object_points(object).windows(2) {
            let from = world(pair[0]);
            let to = world(pair[1]);
            painter.line_segment(
                [
                    view.screen([from[0] as f32, from[1] as f32]),
                    view.screen([to[0] as f32, to[1] as f32]),
                ],
                stroke,
            );
        }
    }
}

/// The stencil frame's own drawings: the card thumbnail and the canvas layer.
impl Shell {
    pub(crate) fn frame_ink(&self, chosen: bool, broken: bool) -> ThumbInk {
        let contour = if broken {
            self.theme.danger()
        } else {
            colour32(self.layout.stencil_frame_colours.draw)
        };
        let border = if broken {
            self.theme.danger()
        } else if chosen {
            self.theme.accent()
        } else {
            self.theme.panel_stroke()
        };
        ThumbInk {
            field: self.theme.field(),
            border,
            contour,
            cross: self.theme.text_secondary(),
            accent: colour32(self.layout.stencil_frame_colours.flash),
        }
    }

    /// The empty card's placeholder: the shape a frame will take.
    pub(crate) fn paint_empty_frame_thumbnail(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
    ) {
        let ink = self.frame_ink(false, false);
        self::paint_placeholder(painter, rect, &ink);
    }

    /// The chosen frame's thumbnail: the card's own artwork, scaled.
    pub(crate) fn paint_frame_thumbnail(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        entry: &FrameEntry,
    ) {
        let ink = self.frame_ink(true, false);
        let artwork = self.ui.frames.artwork(entry).ok();
        paint_thumbnail(painter, rect, artwork.map(|artwork| &artwork.layer), &ink);
    }

    /// Draws the frame over the canvas, in Stencil mode only.
    pub(crate) fn paint_stencil_frame(&mut self, painter: &egui::Painter, rect: egui::Rect) {
        if self.mode != Mode::Stencil || !self.layout.show_stencil_frame {
            return;
        }
        let Some(entry) = self.current_frame() else {
            return;
        };
        let datum = crate::origins_ui::datum(Mode::Stencil, self.board.origins);
        let colour = colour32(self.layout.stencil_frame_colours.draw);
        let view = View::new(*self.camera, rect, self.editors.ppp);
        if let Ok(artwork) = self.ui.frames.artwork(&entry) {
            paint_placed(painter, view, &artwork.layer, datum, colour);
        }
        // The origin marker says which point the frame is centred on.
        let centre = view.screen([datum.x.get() as f32 / 1e6, datum.y.get() as f32 / 1e6]);
        painter.line_segment(
            [
                centre + egui::vec2(-5.0, 0.0),
                centre + egui::vec2(5.0, 0.0),
            ],
            egui::Stroke::new(1.0, self.theme.accent()),
        );
        painter.line_segment(
            [
                centre + egui::vec2(0.0, -5.0),
                centre + egui::vec2(0.0, 5.0),
            ],
            egui::Stroke::new(1.0, self.theme.accent()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_book::{FrameEntry, FrameKind};

    /// A rectangle 10 × 6 mm drawn with a 0.1 mm line.
    const FRAME: &str = "\
%FSLAX46Y46*%
%MOMM*%
%ADD10C,0.100000*%
D10*
X0Y0D02*
G01*
X10000000Y0D01*
X10000000Y6000000D01*
X0Y6000000D01*
X0Y0D01*
M02*
";

    fn rectangle() -> FrameEntry {
        FrameEntry {
            id: "frame-1".to_owned(),
            name: "737 square".to_owned(),
            kind: FrameKind::Rectangle {
                width_mm: 737.0,
                height_mm: 737.0,
                corner_mm: 1.0,
                line_mm: 1.0,
            },
        }
    }

    fn referenced(dir: &tempfile::TempDir) -> FrameEntry {
        let path = dir.path().join("frame.gbr");
        std::fs::write(&path, FRAME).unwrap();
        FrameEntry {
            id: "frame-2".to_owned(),
            name: "Frame".to_owned(),
            kind: FrameKind::Gerber {
                path,
                width_mm: 10.1,
                height_mm: 6.1,
                segments: 4,
                arcs: 0,
            },
        }
    }

    fn ink() -> ThumbInk {
        let theme = Theme::Dark;
        ThumbInk {
            field: theme.field(),
            border: theme.panel_stroke(),
            contour: theme.text_secondary(),
            cross: theme.text_secondary(),
            accent: theme.accent(),
        }
    }

    #[test]
    fn the_thumbnail_draws_a_rectangle_and_a_referenced_frame() {
        let dir = tempfile::tempdir().unwrap();
        let entries = [rectangle(), referenced(&dir)];
        let artworks = entries
            .iter()
            .map(|entry| entry.artwork().expect("the frame is readable"))
            .collect::<Vec<_>>();
        let ink = ink();
        let mut painted = [0usize; 2];
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            for (index, artwork) in artworks.iter().enumerate() {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                painted[index] = paint_thumbnail(ui.painter(), rect, Some(&artwork.layer), &ink);
            }
        });
        output.textures_delta.clear();
        assert!(painted[0] > 1, "the rectangle painted {painted:?}");
        assert!(painted[1] > 1, "the Gerber painted {painted:?}");
    }

    #[test]
    fn the_placeholder_paints_without_artwork() {
        let ink = ink();
        let mut painted = 0;
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
            painted = paint_placeholder(ui.painter(), rect, &ink);
        });
        output.textures_delta.clear();
        assert!(painted > 1, "the placeholder painted {painted}");
    }
}
