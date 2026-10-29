//! Theme colours and the egui style they apply to.

use super::*;

impl Theme {
    /// Applies the palette to an egui context.
    ///
    /// This mirrors the V5 console tokens: opaque panels, a near-black canvas,
    /// squared corners, amber accent and mono figures. It runs every frame, so
    /// it is the one place that decides what the interface looks like.
    pub fn apply(self, ctx: &egui::Context) {
        let mut visuals = match self {
            Self::Dark | Self::Midnight => egui::Visuals::dark(),
            Self::Light => egui::Visuals::light(),
        };

        let accent = self.accent();
        let strong = self.accent_strong();
        let line = self.accent_line();
        let soft = self.accent_soft();
        let text = self.text();
        let text2 = self.text_secondary();
        let text3 = self.text_tertiary();
        let border = self.panel_stroke();

        visuals.dark_mode = self != Self::Light;
        visuals.panel_fill = self.panel();
        visuals.window_fill = self.panel();
        visuals.extreme_bg_color = self.field();
        visuals.faint_bg_color = self.row_alt();
        visuals.code_bg_color = self.field();
        visuals.override_text_color = Some(text);
        visuals.weak_text_color = Some(text3);
        visuals.hyperlink_color = accent;
        visuals.warn_fg_color = self.warn();
        visuals.error_fg_color = self.danger();
        visuals.window_corner_radius = egui::CornerRadius::same(7);
        visuals.menu_corner_radius = egui::CornerRadius::same(6);
        visuals.window_stroke = egui::Stroke::new(1.0, border);
        visuals.window_shadow = egui::epaint::Shadow {
            offset: [0, 18],
            blur: 44,
            spread: 6,
            color: egui::Color32::from_black_alpha(110),
        };
        visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 10],
            blur: 30,
            spread: 4,
            color: egui::Color32::from_black_alpha(120),
        };

        visuals.widgets.noninteractive.bg_fill = self.panel();
        visuals.widgets.noninteractive.weak_bg_fill = self.panel();
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, border);
        visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, text2);
        visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(4);

        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(4);
            widget.bg_fill = self.field();
            widget.bg_stroke = egui::Stroke::new(1.0, border);
            widget.fg_stroke = egui::Stroke::new(1.0, text2);
            widget.expansion = 0.0;
        }
        // Resting controls are flat; only hover and press paint a surface.
        visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.hovered.weak_bg_fill = self.hover();
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, border);
        visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, text);
        visuals.widgets.active.weak_bg_fill = self.press();
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, line);
        visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, strong);
        visuals.widgets.open.weak_bg_fill = self.press();
        visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, line);
        visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, strong);

        visuals.selection.bg_fill = soft;
        visuals.selection.stroke = egui::Stroke::new(1.0, line);

        ctx.set_visuals(visuals);
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = egui::vec2(6.0, 4.0);
            style.spacing.button_padding = egui::vec2(8.0, 3.0);
            style.spacing.interact_size.y = 22.0;
            style.spacing.menu_margin = egui::Margin::same(6);
            style.spacing.scroll.bar_width = 6.0;
            style
                .text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(12.0));
            style
                .text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(11.5));
            style
                .text_styles
                .insert(egui::TextStyle::Small, egui::FontId::proportional(10.0));
            style
                .text_styles
                .insert(egui::TextStyle::Monospace, egui::FontId::monospace(11.0));
            style
                .text_styles
                .insert(egui::TextStyle::Heading, egui::FontId::proportional(14.0));
        });
    }

    /// Viewport background behind the board.
    #[must_use]
    pub fn background(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x07, 0x0b, 0x10),
            Self::Midnight => egui::Color32::from_rgb(0x07, 0x0d, 0x13),
            Self::Light => egui::Color32::from_rgb(0xe7, 0xeb, 0xea),
        }
    }

    /// Panel fill.
    #[must_use]
    pub fn panel(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x11, 0x17, 0x1f),
            Self::Midnight => egui::Color32::from_rgb(0x0f, 0x14, 0x1b),
            Self::Light => egui::Color32::from_rgb(0xf7, 0xf9, 0xfa),
        }
    }

    /// Panel border.
    #[must_use]
    pub fn panel_stroke(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x2a, 0x30, 0x39),
            Self::Midnight => egui::Color32::from_rgb(0x25, 0x2c, 0x36),
            Self::Light => egui::Color32::from_rgb(0xd5, 0xdb, 0xd8),
        }
    }

    /// Primary text colour.
    #[must_use]
    pub fn text(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xe9, 0xee, 0xf6),
            Self::Light => egui::Color32::from_rgb(0x14, 0x1b, 0x24),
        }
    }

    /// Secondary text.
    #[must_use]
    pub fn text_secondary(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xaa, 0xb6, 0xc6),
            Self::Light => egui::Color32::from_rgb(0x4d, 0x58, 0x66),
        }
    }

    /// Metadata text.
    #[must_use]
    pub fn text_tertiary(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0x75, 0x82, 0x94),
            Self::Light => egui::Color32::from_rgb(0x78, 0x82, 0x91),
        }
    }

    /// Accent.
    #[must_use]
    pub fn accent(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xfb, 0xbf, 0x24),
            Self::Light => egui::Color32::from_rgb(0xb4, 0x53, 0x09),
        }
    }

    /// Accent for text on a soft accent fill.
    #[must_use]
    pub fn accent_strong(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xfc, 0xd3, 0x4d),
            Self::Light => egui::Color32::from_rgb(0x92, 0x40, 0x0e),
        }
    }

    /// Translucent accent fill.
    #[must_use]
    pub fn accent_soft(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => {
                egui::Color32::from_rgba_unmultiplied(0xfb, 0xbf, 0x24, 34)
            }
            Self::Light => egui::Color32::from_rgba_unmultiplied(0xb4, 0x53, 0x09, 24),
        }
    }

    /// Accent border.
    #[must_use]
    pub fn accent_line(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => {
                egui::Color32::from_rgba_unmultiplied(0xfb, 0xbf, 0x24, 100)
            }
            Self::Light => egui::Color32::from_rgba_unmultiplied(0xb4, 0x53, 0x09, 84),
        }
    }

    /// Field and control surface.
    #[must_use]
    pub fn field(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x0c, 0x12, 0x19),
            Self::Midnight => egui::Color32::from_rgb(0x0a, 0x10, 0x16),
            Self::Light => egui::Color32::from_rgb(0xee, 0xf2, 0xf2),
        }
    }

    /// Hovered control surface.
    #[must_use]
    pub fn hover(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x1a, 0x22, 0x2c),
            Self::Midnight => egui::Color32::from_rgb(0x17, 0x1e, 0x27),
            Self::Light => egui::Color32::from_rgb(0xe6, 0xec, 0xeb),
        }
    }

    /// Pressed control surface.
    #[must_use]
    pub fn press(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x20, 0x2a, 0x35),
            Self::Midnight => egui::Color32::from_rgb(0x1c, 0x24, 0x2e),
            Self::Light => egui::Color32::from_rgb(0xdd, 0xe5, 0xe3),
        }
    }

    /// Alternating row surface.
    #[must_use]
    pub fn row_alt(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0x15, 0x1c, 0x25),
            Self::Light => egui::Color32::from_rgb(0xf0, 0xf4, 0xf3),
        }
    }

    /// Success.
    #[must_use]
    pub fn ok(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0x48, 0xd5, 0x97),
            Self::Light => egui::Color32::from_rgb(0x0f, 0x8a, 0x5f),
        }
    }

    /// Warning.
    #[must_use]
    pub fn warn(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xf6, 0xc4, 0x53),
            Self::Light => egui::Color32::from_rgb(0xa9, 0x70, 0x0a),
        }
    }

    /// Error.
    #[must_use]
    pub fn danger(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xfb, 0x7d, 0x8e),
            Self::Light => egui::Color32::from_rgb(0xc0, 0x39, 0x4f),
        }
    }

    /// Stable name used in the layout file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Midnight => "midnight",
            Self::Light => "light",
        }
    }

    /// Reads a palette name, falling back to the default.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name {
            "midnight" => Self::Midnight,
            "light" => Self::Light,
            _ => Self::Dark,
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
