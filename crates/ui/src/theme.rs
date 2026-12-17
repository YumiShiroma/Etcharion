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
        // A resting control keeps a surface and an edge. Flat-until-hover made
        // a button disappear into the panel until the pointer found it; the
        // field fill and the panel stroke are enough to read it at rest.
        visuals.widgets.inactive.weak_bg_fill = self.field();
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, border);
        // Sliders paint their rail from `bg_fill`. Left at the field colour it
        // vanished into the panel: the handle floated without a track. The
        // button surface is `weak_bg_fill`, so this does not box every control.
        visuals.widgets.inactive.bg_fill = self.panel_stroke();
        visuals.widgets.hovered.bg_fill = self.text_tertiary();
        visuals.widgets.active.bg_fill = accent;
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
        visuals.selection.stroke = egui::Stroke::new(1.0, accent);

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
                .insert(egui::TextStyle::Small, egui::FontId::proportional(10.5));
            style
                .text_styles
                .insert(egui::TextStyle::Monospace, egui::FontId::monospace(11.0));
            style
                .text_styles
                .insert(egui::TextStyle::Heading, egui::FontId::proportional(14.0));
            // A tooltip that waits for a pointer that does not move at all
            // blinks on a touchpad: a resting finger keeps sending sub-pixel
            // moves, and each one hides the tooltip and asks for another
            // repaint. The bar then shimmers for as long as the pointer rests
            // there - the tooltip and the row under it look like they jitter.
            // Waiting out `tooltip_delay` since the last movement is the
            // behaviour every desktop has.
            style.interaction.show_tooltips_only_when_still = false;
        });
    }

    /// Viewport background behind the board.
    #[must_use]
    pub fn background(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x07, 0x0b, 0x10),
            Self::Midnight => egui::Color32::from_rgb(0x04, 0x08, 0x0e),
            Self::Light => egui::Color32::from_rgb(0xe3, 0xe9, 0xea),
        }
    }

    /// Panel fill.
    #[must_use]
    pub fn panel(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x11, 0x17, 0x1f),
            Self::Midnight => egui::Color32::from_rgb(0x0b, 0x12, 0x20),
            Self::Light => egui::Color32::from_rgb(0xff, 0xff, 0xff),
        }
    }

    /// Panel border.
    #[must_use]
    pub fn panel_stroke(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x2a, 0x30, 0x39),
            Self::Midnight => egui::Color32::from_rgb(0x1e, 0x2b, 0x3f),
            Self::Light => egui::Color32::from_rgb(0xc6, 0xd0, 0xcf),
        }
    }

    /// Primary text colour.
    #[must_use]
    pub fn text(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0xe9, 0xee, 0xf6),
            Self::Midnight => egui::Color32::from_rgb(0xe4, 0xec, 0xf8),
            Self::Light => egui::Color32::from_rgb(0x10, 0x16, 0x1d),
        }
    }

    /// Secondary text.
    #[must_use]
    pub fn text_secondary(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0xaa, 0xb6, 0xc6),
            Self::Midnight => egui::Color32::from_rgb(0xa7, 0xb8, 0xd0),
            Self::Light => egui::Color32::from_rgb(0x46, 0x52, 0x5f),
        }
    }

    /// Metadata text.
    #[must_use]
    pub fn text_tertiary(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x75, 0x82, 0x94),
            Self::Midnight => egui::Color32::from_rgb(0x70, 0x86, 0xa3),
            Self::Light => egui::Color32::from_rgb(0x5b, 0x68, 0x76),
        }
    }

    /// Accent.
    #[must_use]
    pub fn accent(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0xfb, 0xbf, 0x24),
            Self::Midnight => egui::Color32::from_rgb(0xff, 0xc8, 0x3a),
            Self::Light => egui::Color32::from_rgb(0xa8, 0x48, 0x06),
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

    /// Soft accent fill.
    ///
    /// Opaque on purpose: the translucent version blended with whatever was
    /// behind it, so the same selection read `#2b291b` over a field and
    /// `#302d20` over a panel. One colour everywhere is the point of a token.
    #[must_use]
    pub fn accent_soft(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0x30, 0x2d, 0x20),
            Self::Light => egui::Color32::from_rgb(0xf7, 0xee, 0xe8),
        }
    }

    /// Accent border.
    #[must_use]
    pub fn accent_line(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => {
                egui::Color32::from_rgba_unmultiplied(0xfb, 0xbf, 0x24, 100)
            }
            Self::Light => egui::Color32::from_rgba_unmultiplied(0xac, 0x4e, 0x07, 84),
        }
    }

    /// Field and control surface.
    #[must_use]
    pub fn field(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x0c, 0x12, 0x19),
            Self::Midnight => egui::Color32::from_rgb(0x07, 0x0d, 0x18),
            Self::Light => egui::Color32::from_rgb(0xf2, 0xf6, 0xf6),
        }
    }

    /// Hovered control surface.
    #[must_use]
    pub fn hover(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x1a, 0x22, 0x2c),
            Self::Midnight => egui::Color32::from_rgb(0x15, 0x22, 0x38),
            Self::Light => egui::Color32::from_rgb(0xe8, 0xef, 0xee),
        }
    }

    /// Pressed control surface.
    #[must_use]
    pub fn press(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x20, 0x2a, 0x35),
            Self::Midnight => egui::Color32::from_rgb(0x1c, 0x2c, 0x46),
            Self::Light => egui::Color32::from_rgb(0xdf, 0xe7, 0xe6),
        }
    }

    /// Alternating row surface.
    #[must_use]
    pub fn row_alt(self) -> egui::Color32 {
        match self {
            Self::Dark => egui::Color32::from_rgb(0x15, 0x1c, 0x25),
            Self::Midnight => egui::Color32::from_rgb(0x10, 0x1a, 0x2b),
            Self::Light => egui::Color32::from_rgb(0xf4, 0xf8, 0xf7),
        }
    }

    /// Success.
    #[must_use]
    pub fn ok(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0x48, 0xd5, 0x97),
            Self::Light => egui::Color32::from_rgb(0x0d, 0x7a, 0x54),
        }
    }

    /// Warning.
    #[must_use]
    pub fn warn(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0xf6, 0xc4, 0x53),
            Self::Light => egui::Color32::from_rgb(0x8f, 0x5f, 0x00),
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

    /// Informational blue, for a format or a state that is not amber.
    #[must_use]
    pub fn info(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(0x7f, 0xb2, 0xff),
            Self::Light => egui::Color32::from_rgb(0x2f, 0x5f, 0x9e),
        }
    }

    /// Soft informational fill.
    #[must_use]
    pub fn info_soft(self) -> egui::Color32 {
        with_alpha(self.info(), 30)
    }

    /// Soft success fill.
    #[must_use]
    pub fn ok_soft(self) -> egui::Color32 {
        with_alpha(self.ok(), 36)
    }

    /// Soft warning fill.
    #[must_use]
    pub fn warn_soft(self) -> egui::Color32 {
        with_alpha(self.warn(), 24)
    }

    /// Soft error fill.
    #[must_use]
    pub fn danger_soft(self) -> egui::Color32 {
        with_alpha(self.danger(), 26)
    }

    /// The dashed ghost's colour: a violet no layer or accent uses.
    #[must_use]
    pub fn ghost(self) -> egui::Color32 {
        match self {
            Self::Dark | Self::Midnight => egui::Color32::from_rgb(198, 132, 255),
            Self::Light => egui::Color32::from_rgb(122, 63, 176),
        }
    }

    /// The scrim behind a floating card.
    #[must_use]
    pub fn scrim(self) -> egui::Color32 {
        egui::Color32::from_black_alpha(200)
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

/// A theme colour at a chosen alpha.
pub(crate) fn with_alpha(colour: egui::Color32, alpha: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linear(channel: u8) -> f64 {
        let value = f64::from(channel) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(colour: egui::Color32) -> f64 {
        0.2126 * linear(colour.r()) + 0.7152 * linear(colour.g()) + 0.0722 * linear(colour.b())
    }

    fn contrast(left: egui::Color32, right: egui::Color32) -> f64 {
        let (left, right) = (luminance(left), luminance(right));
        (left.max(right) + 0.05) / (left.min(right) + 0.05)
    }

    #[test]
    fn a_selected_label_paints_the_soft_accent() {
        let ctx = egui::Context::default();
        Theme::Dark.apply(&ctx);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = ui.selectable_label(true, "selected");
        });
        out.textures_delta.clear();
        let fills = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => Some(rect.fill),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(
            fills.contains(&Theme::Dark.accent_soft()),
            "selected label fills: {fills:?}, soft: {:?}",
            Theme::Dark.accent_soft()
        );
    }

    #[test]
    fn a_resting_control_has_a_surface_and_an_edge() {
        for theme in [Theme::Dark, Theme::Midnight, Theme::Light] {
            let ctx = egui::Context::default();
            theme.apply(&ctx);
            let inactive = ctx.style_of(ctx.theme()).visuals.widgets.inactive;
            assert_ne!(
                inactive.weak_bg_fill,
                egui::Color32::TRANSPARENT,
                "{theme:?} hides a resting control"
            );
            assert_ne!(
                inactive.bg_stroke,
                egui::Stroke::NONE,
                "{theme:?} gives a resting control no edge"
            );
        }
    }

    #[test]
    fn the_light_theme_meets_aa_for_its_text() {
        let theme = Theme::Light;
        let surfaces = [
            theme.panel(),
            theme.field(),
            theme.row_alt(),
            theme.hover(),
            theme.press(),
        ];
        for surface in surfaces {
            for ink in [theme.text(), theme.text_secondary()] {
                let ratio = contrast(ink, surface);
                assert!(ratio >= 4.5, "{ink:?} on {surface:?}: {ratio:.2}");
            }
        }
        for surface in [theme.panel(), theme.field(), theme.row_alt()] {
            for ink in [
                theme.text_tertiary(),
                theme.accent(),
                theme.accent_strong(),
                theme.ok(),
                theme.warn(),
                theme.danger(),
            ] {
                let ratio = contrast(ink, surface);
                assert!(ratio >= 4.5, "{ink:?} on {surface:?}: {ratio:.2}");
            }
        }
        // Selection paints accent-strong text on the translucent accent fill.
        let alpha = 24.0 / 255.0;
        let blend = |accent: u8, panel: u8| {
            (f64::from(accent) * alpha + f64::from(panel) * (1.0 - alpha)).round() as u8
        };
        let accent = theme.accent();
        let panel = theme.panel();
        let soft = egui::Color32::from_rgb(
            blend(accent.r(), panel.r()),
            blend(accent.g(), panel.g()),
            blend(accent.b(), panel.b()),
        );
        let ratio = contrast(theme.accent_strong(), soft);
        assert!(ratio >= 4.5, "accent-strong on selection: {ratio:.2}");
    }

    #[test]
    fn the_small_text_style_keeps_the_10_5_floor() {
        let ctx = egui::Context::default();
        Theme::Dark.apply(&ctx);
        let style = ctx.style_of(ctx.theme());
        for (name, style_id) in [
            ("Body", egui::TextStyle::Body),
            ("Button", egui::TextStyle::Button),
            ("Small", egui::TextStyle::Small),
            ("Monospace", egui::TextStyle::Monospace),
        ] {
            let size = style.text_styles[&style_id].size;
            assert!(size >= 10.5, "{name} text is {size} points, below 10.5");
        }
    }
}
