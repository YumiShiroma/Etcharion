//! Block apertures: a whole image hidden inside one D-code.
//!
//! `%ABD12*%` … `%AB*%` reads a second Gerber image with its own format, units,
//! apertures and transform, and binds it to a D-code. A flash of that code draws
//! the image at the flash point. The reader builds the block in a temporary
//! layer with the same code that reads a file, then replays its objects — a
//! block that draws a hundred strokes stays one aperture, which is the point of
//! the construct.

use std::collections::HashMap;

use etcharion_model::{Aperture, Layer, Nm, ObjectKind, Point};

use crate::parser::Parser;

/// One object of a block aperture, in the block's own coordinates.
#[derive(Clone, Debug)]
pub(crate) struct BlockObject {
    kind: ObjectKind,
    aperture: u32,
    width: Nm,
    points: Vec<Point>,
    holes: Vec<Vec<Point>>,
    clear: bool,
    attributes: u32,
}

/// The state a block aperture set aside while its own image is read.
pub(crate) struct BlockOpen {
    code: u32,
    outer_layer: Layer,
    outer_apertures: HashMap<u32, Aperture>,
    outer_transform: crate::transform::Transform,
    outer_aperture_transform: crate::transform::Transform,
}

impl<'a> Parser<'a> {
    /// `%ABD12*%` opens a block aperture; a bare `%AB*%` closes the innermost.
    ///
    /// A block is a little image of its own: its own layer, apertures and
    /// transform. Block apertures can be defined inside another block and
    /// inherit the aperture table that surrounds them.
    pub(crate) fn block_command(&mut self, body: &[u8]) {
        if body.is_empty() {
            if let Some(open) = self.block.pop() {
                self.close_block(open);
            } else {
                self.stats.unsupported_commands += 1;
            }
            return;
        }
        let Some(code) = body
            .strip_prefix(b"D")
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|text| text.trim().parse::<u32>().ok())
        else {
            self.stats.unsupported_commands += 1;
            return;
        };
        let layer_name = self.layer.name.clone();
        let kind = self.layer.ty;
        let side = self.layer.side;
        let outer_layer =
            std::mem::replace(&mut self.layer, Layer::with_type(layer_name, kind, side));
        let outer_apertures = self.apertures.clone();
        self.apertures = outer_apertures.clone();
        self.turned.clear();
        self.block.push(BlockOpen {
            code,
            outer_layer,
            outer_apertures,
            outer_transform: self.transform,
            outer_aperture_transform: self.aperture_transform,
        });
        self.transform = crate::transform::Transform::default();
        self.aperture_transform = crate::transform::Transform::default();
    }

    /// Turns the block that was just read into objects a flash can replay.
    fn close_block(&mut self, open: BlockOpen) {
        let built = std::mem::replace(&mut self.layer, open.outer_layer);
        let block_apertures = std::mem::replace(&mut self.apertures, open.outer_apertures);
        self.transform = open.outer_transform;
        self.aperture_transform = open.outer_aperture_transform;
        self.turned.clear();
        let mut objects = Vec::with_capacity(built.objects.len());
        let mut moved = HashMap::new();
        for object in &built.objects {
            let code = *moved.entry(object.aperture).or_insert_with(|| {
                let code = self.next_turned;
                self.next_turned += 1;
                if let Some(aperture) = block_apertures.get(&object.aperture) {
                    self.apertures.insert(
                        code,
                        Aperture {
                            code,
                            shape: aperture.shape.clone(),
                        },
                    );
                }
                code
            });
            // The block's attribute pool is discarded with its layer. Intern
            // the set again in the outer layer, so `.N` survives and cannot
            // point at an unrelated set there.
            let attributes = built
                .object_attributes(object)
                .map_or(0, |attributes| self.layer.intern_attributes(attributes));
            objects.push(BlockObject {
                kind: object.kind,
                aperture: code,
                width: object.width,
                points: built.object_points(object).to_vec(),
                holes: built.object_holes(object).map(<[Point]>::to_vec).collect(),
                clear: object.clear,
                attributes,
            });
        }
        // The pending attribute id belonged to the discarded pool; the next
        // object in the outer image must intern its own.
        self.attribute_code = None;
        self.stats.blocks += 1;
        self.blocks.insert(open.code, objects);
    }

    /// Draws a block aperture at the point that flashed it.
    pub(crate) fn replay_block(&mut self, code: u32, point: Point) {
        // Borrowed, not cloned: a flash of a busy block used to copy every
        // object's points and holes only to move them once.
        let Some(count) = self.blocks.get(&code).map(|objects| objects.len() as u64) else {
            return;
        };
        // A block is the same amplification as `SR`: one flash can add every
        // object of the block, so the budget is checked before the copies.
        if !self.within_object_budget(count) {
            return;
        }
        let apertures = self
            .blocks
            .get(&code)
            .map(|objects| {
                objects
                    .iter()
                    .map(|object| object.aperture)
                    .collect::<std::collections::BTreeSet<_>>()
            })
            .unwrap_or_default();
        let mut turned_apertures = HashMap::new();
        for original in apertures {
            let turned = self.transformed_aperture(original);
            turned_apertures.insert(original, turned);
        }
        let width_scale = self.aperture_transform.scale * self.transform.scale;
        let Some(objects) = self.blocks.get(&code) else {
            return;
        };
        let place = |at: Point| {
            let rotated = self.aperture_transform.vector(at);
            let turned = self.transform.vector(rotated);
            Point::new(
                Nm::new(turned.x.get().saturating_add(point.x.get())),
                Nm::new(turned.y.get().saturating_add(point.y.get())),
            )
        };
        for object in objects {
            let moved = object
                .points
                .iter()
                .map(|at| place(*at))
                .collect::<Vec<_>>();
            let holes = object
                .holes
                .iter()
                .map(|ring| ring.iter().map(|at| place(*at)).collect::<Vec<_>>())
                .collect::<Vec<_>>();
            let width = if (width_scale - 1.0).abs() > f64::EPSILON {
                Nm::new((object.width.get() as f64 * width_scale).round() as i64)
            } else {
                object.width
            };
            let aperture = turned_apertures
                .get(&object.aperture)
                .copied()
                .unwrap_or(object.aperture);
            self.layer.add_object_with_polarity(
                object.kind,
                aperture,
                width,
                &moved,
                &holes.iter().map(Vec::as_slice).collect::<Vec<_>>(),
                object.clear,
            );
            if let Some(added) = self.layer.objects.last_mut() {
                added.attributes = object.attributes;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_blocks_inherit_outer_apertures_and_replay() {
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,1.000000*%\n\
%ABD100*%\nD10*\nX0Y0D03*\n%AB*%\n\
%ABD101*%\nD100*\nX0Y0D03*\nX2000000Y0D03*\n%AB*%\n\
D101*\nX10000000Y0D03*\nM02*\n";
        let parsed = crate::parse("nested.gbr", text).unwrap();
        assert_eq!(parsed.stats.unsupported_commands, 0);
        assert_eq!(parsed.layer.len(), 2, "two nested flashes replayed");
        let points = parsed.layer.object_points(&parsed.layer.objects[0]);
        assert_eq!(points[0].x, Nm::new(10_000_000));
        let points = parsed.layer.object_points(&parsed.layer.objects[1]);
        assert_eq!(points[0].x, Nm::new(12_000_000));
    }

    #[test]
    fn a_block_flash_shares_the_object_budget() {
        // One block object, cloned to a block larger than the budget. The
        // flash has to refuse before it copies anything into the layer.
        let text = b"%FSLAX36Y36*%\n%MOMM*%\n\
%ABD12*%\n%FSLAX36Y36*%\n%MOMM*%\n%ADD10C,0.500000*%\nD10*\n\
X0Y0D02*\nX1000000Y0D01*\n%AB*%\nM02*\n";
        let mut parser = Parser::new("block.gbr", text);
        parser.run();
        let template = parser
            .blocks
            .get(&12)
            .and_then(|objects| objects.first())
            .cloned()
            .expect("the block was read");
        parser
            .blocks
            .insert(12, vec![template; crate::MAX_OBJECTS as usize + 1]);
        parser.replay_block(12, Point::ORIGIN);
        assert!(parser.layer.objects.is_empty(), "the flash copied part");
        assert!(matches!(
            parser.limit,
            Some(crate::GerberError::Limit { what: "objects", value, max, .. })
                if value == crate::MAX_OBJECTS + 1 && max == crate::MAX_OBJECTS
        ));
    }
}
