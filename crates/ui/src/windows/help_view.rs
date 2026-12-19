//! The visual parts of Help: the reading column, topic rail and outline card.
//!
//! The layout follows the chosen style C mockup: a fixed 220-point topic rail,
//! a centred 532-point reading column and a 200-point "On this page" rail. The
//! page uses larger type, chip-style inline labels, accent bars on section
//! headings and cards for the check line and video frames. All colours come
//! from [`Theme`], with a few tints derived from its tokens so Midnight and
//! Light inherit the same structure.

use super::help::{HelpClips, HelpTopic};
use crate::windows::help_blocks::{Block, page, term_in_build};
use crate::windows::help_clips::{
    HelpClip, draw_help_clip, paint_clip_badge, paint_clip_control, paint_clip_surface,
};
use crate::windows::help_type::{
    BODY, CHECK, CHECK_LABEL, Guide, HEADING, MEANING, MEASURE, SECTION_GAP, STEP, TERM, TITLE,
    clip_caption,
};
use crate::windows::help_video;
use crate::windows::stable_window::WindowSize;
use crate::*;

/// Default Help window, widened for the three-column layout.
pub(crate) const HELP_WINDOW_SIZE: [f32; 2] = [1000.0, 780.0];
/// Smallest Help window that still keeps the reading column usable.
pub(crate) const HELP_WINDOW_MIN: [f32; 2] = [780.0, 520.0];
/// Largest Help window; the reading column stops growing at [`MEASURE`].
pub(crate) const HELP_WINDOW_MAX: [f32; 2] = [1240.0, 900.0];
/// The Help window rule.
pub(crate) const HELP_WINDOW: WindowSize =
    WindowSize::new(HELP_WINDOW_SIZE, HELP_WINDOW_MIN, HELP_WINDOW_MAX);
/// Width of the topic rail.
pub(crate) const HELP_SIDEBAR_WIDTH: f32 = 220.0;
/// Width of the right-hand outline rail.
pub(crate) const HELP_OUTLINE_WIDTH: f32 = 200.0;

/// Drops the old Help defaults so an existing layout opens at the new size.
///
/// The default grew from 720 × 560 to 860 × 700 and now to 1000 × 780; a saved
/// rectangle that is one of those old defaults is not a choice the owner made.
pub(crate) fn help_remembered(rect: [f32; 4]) -> Option<[f32; 4]> {
    let old = [(720.0, 560.0), (860.0, 700.0), (860.0, 520.0)];
    if old
        .iter()
        .any(|(w, h)| (rect[2] - w).abs() <= 1.0 && (rect[3] - h).abs() <= 1.0)
    {
        return None;
    }
    Some(rect)
}

/// The area below the top bar and ribbon where Help may open.
///
/// Help is a large window; centring it in the full screen let its title bar
/// cover the ribbon. The workspace's top edge is the ribbon's lower edge, so
/// the window opens and clamps below it, with the normal screen margin.
pub(crate) fn help_work_area(screen: egui::Rect, ribbon_bottom: f32) -> egui::Rect {
    let margin = crate::layout::CHROME_MARGIN;
    let top = ribbon_bottom.max(screen.min.y + margin);
    egui::Rect::from_min_max(
        egui::pos2(screen.min.x + margin, top),
        egui::pos2(
            (screen.max.x - margin).max(screen.min.x + margin + 1.0),
            (screen.max.y - margin).max(top + 1.0),
        ),
    )
}

/// A colour between two theme tokens.
fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

pub(crate) fn help_line(theme: Theme) -> egui::Color32 {
    theme.panel_stroke().gamma_multiply(0.68)
}

pub(crate) fn help_bar(theme: Theme) -> egui::Color32 {
    mix(theme.background(), theme.panel(), 0.5)
}

/// The footer surface under a clip card.
pub(crate) fn mix_surface(theme: Theme) -> egui::Color32 {
    mix(theme.background(), theme.panel(), 0.35)
}

pub(crate) fn help_faint(theme: Theme) -> egui::Color32 {
    theme.text_tertiary().gamma_multiply(0.8)
}

fn selected_ink(theme: Theme) -> egui::Color32 {
    mix(theme.text(), theme.accent(), 0.28)
}

fn eyebrow_job(text: &str, color: egui::Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut format = CHECK_LABEL.format(color);
    format.extra_letter_spacing = 1.1;
    job.append(text, 0.0, format);
    job
}

fn spacing(theme: Theme) -> (egui::Color32, egui::Color32, egui::Color32) {
    (theme.accent(), theme.accent_strong(), theme.accent_soft())
}

fn page_rule(ui: &mut egui::Ui, theme: Theme) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 2.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(1), theme.accent());
    ui.add_space(12.0);
}

fn block_heading(ui: &mut egui::Ui, guide: Guide<'_>, theme: Theme, title: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (bar, _) = ui.allocate_exact_size(egui::vec2(3.0, 18.0), egui::Sense::hover());
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(bar.left(), bar.top() + 2.0),
                egui::vec2(3.0, 18.0),
            ),
            egui::CornerRadius::same(2),
            theme.accent(),
        );
        guide.paint(ui, title, HEADING, theme.text(), theme.accent());
    });
}

fn block_body(
    ui: &mut egui::Ui,
    guide: Guide<'_>,
    theme: Theme,
    block: &Block,
    clips: &mut HelpClips,
    on_screen: bool,
    now: f32,
) {
    let (accent, code, code_bg) = spacing(theme);
    let title = guide.help.tr(block.title);
    block_heading(ui, guide, theme, &title);
    ui.add_space(6.0);
    let lead = guide.help.tr(block.lead);
    guide.paint_code(ui, &lead, BODY, theme.text_secondary(), code, code_bg);
    ui.add_space(10.0);
    for (index, key) in block.steps.iter().enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            guide.step_number(ui, index, accent);
            let text = guide.help.tr(key);
            guide.paint_code(ui, &text, STEP, theme.text(), code, code_bg);
        });
        ui.add_space(8.0);
        for (clip, step) in block.clips.iter().filter(|(_, step)| *step == index + 1) {
            draw_help_clip(
                ui,
                *clip,
                *step,
                block.steps.len(),
                now,
                clips,
                on_screen,
                theme,
                guide.help,
            );
            ui.add_space(8.0);
        }
    }
}

/// One page of the guide: the breadcrumb, heading, blocks, check and terms.
///
/// A free function so the layout is testable at a chosen width without a shell
/// or a GPU. A clip follows the step it explains, so the picture and the words
/// that describe it are never separated.
#[cfg(test)]
pub(crate) fn help_page(
    ui: &mut egui::Ui,
    topic: HelpTopic,
    guide: Guide<'_>,
    theme: Theme,
    clips: &mut HelpClips,
    on_screen: bool,
    now: f32,
) {
    let mut no_scroll = None;
    help_page_tracked(
        ui,
        topic,
        guide,
        theme,
        clips,
        on_screen,
        now,
        &mut no_scroll,
    );
}

/// The page with an optional block to scroll into view.
#[allow(clippy::too_many_arguments)]
pub(crate) fn help_page_tracked(
    ui: &mut egui::Ui,
    topic: HelpTopic,
    guide: Guide<'_>,
    theme: Theme,
    clips: &mut HelpClips,
    on_screen: bool,
    now: f32,
    scroll_to: &mut Option<usize>,
) {
    let measure = ui.available_width().min(MEASURE);
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
    ui.set_max_width(measure);
    let (accent, code, code_bg) = spacing(theme);
    let group = guide.help.tr(topic.group()).to_uppercase();
    let title_upper = guide.help.tr(topic.title()).to_uppercase();
    let crumb = format!("{group}  ·  {title_upper}");
    ui.add(egui::Label::new(egui::WidgetText::LayoutJob(
        std::sync::Arc::new(eyebrow_job(&crumb, accent)),
    )));
    ui.add_space(6.0);
    let title = guide.help.tr(topic.title());
    guide.paint(ui, &title, TITLE, theme.text(), accent);
    ui.add_space(5.0);
    let intro = guide.help.tr(topic.intro());
    guide.paint_code(ui, &intro, BODY, theme.text_secondary(), code, code_bg);
    page_rule(ui, theme);
    let page = page(topic);
    for (index, block) in page.blocks.iter().enumerate() {
        if index > 0 {
            ui.add_space(SECTION_GAP);
        }
        if *scroll_to == Some(index) {
            ui.scroll_to_cursor(Some(egui::Align::TOP));
            *scroll_to = None;
        }
        block_body(ui, guide, theme, block, clips, on_screen, now);
    }
    if let Some(check) = page.check {
        ui.add_space(SECTION_GAP);
        check_card(ui, guide, theme, check);
    }
    help_glossary(ui, guide, theme, page.glossary);
    help_windows(ui, topic, guide, theme);
}

fn check_card(ui: &mut egui::Ui, guide: Guide<'_>, theme: Theme, check: &str) {
    let frame = egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 10));
    frame.show(ui, |ui| {
        ui.horizontal_top(|ui| {
            let (bar, _) = ui.allocate_exact_size(egui::vec2(2.0, 18.0), egui::Sense::hover());
            ui.painter().rect_filled(
                egui::Rect::from_min_size(bar.min, egui::vec2(2.0, 18.0)),
                egui::CornerRadius::same(1),
                theme.ok(),
            );
            ui.add_space(4.0);
            ui.vertical(|ui| {
                let label = guide.help.tr("help-check-label");
                guide.paint(ui, &label, CHECK_LABEL, theme.ok(), theme.accent());
                ui.add_space(3.0);
                let text = guide.help.tr(check);
                guide.paint(ui, &text, CHECK, theme.text_secondary(), theme.accent());
            });
        });
    });
}

fn section_caption(ui: &mut egui::Ui, theme: Theme, text: &str) {
    ui.add(egui::Label::new(egui::WidgetText::LayoutJob(
        std::sync::Arc::new(eyebrow_job(&text.to_uppercase(), help_faint(theme))),
    )));
}

fn help_glossary(
    ui: &mut egui::Ui,
    guide: Guide<'_>,
    theme: Theme,
    glossary: &[(&'static str, &'static str)],
) {
    if glossary.is_empty() {
        return;
    }
    ui.add_space(SECTION_GAP);
    let (line_rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(
        line_rect.x_range(),
        line_rect.center().y,
        egui::Stroke::new(1.0, help_line(theme)),
    );
    ui.add_space(12.0);
    let heading = guide.help.tr("help-terms");
    section_caption(ui, theme, &heading);
    ui.add_space(7.0);
    let (_, code, code_bg) = spacing(theme);
    egui::Grid::new("help-glossary")
        .num_columns(2)
        .min_col_width(132.0)
        .spacing([14.0, 5.0])
        .show(ui, |ui| {
            for (word, meaning) in glossary {
                if !term_in_build(word) {
                    continue;
                }
                let word = guide.help.tr(word);
                guide.paint_code(ui, &word, TERM, theme.text(), code, code_bg);
                let meaning = guide.help.tr(meaning);
                guide.paint_code(ui, &meaning, MEANING, theme.text_secondary(), code, code_bg);
                ui.end_row();
            }
        });
}

fn help_windows(ui: &mut egui::Ui, topic: HelpTopic, guide: Guide<'_>, theme: Theme) {
    let windows = topic.windows();
    if windows.is_empty() {
        return;
    }
    ui.add_space(SECTION_GAP);
    let heading = guide.help.tr("help-windows");
    section_caption(ui, theme, &heading);
    ui.add_space(7.0);
    let (_, code, code_bg) = spacing(theme);
    for (name, purpose) in windows {
        let name = guide.help.tr(name);
        guide.paint_code(ui, &name, TERM, theme.text(), code, code_bg);
        let purpose = guide.help.tr(purpose);
        guide.paint_code(ui, &purpose, MEANING, theme.text_secondary(), code, code_bg);
        ui.add_space(5.0);
    }
}

/// The topic list with Help's rail styling: larger rows, group captions and a
/// warm selected row with an amber bar.
#[cfg(test)]
pub(crate) fn topic_list(
    ui: &mut egui::Ui,
    topic: &mut HelpTopic,
    matches: &[HelpTopic],
    localizer: &Localizer,
) {
    topic_list_themed(ui, topic, matches, localizer, Theme::Dark);
}

pub(crate) fn topic_list_themed(
    ui: &mut egui::Ui,
    topic: &mut HelpTopic,
    matches: &[HelpTopic],
    localizer: &Localizer,
    theme: Theme,
) {
    let mut picked = None;
    let mut group = String::new();
    ui.spacing_mut().item_spacing.y = 0.0;
    for (index, choice) in matches.iter().enumerate() {
        let next_group = localizer.tr(choice.group()).to_uppercase();
        if next_group != group {
            ui.add_space(if group.is_empty() { 10.0 } else { 9.0 });
            group = next_group;
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                ui.add(egui::Label::new(egui::WidgetText::LayoutJob(
                    std::sync::Arc::new(eyebrow_job(&group, help_faint(theme))),
                )));
            });
            ui.add_space(5.0);
        }
        let label = localizer.tr(choice.title()).to_owned();
        let (row, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 29.0), egui::Sense::hover());
        let item = egui::Rect::from_min_size(
            egui::pos2(row.left() + 8.0, row.top() + 1.0),
            egui::vec2((row.width() - 16.0).max(40.0), 27.0),
        );
        let id = ui.make_persistent_id(("help-topic-row", index));
        let response = ui
            .interact(item, id, egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label.clone())
        });
        if response.clicked() {
            picked = Some(index);
        }
        let selected = *topic == *choice;
        let painter = ui.painter();
        if selected {
            painter.rect_filled(item, egui::CornerRadius::same(6), theme.press());
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(item.left(), item.top() + 4.0),
                    egui::vec2(3.0, item.height() - 8.0),
                ),
                egui::CornerRadius::same(2),
                theme.accent(),
            );
        } else if response.hovered() {
            painter.rect_filled(item, egui::CornerRadius::same(6), theme.hover());
        }
        let ink = if selected {
            selected_ink(theme)
        } else {
            theme.text_secondary()
        };
        let mut job = egui::text::LayoutJob {
            wrap: egui::text::TextWrapping::truncate_at_width((item.width() - 22.0).max(20.0)),
            ..Default::default()
        };
        job.append(
            &label,
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::proportional(12.2),
                color: ink,
                line_height: Some(18.0),
                ..Default::default()
            },
        );
        let galley = painter.layout_job(job);
        let pos = egui::pos2(item.left() + 11.0, item.center().y - galley.size().y * 0.5);
        painter.galley(pos, galley, ink);
    }
    if let Some(index) = picked {
        *topic = matches[index];
    }
}

/// Draws the enlarged Help video modal when a card was clicked.
///
/// The modal sits above the window on the tooltip level, blocks the page behind
/// it, closes on the backdrop, the corner button or Escape, and keeps its own
/// pause control on the same per-clip clock as the card.
pub(crate) fn help_video_overlay(
    ctx: &egui::Context,
    clips: &mut HelpClips,
    theme: Theme,
    localizer: &Localizer,
) {
    let Some((clip, step, steps)) = clips.open_video else {
        return;
    };
    let duration = help_video::duration(clip);
    let wall_now = ctx.input(|input| input.time) as f32;
    clips.advance(clip, wall_now);
    let phase = clips.phase(clip, duration);
    let screen = ctx.content_rect();
    let ratio = f32::from(help_video::FRAME_WIDTH) / f32::from(help_video::FRAME_HEIGHT);
    let width = (screen.width() - 96.0)
        .min((screen.height() - 140.0) * ratio)
        .clamp(280.0, f32::from(help_video::FRAME_WIDTH));
    let view_h =
        (width * f32::from(help_video::FRAME_HEIGHT) / f32::from(help_video::FRAME_WIDTH)).round();
    let mut close = false;
    let area =
        egui::Modal::default_area(egui::Id::new("help-video-overlay")).order(egui::Order::Tooltip);
    let modal = egui::Modal::new(egui::Id::new("help-video-overlay"))
        .area(area)
        .backdrop_color(egui::Color32::from_black_alpha(180))
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let caption_job = clip_caption(
                step,
                steps,
                &localizer.tr(clip.caption()),
                duration,
                theme,
                width - 48.0,
            );
            let caption_galley = ui.painter().layout_job(caption_job);
            let footer_h = (caption_galley.size().y + 12.0).max(34.0);
            let (card, _) =
                ui.allocate_exact_size(egui::vec2(width, view_h + footer_h), egui::Sense::hover());
            let view = egui::Rect::from_min_size(card.min, egui::vec2(width, view_h));
            let footer = egui::Rect::from_min_max(egui::pos2(card.left(), view.bottom()), card.max);
            let painter = ui.painter_at(card);
            painter.rect_filled(card, egui::CornerRadius::same(10), mix_surface(theme));
            painter.rect_filled(view, egui::CornerRadius::same(10), theme.background());
            paint_clip_surface(ui, &painter, clips, clip, phase, view, theme, localizer);
            paint_clip_badge(&painter, view, duration, theme, localizer);
            painter.hline(
                footer.x_range(),
                footer.top(),
                egui::Stroke::new(1.0, help_line(theme)),
            );
            painter.galley(
                egui::pos2(
                    footer.left() + 11.0,
                    footer.center().y - caption_galley.size().y * 0.5,
                ),
                caption_galley,
                theme.text_secondary(),
            );
            painter.rect_stroke(
                card,
                egui::CornerRadius::same(10),
                egui::Stroke::new(1.0, theme.panel_stroke()),
                egui::StrokeKind::Inside,
            );
            let close_rect = egui::Rect::from_center_size(
                egui::pos2(footer.right() - 19.0, footer.center().y),
                egui::vec2(22.0, 22.0),
            );
            let close_button = egui::Button::new(
                egui::RichText::new("×")
                    .size(14.0)
                    .color(theme.text_secondary()),
            )
            .fill(theme.field())
            .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
            .corner_radius(5)
            .min_size(egui::vec2(22.0, 22.0))
            .small();
            let close_response = ui
                .put(close_rect, close_button)
                .on_hover_text(localizer.tr("help-video-close"));
            close_response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    localizer.tr("help-video-close"),
                )
            });
            if close_response.clicked() {
                close = true;
            }
            let pause_rect = egui::Rect::from_center_size(
                egui::pos2(footer.right() - 47.0, footer.center().y),
                egui::vec2(22.0, 22.0),
            );
            paint_clip_control(ui, pause_rect, clip, clips, theme, localizer);
        });
    // Help itself is a Foreground window and raises itself when clicked. The
    // modal shares that order, so put its area back on top every frame; without
    // this a click inside the modal over the Help rectangle raised Help above
    // the enlarged video and left only the backdrop dimming the page.
    ctx.move_to_top(modal.response.layer_id);
    if modal.should_close() || close {
        clips.open_video = None;
        return;
    }
    if !clips.is_paused(clip) {
        let ms =
            help_video::asset(clip).map_or(16, |asset| u64::from(1000 / u32::from(asset.fps())));
        ctx.request_repaint_after(std::time::Duration::from_millis(ms.max(1)));
    }
}

/// Draws the right-hand outline rail and returns the block row clicked.
pub(crate) fn help_outline(
    ui: &mut egui::Ui,
    topic: HelpTopic,
    active: usize,
    localizer: &Localizer,
    theme: Theme,
) -> Option<usize> {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, theme.field());
    ui.painter().vline(
        rect.left(),
        rect.y_range(),
        egui::Stroke::new(1.0, help_line(theme)),
    );
    let mut clicked = None;
    egui::Frame::NONE
        .inner_margin(egui::Margin {
            left: 20,
            right: 14,
            top: 20,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.set_width((rect.width() - 34.0).max(60.0));
            clicked = outline_body(ui, topic, active, localizer, theme);
        });
    clicked
}

/// The heading, block rows and meta card inside the outline rail.
fn outline_body(
    ui: &mut egui::Ui,
    topic: HelpTopic,
    active: usize,
    localizer: &Localizer,
    theme: Theme,
) -> Option<usize> {
    let mut clicked = None;
    let title = localizer.tr("help-outline-title");
    section_caption(ui, theme, &title);
    ui.add_space(9.0);
    let page = page(topic);
    for (index, block) in page.blocks.iter().enumerate() {
        let label = localizer.tr(block.title);
        let (item_rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), egui::Sense::hover());
        let id = ui.make_persistent_id(("help-outline", index));
        let response = ui
            .interact(item_rect, id, egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label.clone())
        });
        if response.clicked() {
            clicked = Some(index);
        }
        let selected = index == active;
        let painter = ui.painter();
        if selected {
            painter.rect_filled(item_rect, egui::CornerRadius::same(6), theme.press());
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(item_rect.left(), item_rect.top() + 5.0),
                    egui::vec2(3.0, item_rect.height() - 10.0),
                ),
                egui::CornerRadius::same(2),
                theme.accent(),
            );
        } else if response.hovered() {
            painter.rect_filled(item_rect, egui::CornerRadius::same(6), theme.hover());
        }
        let ink = if selected {
            selected_ink(theme)
        } else {
            theme.text_secondary()
        };
        let max_label = (item_rect.width() - 33.0).max(20.0);
        let mut job = egui::text::LayoutJob {
            wrap: egui::text::TextWrapping::truncate_at_width(max_label),
            ..Default::default()
        };
        job.append(
            &label,
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::proportional(11.8),
                color: ink,
                line_height: Some(16.0),
                ..Default::default()
            },
        );
        let galley = painter.layout_job(job);
        let pos = egui::pos2(
            item_rect.left() + 9.0,
            item_rect.center().y - galley.size().y * 0.5,
        );
        painter.galley(pos, galley, ink);
        painter.text(
            egui::pos2(item_rect.right() - 8.0, item_rect.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{:02}", index + 1),
            egui::FontId::monospace(9.5),
            help_faint(theme),
        );
        ui.add_space(2.0);
    }
    ui.add_space(14.0);
    let (line, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(10.0), 1.0),
        egui::Sense::hover(),
    );
    ui.painter().hline(
        line.x_range(),
        line.center().y,
        egui::Stroke::new(1.0, help_line(theme)),
    );
    ui.add_space(14.0);
    outline_topic_info(ui, topic, page, localizer, theme);
    clicked
}

/// The "In this topic" card: clip count and lengths, windows and the next page.
fn outline_topic_info(
    ui: &mut egui::Ui,
    topic: HelpTopic,
    page: &crate::windows::help_blocks::Page,
    localizer: &Localizer,
    theme: Theme,
) {
    let title = localizer.tr("help-outline-topic");
    section_caption(ui, theme, &title);
    ui.add_space(9.0);
    let clips: Vec<HelpClip> = page
        .blocks
        .iter()
        .flat_map(|block| block.clips.iter().map(|(clip, _)| *clip))
        .collect();
    if !clips.is_empty() {
        let low = clips
            .iter()
            .map(|clip| help_video::duration(*clip))
            .fold(f32::INFINITY, f32::min)
            .ceil() as u32;
        let high = clips
            .iter()
            .map(|clip| help_video::duration(*clip))
            .fold(0.0_f32, f32::max)
            .ceil() as u32;
        let value = if clips.len() == 1 || low == high {
            format!("{} · 0:{low:02}", clips.len())
        } else {
            format!("{} · 0:{low:02}–0:{high:02}", clips.len())
        };
        outline_meta(ui, theme, &localizer.tr("help-outline-video"), &value);
    }
    let windows = topic
        .windows()
        .iter()
        .map(|(name, _)| localizer.tr(name))
        .collect::<Vec<_>>()
        .join(" · ");
    if !windows.is_empty() {
        outline_meta(ui, theme, &localizer.tr("help-outline-windows"), &windows);
    }
    if let Some(next) = next_topic(topic) {
        let label = localizer.tr(next.title());
        outline_meta(ui, theme, &localizer.tr("help-outline-next"), &label);
    }
}

fn next_topic(topic: HelpTopic) -> Option<HelpTopic> {
    let index = HelpTopic::ALL.iter().position(|item| *item == topic)?;
    HelpTopic::ALL.get(index + 1).copied()
}

fn outline_meta(ui: &mut egui::Ui, theme: Theme, label: &str, value: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add_sized(
            [62.0, 15.0],
            egui::Label::new(
                egui::RichText::new(label)
                    .size(10.2)
                    .color(theme.text_tertiary()),
            ),
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(value)
                    .size(10.2)
                    .color(theme.text_secondary()),
            )
            .truncate(),
        )
        .on_hover_text(value);
    });
    ui.add_space(7.0);
}

/// The toolbar search field framed in the new style.
pub(crate) fn toolbar_search(
    ui: &mut egui::Ui,
    query: &mut String,
    hint: &str,
    theme: Theme,
) -> egui::Response {
    egui::Frame::NONE
        .fill(theme.field())
        .stroke(egui::Stroke::new(1.0, theme.panel_stroke()))
        .corner_radius(7)
        .inner_margin(egui::Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.visuals_mut().extreme_bg_color = egui::Color32::TRANSPARENT;
            ui.add(
                egui::TextEdit::singleline(query)
                    .frame(egui::Frame::NONE)
                    .hint_text(hint)
                    .desired_width(300.0),
            )
        })
        .inner
}
