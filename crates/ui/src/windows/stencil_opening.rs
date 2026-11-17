//! The opening size and placement of the stencil editor.
//!
//! Creation decides what the base is: a hand-typed shape, the pad itself, the
//! pad scaled, or the pad extended by a heel and a toe. Compensation then grows
//! that base, and an asymmetric compensation also moves the opening off the pad
//! centre. Keeping the arithmetic here makes it testable without a `Shell`.

use super::stencil_paste::{PasteCreation, StencilPasteUi};
use super::stencil_widgets::field;
use crate::*;

/// The opening size in millimetres: width, height and corner radius.
pub(super) fn opening_size_mm(paste: &StencilPasteUi) -> (f32, f32, f32) {
    let (mut width, mut height, mut radius) = match paste.creation {
        PasteCreation::ChangeShape => (paste.width_mm, paste.height_mm, paste.radius_mm),
        PasteCreation::Offset => (paste.base_w, paste.base_h, paste.radius_mm),
        PasteCreation::Scale => {
            let scale = paste.scale_percent / 100.0;
            (
                paste.base_w * scale,
                paste.base_h * scale,
                paste.radius_mm * scale,
            )
        }
        PasteCreation::HeelToe => {
            let extra = paste.heel_mm + paste.toe_mm;
            if heel_toe_along_x(paste.base_w, paste.base_h) {
                (paste.base_w + extra, paste.base_h, paste.radius_mm)
            } else {
                (paste.base_w, paste.base_h + extra, paste.radius_mm)
            }
        }
    };
    if paste.symmetrical {
        let compensation = paste.compensation_mm;
        width += compensation * 2.0;
        height += compensation * 2.0;
        radius += compensation;
    } else {
        width += paste.left_mm + paste.right_mm;
        height += paste.up_mm + paste.down_mm;
    }
    (width.max(0.001), height.max(0.001), radius.max(0.0))
}

/// The opening centre relative to the pad centre, in millimetres.
///
/// A negative `down` or `left` shrinks that side, and the opening moves towards
/// the larger side by half the difference. Heel and toe move it along the pad's
/// long axis by the same half-difference.
pub(super) fn opening_shift_mm(paste: &StencilPasteUi) -> (f32, f32) {
    let (mut dx, mut dy) = if paste.symmetrical {
        (0.0, 0.0)
    } else {
        (
            (paste.right_mm - paste.left_mm) * 0.5,
            (paste.up_mm - paste.down_mm) * 0.5,
        )
    };
    if paste.creation == PasteCreation::HeelToe {
        let offset = (paste.toe_mm - paste.heel_mm) * 0.5;
        if heel_toe_along_x(paste.base_w, paste.base_h) {
            dx += offset;
        } else {
            dy += offset;
        }
    }
    (dx, dy)
}

impl Shell {
    /// The opening size in millimetres: width, height and corner radius.
    pub(super) fn stencil_opening(&self) -> (f32, f32, f32) {
        opening_size_mm(&self.ui.stencil_paste)
    }

    /// The opening centre relative to the pad centre, in nanometres.
    pub(super) fn stencil_shift_nm(&self) -> (i64, i64) {
        let (dx, dy) = opening_shift_mm(&self.ui.stencil_paste);
        ((dx * 1e6).round() as i64, (dy * 1e6).round() as i64)
    }

    /// The source pad's size, shown read-only so it is clear what is offset.
    pub(super) fn stencil_base_dims(&self, ui: &mut egui::Ui) {
        let value = format!(
            "{:.2} / {:.2}",
            self.ui.stencil_paste.base_w, self.ui.stencil_paste.base_h
        );
        field(
            ui,
            self.theme,
            &self.localizer.tr("stencil-paste-design-length-width"),
            &value,
        );
    }
}

/// Whether the heel and toe run left-right rather than up-down.
pub(super) fn heel_toe_along_x(base_w: f32, base_h: f32) -> bool {
    base_w >= base_h
}

#[cfg(test)]
mod tests {
    use super::{heel_toe_along_x, opening_shift_mm, opening_size_mm};
    use crate::windows::stencil_paste::{PasteCreation, StencilPasteUi};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn offset_uses_the_pad_as_its_base_and_moves_by_half_the_difference() {
        let paste = StencilPasteUi {
            creation: PasteCreation::Offset,
            base_w: 0.25,
            base_h: 1.0,
            width_mm: 0.73,
            height_mm: 1.0,
            symmetrical: false,
            left_mm: 0.07,
            right_mm: 0.37,
            up_mm: 0.12,
            down_mm: -0.35,
            ..StencilPasteUi::default()
        };

        let (width, height, _) = opening_size_mm(&paste);
        assert!(close(width, 0.69), "width was {width}");
        assert!(close(height, 0.77), "height was {height}");
        let (dx, dy) = opening_shift_mm(&paste);
        assert!(close(dx, 0.15), "dx was {dx}");
        assert!(close(dy, 0.235), "dy was {dy}");
    }

    #[test]
    fn heel_and_toe_run_along_the_long_axis() {
        assert!(heel_toe_along_x(1.2, 0.4));
        assert!(!heel_toe_along_x(0.4, 1.2));
        assert!(heel_toe_along_x(0.8, 0.8));

        let paste = StencilPasteUi {
            creation: PasteCreation::HeelToe,
            base_w: 0.25,
            base_h: 1.0,
            heel_mm: 0.1,
            toe_mm: 0.3,
            ..StencilPasteUi::default()
        };

        let (width, height, _) = opening_size_mm(&paste);
        assert!(close(width, 0.25), "width was {width}");
        assert!(close(height, 1.4), "height was {height}");
        let (dx, dy) = opening_shift_mm(&paste);
        assert!(close(dx, 0.0), "dx was {dx}");
        assert!(close(dy, 0.1), "dy was {dy}");
    }

    #[test]
    fn heel_and_toe_add_to_width_on_a_landscape_pad() {
        let paste = StencilPasteUi {
            creation: PasteCreation::HeelToe,
            base_w: 1.0,
            base_h: 0.4,
            heel_mm: 0.1,
            toe_mm: 0.3,
            ..StencilPasteUi::default()
        };

        let (width, height, _) = opening_size_mm(&paste);
        assert!(close(width, 1.4), "width was {width}");
        assert!(close(height, 0.4), "height was {height}");
        let (dx, _) = opening_shift_mm(&paste);
        assert!(close(dx, 0.1), "dx was {dx}");
    }

    #[test]
    fn symmetrical_compensation_stays_centred() {
        let paste = StencilPasteUi {
            creation: PasteCreation::ChangeShape,
            width_mm: 0.5,
            height_mm: 0.5,
            symmetrical: true,
            compensation_mm: 0.05,
            ..StencilPasteUi::default()
        };

        let (width, height, _) = opening_size_mm(&paste);
        assert!(close(width, 0.6), "width was {width}");
        assert!(close(height, 0.6), "height was {height}");
        assert_eq!(opening_shift_mm(&paste), (0.0, 0.0));
    }
}
