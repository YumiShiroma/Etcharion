//! Apertures, macros and the file format header.

use super::*;

impl<'a> Parser<'a> {
    /// The aperture a flash draws with, rebuilt when a transform is in force.
    pub(super) fn flash_aperture(&mut self) -> u32 {
        if self.transform.is_identity() {
            return self.aperture;
        }
        let Some(shape) = self.apertures.get(&self.aperture).map(|a| a.shape.clone()) else {
            return self.aperture;
        };
        let key = (self.aperture, self.transform.key());
        if let Some(code) = self.turned.get(&key) {
            return *code;
        }
        let Some(turned) = self.transform.shape(&shape) else {
            self.stats.unsupported_commands += 1;
            return self.aperture;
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
                b'P' => ApertureShape::Polygon {
                    diameter: length(&raw, 0, self.scale),
                    vertices: raw
                        .get(1)
                        .and_then(|field| parse_f64(field))
                        .map_or(0, |value| value.max(0.0) as u32),
                    rotation: Deg::new(
                        raw.get(2).and_then(|field| parse_f64(field)).unwrap_or(0.0),
                    ),
                },
                _ => ApertureShape::Unsupported,
            }
        } else {
            let macro_name = String::from_utf8_lossy(name).trim().to_owned();
            match self.macros.get(&macro_name) {
                Some(definition) => {
                    let params = split_params(&content[index.min(content.len())..])
                        .iter()
                        .map(|field| parse_f64(field).unwrap_or(0.0))
                        .collect::<Vec<_>>();
                    let shapes = aperture_macro::evaluate(definition, &params, self.scale);
                    let folded =
                        crate::macro_outline::normalize(&macro_name, &params, self.scale, &shapes)
                            .or_else(|| {
                                let folded = crate::macro_outline::outline(&shapes);
                                if folded.is_some() {
                                    self.stats.macro_outlines += 1;
                                }
                                folded
                            });
                    folded.unwrap_or(ApertureShape::Macro { shapes })
                }
                None => {
                    self.stats.unknown_macros += 1;
                    ApertureShape::Unsupported
                }
            }
        };

        self.apertures.insert(code, Aperture { code, shape });
    }
}
