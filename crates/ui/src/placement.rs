//! Add flash: choose a D-code, then click pads onto the chosen layer.
//!
//! The tool follows the tool-first order — the tool is armed, the D-code is
//! chosen from the strip or the apertures table, and only then does a click
//! place anything. It stays armed until `Esc`, because a row of pads is one
//! gesture, not one placement per arming.

use crate::tool_strip::FlashDraft;
use crate::*;
use etcharion_model::Layer;

/// The armed placement tool: where the next pad lands and which D-code it uses.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FlashPlace {
    /// Layer the pads land on.
    pub(crate) layer: Option<usize>,
    /// D-code chosen in the strip or the apertures tab.
    pub(crate) code: Option<u32>,
    /// Cursor position the preview was built for, so it is rebuilt only when
    /// the pointer moves.
    pub(crate) preview: Option<[f32; 2]>,
}

impl FlashPlace {
    /// Whether the tool is armed.
    pub(crate) fn armed(&self) -> bool {
        self.layer.is_some()
    }

    /// Takes the remembered D-code, or falls back to no code.
    ///
    /// A code remembered on another layer is not this layer's aperture: keeping
    /// it would make the click fail, so the strip shows "new aperture" instead.
    pub(crate) fn adopt(&mut self, layer: &Layer, remembered: Option<u32>) {
        self.code = code_on(layer, remembered);
        self.preview = None;
    }

    /// Chooses a code the layer owns; a foreign code leaves the choice alone.
    pub(crate) fn choose(&mut self, layer: &Layer, code: u32) -> bool {
        if code == 0 || !layer.apertures.contains_key(&code) {
            return false;
        }
        self.code = Some(code);
        self.preview = None;
        true
    }

    /// Builds the draft aperture on the layer and selects it.
    pub(crate) fn add_aperture(&mut self, layer: &mut Layer, draft: FlashDraft) -> u32 {
        let code = draft.alloc(layer);
        self.code = Some(code);
        self.preview = None;
        code
    }
}

/// Keeps a remembered D-code only when the layer still owns it.
pub(crate) fn code_on(layer: &Layer, remembered: Option<u32>) -> Option<u32> {
    remembered.filter(|code| *code != 0 && layer.apertures.contains_key(code))
}

/// Whether a mode offers the placement tools.
///
/// DFM has its own repair tools; the generic Add flash menu is not one of them.
pub(crate) fn available(mode: Mode) -> bool {
    mode != Mode::Dfm
}

impl Shell {
    /// Arms the tool on the selection's layer, or the active one.
    pub(crate) fn arm_flash_place(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let layer = self
            .selection
            .map(|hit| hit.layer)
            .or(self.active_layer)
            .filter(|index| *index < self.board.layers.len());
        let Some(layer) = layer else {
            self.saved = Some(self.localizer.tr("flash-needs-layer"));
            return;
        };
        if self.refuse_locked(layer) {
            return;
        }
        // One tool at a time: a draw gesture, a command or another placement
        // must not keep the clicks the flash strip now describes.
        self.disarm_all();
        let mut flash = FlashPlace {
            layer: Some(layer),
            code: None,
            preview: None,
        };
        let remembered = self.layout.flash_code;
        flash.adopt(&self.board.layers[layer], remembered);
        let adopted = flash.code;
        self.ui.flash = flash;
        // The D-code list is the fourth panel's Apertures tab: show it, and the
        // right stack if the user had collapsed it.
        self.menus.table_tab = 1;
        self.layout.right.collapsed = false;
        self.saved = Some(if remembered.is_some() && adopted.is_none() {
            self.localizer.tr("strip-flash-fallback")
        } else {
            self.flash_status().unwrap_or_default()
        });
        self.refresh_overlay();
    }

    /// Leaves the tool without touching the board.
    pub(crate) fn leave_flash_place(&mut self) {
        if !self.ui.flash.armed() {
            return;
        }
        self.ui.flash = FlashPlace::default();
        self.refresh_overlay();
    }

    /// Chooses the D-code the next clicks place.
    pub(crate) fn choose_flash_code(&mut self, code: u32) {
        let Some(index) = self.ui.flash.layer else {
            return;
        };
        let Some(layer) = self.board.layers.get(index) else {
            return;
        };
        if !self.ui.flash.choose(layer, code) {
            return;
        }
        self.layout.flash_code = Some(code);
        self.saved = Some(self.flash_status().unwrap_or_default());
        self.refresh_overlay();
    }

    /// Builds the strip's draft aperture on the armed layer and selects it.
    pub(crate) fn add_flash_aperture(&mut self) {
        if self.panel_read_only() {
            return;
        }
        let Some(index) = self.ui.flash.layer else {
            return;
        };
        if self.refuse_locked(index) {
            return;
        }
        let draft = self.layout.flash_draft;
        let Some(layer) = self.board.layers.get_mut(index) else {
            return;
        };
        let code = self.ui.flash.add_aperture(layer, draft);
        let name = layer.name.clone();
        self.layout.flash_code = Some(code);
        self.rebuild();
        self.saved = Some(format!("D{code} · {name}"));
        self.refresh_overlay();
    }

    /// Places one pad at `at`, one commit; the tool stays armed.
    pub(crate) fn place_flash(&mut self, at: Point) {
        if self.panel_read_only() {
            return;
        }
        let (Some(layer), Some(code)) = (self.ui.flash.layer, self.ui.flash.code) else {
            return;
        };
        if self.refuse_locked(layer) {
            return;
        }
        match etcharion_ops::place_flash(&mut self.board, &mut self.history, layer, code, at) {
            Ok(_) => {
                let name = self
                    .board
                    .layers
                    .get(layer)
                    .map_or_else(String::new, |row| row.name.clone());
                self.rebuild();
                self.saved = Some(format!("D{code} · {name}"));
            }
            Err(error) => self.saved = Some(format!("add flash: {error}")),
        }
    }

    /// One line for the status panel while the tool is armed.
    pub(crate) fn flash_status(&self) -> Option<String> {
        let layer = self.ui.flash.layer?;
        let name = self
            .board
            .layers
            .get(layer)
            .map_or_else(String::new, |row| row.name.clone());
        Some(match self.ui.flash.code {
            Some(code) => format!(
                "{} D{code} · {name} · {}",
                self.localizer.tr("action-add-flash"),
                self.localizer.tr("flash-click")
            ),
            None => format!(
                "{} · {}",
                self.localizer.tr("action-add-flash"),
                self.localizer.tr("flash-choose-code")
            ),
        })
    }

    /// Adds the hatched, outlined copy of the chosen aperture under the cursor
    /// to the overlay: the pad is seen before it lands.
    pub(crate) fn flash_preview(&self, lines: &mut Vec<([f32; 2], [f32; 2])>) {
        let (Some(layer), Some(code)) = (self.ui.flash.layer, self.ui.flash.code) else {
            return;
        };
        let Some(world) = self.cursor.world else {
            return;
        };
        let Some(rings) = self
            .board
            .layers
            .get(layer)
            .and_then(|row| row.apertures.get(&code))
            .and_then(|aperture| aperture.shape.outline())
        else {
            return;
        };
        let placed = rings
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|point| {
                        [
                            point.x.get() as f32 / 1e6 + world[0],
                            point.y.get() as f32 / 1e6 + world[1],
                        ]
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        // Six screen points between hatch lines, whatever the zoom.
        let spacing = (6.0 / self.camera.scale.max(1e-4)).max(0.001);
        lines.extend(crate::hatch::hatch(
            &placed,
            spacing,
            std::f32::consts::FRAC_PI_4,
        ));
        for ring in &placed {
            for pair in ring.windows(2) {
                lines.push((pair[0], pair[1]));
            }
            if let (Some(first), Some(last)) = (ring.first(), ring.last()) {
                lines.push((*last, *first));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{
        Aperture, ApertureShape, Board, LayerKind, LayerSide, Nm, ObjectKind, Point,
    };
    use etcharion_ops::History;

    fn circle(code: u32) -> Aperture {
        Aperture {
            code,
            shape: ApertureShape::Circle {
                diameter: Nm::new(500_000),
            },
        }
    }

    #[test]
    fn dfm_does_not_reuse_the_generic_add_menu() {
        assert!(available(Mode::Cam));
        assert!(!available(Mode::Dfm));
    }

    #[test]
    fn choosing_a_listed_aperture_sets_the_flash_code() {
        let mut layer = Layer::default();
        layer.apertures.insert(12, circle(12));
        let mut place = FlashPlace::default();
        assert!(place.choose(&layer, 12));
        assert_eq!(place.code, Some(12));
        // A code the layer does not own is refused, not trusted.
        assert!(!place.choose(&layer, 99));
        assert_eq!(place.code, Some(12));
    }

    #[test]
    fn a_new_flash_aperture_starts_at_ten_and_becomes_the_choice() {
        let mut layer = Layer::default();
        let mut place = FlashPlace::default();
        let first = place.add_aperture(&mut layer, FlashDraft::default());
        let second = place.add_aperture(&mut layer, FlashDraft::default());
        assert!(first >= 10);
        assert_eq!(second, first + 1);
        assert_eq!(place.code, Some(second));
        assert!(layer.apertures.contains_key(&second));
    }

    #[test]
    fn a_layer_switch_without_the_remembered_code_falls_back_to_a_new_aperture() {
        let mut top = Layer::default();
        top.apertures.insert(10, circle(10));
        let bottom = Layer::new("bottom", LayerKind::Copper, LayerSide::Bottom);
        let mut place = FlashPlace::default();
        place.adopt(&top, Some(10));
        assert_eq!(place.code, Some(10));
        place.adopt(&bottom, Some(10));
        assert_eq!(place.code, None, "a foreign D-code is not flashed");
    }

    #[test]
    fn the_flash_op_places_a_pad_with_the_chosen_code() {
        let mut board = Board::new();
        let mut layer = Layer::new("top", LayerKind::Copper, LayerSide::Top);
        layer.apertures.insert(12, circle(12));
        board.push(layer);
        let mut history = History::new(4);
        let index =
            etcharion_ops::place_flash(&mut board, &mut history, 0, 12, Point::ORIGIN).unwrap();
        let object = board.layers[0].objects[index];
        assert_eq!(object.kind, ObjectKind::Flash);
        assert_eq!(object.aperture, 12);
    }
}
