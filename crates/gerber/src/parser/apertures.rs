//! Apertures, macros and the file format header.

use super::*;

impl<'a> Parser<'a> {
    /// The aperture a flash draws with, rebuilt under the aperture and image
    /// transforms.
    pub(super) fn flash_aperture(&mut self) -> u32 {
        self.transformed_aperture(self.aperture)
    }

    /// Returns the code of an aperture under the current transforms, sharing
    /// the rebuilt shape by original code and both transform keys.
    pub(crate) fn transformed_aperture(&mut self, original: u32) -> u32 {
        if self.aperture_transform.is_identity() && self.transform.is_identity() {
            return original;
        }
        let key = (
            original,
            self.aperture_transform.key(),
            self.transform.key(),
        );
        if let Some(code) = self.turned.get(&key) {
            return *code;
        }
        let Some(shape) = self.apertures.get(&original).map(|a| a.shape.clone()) else {
            return original;
        };
        let shaped = if self.aperture_transform.is_identity() {
            Some(shape)
        } else {
            self.aperture_transform.shape(&shape)
        };
        let shaped = match shaped {
            Some(shape) if self.transform.is_identity() => Some(shape),
            Some(shape) => self.transform.shape(&shape),
            None => None,
        };
        let Some(turned) = shaped else {
            self.stats.unsupported_commands += 1;
            return original;
        };
        let code = self.next_turned;
        self.next_turned += 1;
        self.turned.insert(key, code);
        self.apertures.insert(
            code,
            Aperture {
                code,
                shape: turned,
            },
        );
        code
    }

    pub(super) fn parse_format(&mut self, content: &[u8]) {
        self.format.trailing = contains(content, b"T");
        let mut index = 2;
        while index < content.len() {
            match content[index] {
                b'X' => {
                    index += 1;
                    let (integer, decimal, next) = read_format_digits(content, index);
                    self.format.x_int = integer;
                    self.format.x_dec = decimal;
                    index = next;
                }
                b'Y' => {
                    index += 1;
                    let (integer, decimal, next) = read_format_digits(content, index);
                    self.format.y_int = integer;
                    self.format.y_dec = decimal;
                    index = next;
                }
                _ => index += 1,
            }
        }
    }

    /// `%ADD10P,<diameter>X<vertices>X<rotation>*%`, with the vertex count
    /// refused above the declared maximum.
    fn polygon_aperture(&mut self, raw: &[&[u8]]) -> ApertureShape {
        let vertices = raw
            .get(1)
            .and_then(|field| parse_f64(field))
            .map_or(0, |value| value.max(0.0) as u32);
        if u64::from(vertices) > crate::MAX_POLYGON_VERTICES {
            self.refuse(
                "polygon vertices",
                u64::from(vertices),
                crate::MAX_POLYGON_VERTICES,
            );
            return ApertureShape::Unsupported;
        }
        ApertureShape::Polygon {
            diameter: length(raw, 0, self.scale),
            vertices,
            rotation: Deg::new(raw.get(2).and_then(|field| parse_f64(field)).unwrap_or(0.0)),
        }
    }

    /// `%ADD10<name>,<params>*%` for a macro the file defined, folded to one
    /// outline when its parts make exactly that.
    fn macro_aperture(&mut self, name: &str, raw: &[u8]) -> ApertureShape {
        let Some(definition) = self.macros.get(name).cloned() else {
            self.stats.unknown_macros += 1;
            return ApertureShape::Unsupported;
        };
        let params = split_params(raw)
            .iter()
            .map(|field| parse_f64(field).unwrap_or(0.0))
            .collect::<Vec<_>>();
        match aperture_macro::evaluate_checked(&definition, &params, self.scale) {
            Ok(shapes) => {
                let folded = crate::macro_outline::normalize(name, &params, self.scale, &shapes)
                    .or_else(|| {
                        let folded = crate::macro_outline::outline(&shapes);
                        if folded.is_some() {
                            self.stats.macro_outlines += 1;
                        }
                        folded
                    });
                folded.unwrap_or(ApertureShape::Macro { shapes })
            }
            Err(limit) => {
                self.refuse(limit.what, limit.value, limit.max);
                ApertureShape::Unsupported
            }
        }
    }

    pub(super) fn parse_macro(&mut self, content: &[u8]) {
        let body = &content[2..];
        let name_end = body
            .iter()
            .position(|&byte| byte == b'*')
            .unwrap_or(body.len());
        let name = String::from_utf8_lossy(&body[..name_end]).trim().to_owned();
        if name.is_empty() {
            return;
        }
        let definition = aperture_macro::parse_macro(body);
        self.stats.macro_primitives_dropped += definition.dropped;
        self.macros.insert(name, definition);
    }

    pub(super) fn parse_aperture(&mut self, content: &[u8]) {
        let mut index = 2;
        while content.get(index) == Some(&b'D') {
            index += 1;
        }
        let Some(code) = read_uint(content, &mut index) else {
            return;
        };
        if index >= content.len() {
            return;
        }

        let name_start = index;
        while index < content.len() && content[index] != b',' && content[index] != b'*' {
            index += 1;
        }
        let name = &content[name_start..index];

        let shape = if let [shape] = name {
            let raw = split_params(&content[index.min(content.len())..]);
            match *shape {
                b'C' => ApertureShape::Circle {
                    diameter: length(&raw, 0, self.scale),
                },
                b'R' => ApertureShape::Rectangle {
                    width: length(&raw, 0, self.scale),
                    height: length(&raw, 1, self.scale),
                    rotation: etcharion_model::Deg::ZERO,
                    corner: etcharion_model::CornerStyle::Square,
                    mirror: etcharion_model::Mirror::None,
                    corner_size: etcharion_model::Nm::ZERO,
                },
                b'O' => ApertureShape::Obround {
                    width: length(&raw, 0, self.scale),
                    height: length(&raw, 1, self.scale),
                    rotation: etcharion_model::Deg::ZERO,
                },
                b'P' => self.polygon_aperture(&raw),
                _ => ApertureShape::Unsupported,
            }
        } else {
            let macro_name = String::from_utf8_lossy(name).trim().to_owned();
            let raw = &content[index.min(content.len())..];
            self.macro_aperture(&macro_name, raw)
        };

        self.apertures.insert(code, Aperture { code, shape });
    }
}
