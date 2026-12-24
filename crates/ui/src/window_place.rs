//! The work area shared by the floating windows.

use crate::Layout;
use eframe::egui;

/// The area a floating window may use: the screen with the chrome's margins,
/// starting below the top bar and ribbon.
pub(crate) fn window_work_area(layout: &Layout, screen: egui::Rect) -> egui::Rect {
    let margin = crate::layout::CHROME_MARGIN;
    let top = layout.visible_rect(screen).min.y;
    egui::Rect::from_min_max(
        egui::pos2(screen.min.x + margin, top),
        egui::pos2(
            (screen.max.x - margin).max(screen.min.x + margin + 1.0),
            (screen.max.y - margin).max(top + 1.0),
        ),
    )
}

/// The work area in the current frame, below the ribbon.
pub(crate) fn window_area(layout: &Layout, ctx: &egui::Context) -> egui::Rect {
    window_work_area(layout, ctx.content_rect())
}

/// Offset from the screen centre to the centre of the area below the ribbon.
pub(crate) fn window_center_offset(layout: &Layout, ctx: &egui::Context) -> egui::Vec2 {
    let screen = ctx.content_rect();
    window_work_area(layout, screen).center() - screen.center()
}

/// A height that fits in a work area of `area_height` points.
pub(crate) fn window_height(area_height: f32, min: f32, max: f32) -> f32 {
    let room = (area_height - 24.0).max(180.0);
    room.min(max).max(min.min(room))
}

/// A floating window that reopens where it was last left.
///
/// egui remembers a window's place for the session; the layout keeps it across
/// runs, because a technician who parks the reports window on the second screen
/// expects to find it there tomorrow. A window that has never been moved keeps
/// the anchored place it was designed with, and egui still constrains a
/// remembered rectangle onto the visible screen when the monitor has changed.
///
/// The caller keeps the result of [`window_rect`] in the layout. A body that
/// fills the frame — a table or a scroll area, as the editors have — keeps the
/// height it was given; a body that is only a row of fields still shrink-wraps,
/// which is what egui does for every window.
pub(crate) fn floating_window(
    remembered: Option<[f32; 4]>,
    id: &'static str,
    title: impl Into<egui::WidgetText>,
    size: [f32; 2],
    layout: &Layout,
    ctx: &egui::Context,
) -> egui::Window<'static> {
    let window = crate::widgets::window_above_chrome(title)
        .id(egui::Id::new(("floating-window", id)))
        .resizable(true);
    let area = window_area(layout, ctx);
    match remembered {
        // `default_rect` sets the outer rect, the same rectangle `window_rect`
        // reads back, so a window reopens at exactly the size it closed at,
        // pulled back under the ribbon when the frame is smaller or it was
        // left over the chrome.
        Some([x, y, width, height]) => {
            let size = egui::vec2(width.min(area.width()), height.min(area.height()));
            let origin = egui::pos2(
                x.min(area.max.x - size.x).max(area.min.x),
                y.min(area.max.y - size.y).max(area.min.y),
            );
            window.default_rect(egui::Rect::from_min_size(origin, size))
        }
        None => window
            .anchor(
                egui::Align2::CENTER_CENTER,
                area.center() - ctx.content_rect().center(),
            )
            .default_size(size),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floating_windows_centre_below_the_ribbon() {
        use crate::layout::CHROME_MARGIN;
        let layout = Layout::default();
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0));
        let area = window_work_area(&layout, screen);
        assert_eq!(area.min.y, layout.visible_rect(screen).min.y);
        assert_eq!(area.min.x, CHROME_MARGIN);
        assert_eq!(area.max.x, screen.max.x - CHROME_MARGIN);
        assert_eq!(area.max.y, screen.max.y - CHROME_MARGIN);
        assert_eq!(area.center().x, screen.center().x);
        assert!(
            area.center().y > screen.center().y,
            "the work area sits below the ribbon"
        );
        assert!(window_height(area.height(), 430.0, 700.0) <= area.height());
    }
}
