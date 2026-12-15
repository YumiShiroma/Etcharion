//! One side stack: its width and whether it is collapsed.

use serde::{Deserialize, Serialize};

use super::{SIDE_MAX, SIDE_MIN};

/// Geometry of one side stack.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Side {
    /// Width in points.
    #[serde(default)]
    pub width: f32,
    /// Whether the side is collapsed.
    #[serde(default)]
    pub collapsed: bool,
}

impl Default for Side {
    fn default() -> Self {
        Self {
            width: 300.0,
            collapsed: false,
        }
    }
}

impl Side {
    /// Width actually occupied, accounting for collapse.
    ///
    /// The width is clamped to the range the splitter allows: a layout written
    /// by an older build, or edited by hand, must not push the stack over the
    /// canvas and leave the checklist wider than the window.
    #[must_use]
    pub fn effective_width(self) -> f32 {
        if self.collapsed {
            0.0
        } else {
            self.width.clamp(SIDE_MIN, SIDE_MAX)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{LEFT_WIDTH, Layout, RIGHT_WIDTH, SIDE_MAX};
    use eframe::egui;

    #[test]
    fn a_side_is_visible_by_default_and_collapse_round_trips() {
        let side = Side::default();
        assert!(!side.collapsed);
        assert_eq!(side.effective_width(), side.width.clamp(SIDE_MIN, SIDE_MAX));
        let hidden = Side {
            collapsed: true,
            ..Side::default()
        };
        let json = serde_json::to_string(&hidden).expect("the side serialises");
        let back: Side = serde_json::from_str(&json).expect("the side reads back");
        assert!(back.collapsed);
        assert_eq!(back.effective_width(), 0.0);
    }

    #[test]
    fn an_old_layout_without_the_collapse_flag_opens_both_stacks() {
        let mut json = serde_json::to_value(Layout::default()).expect("the layout serialises");
        for key in ["left", "right"] {
            let side = json
                .get_mut(key)
                .and_then(serde_json::Value::as_object_mut)
                .expect("a side object");
            side.remove("collapsed");
        }
        let layout: Layout = serde_json::from_value(json).expect("the old layout reads");
        assert!(!layout.left.collapsed);
        assert!(!layout.right.collapsed);
        assert_eq!(layout.left.width, LEFT_WIDTH);
        assert_eq!(layout.right.width, RIGHT_WIDTH);
    }

    #[test]
    fn hiding_both_stacks_gives_the_canvas_the_whole_width() {
        let mut layout = Layout {
            left: Side {
                collapsed: true,
                ..Side::default()
            },
            right: Side {
                collapsed: true,
                ..Side::default()
            },
            ..Layout::default()
        };
        let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
        let visible = layout.visible_rect(screen);
        assert_eq!(visible.min.x, 12.0);
        assert_eq!(visible.max.x, 1600.0 - 12.0);
        layout.left.collapsed = false;
        assert_eq!(
            layout.visible_rect(screen).min.x,
            12.0 + layout.left.effective_width() + 12.0
        );
        layout.right.collapsed = false;
        assert_eq!(
            layout.visible_rect(screen).max.x,
            1600.0 - 12.0 - layout.right.effective_width() - 12.0
        );
    }
}
