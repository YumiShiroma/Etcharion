//! The About window: the finished brand, the build identity and the two links.
//!
//! The compact v3 mockup in `design/about/index.html`: the wordmark, one version
//! line, the author, two inline link rows and a footer pinned to the bottom. The
//! window follows the shared size rule, so the adapter is clipped with an
//! ellipsis at the minimum width instead of asking for a wider frame.

use std::time::{Duration, Instant};

use super::stable_window::{RectForce, WindowSize, bound_content, keep_window_rect, sized_window};
use crate::brand;
use crate::*;

/// The stable size of the About window: the compact corner popup opens at 400 by
/// 340; a drag may reach 480 by 420 and never below 360 by 320, where the link
/// notes drop and the adapter still reads as one clipped line.
pub(crate) const ABOUT_WINDOW: WindowSize =
    WindowSize::new([400.0, 340.0], [360.0, 320.0], [480.0, 420.0]);

/// The project's repository, the one line the owner changes here.
pub(crate) const GITHUB_URL: &str = "https://github.com/yumi_shiroma/etcharion";

/// Where the author takes support, the one line the owner changes here.
pub(crate) const SPONSORS_URL: &str = "https://github.com/sponsors/yumi_shiroma";

/// The tile's letters: the author's initials, not copy.
const MONOGRAM: &str = "YS";
/// The copy affordance's glyph.
const COPY_GLYPH: &str = crate::fonts::ICON_COPY;
/// How long the copy button says the URL was copied.
const COPIED_HOLD: Duration = Duration::from_secs(1);
/// Width of the author-and-links column, centred under the wordmark.
const BLOCK_WIDTH: f32 = 300.0;
/// Share of the content width the wordmark takes.
const WORDMARK_SHARE: f32 = 0.6;
/// Row height of the footer's adapter line.
const FOOTER_HEIGHT: f32 = 16.0;
/// Gap between a footer label and its value.
const FOOTER_GAP: f32 = 6.0;
/// Content width below which a link's one-word note is dropped.
const NOTE_WIDTH: f32 = 360.0;

/// The About window's own state: the forced rect and the copy feedback.
#[derive(Default)]
pub(crate) struct AboutUi {
    /// Forces the computed rect while egui's remembered one differs.
    pub(crate) rect_force: RectForce,
    /// The link row whose URL was just copied, and when.
    pub(crate) copy: CopyState,
    /// The wordmark texture, kept for the width and scale it was made for.
    pub(crate) wordmark: brand::WordmarkCache,
}

/// Which copy button last wrote to the clipboard, and when.
#[derive(Default)]
pub(crate) struct CopyState {
    /// Row index and the instant of the press.
    copied: Option<(usize, Instant)>,
}

impl CopyState {
    /// Whether this row still shows the copied tooltip.
    fn shows_copied(&self, row: usize) -> bool {
        matches!(
            self.copied,
            Some((copied_row, at)) if copied_row == row && at.elapsed() < COPIED_HOLD
        )
    }

    /// Records a press on `row`, so its tooltip changes for [`COPIED_HOLD`].
    fn remember(&mut self, row: usize) {
        self.copied = Some((row, Instant::now()));
    }
}

/// Every string the About body draws, already localised.
///
/// The body itself takes no localiser, so a test renders it without a shell and
/// the window passes one model built once per frame.
pub(crate) struct AboutModel {
    /// `Etcharion 0.0.1`.
    pub(crate) version: String,
    /// The short hash, date and profile.
    pub(crate) build: String,
    /// The author's name.
    pub(crate) author: String,
    /// The author's role.
    pub(crate) role: String,
    /// The repository link's name.
    pub(crate) github: String,
    /// The repository link's one-word note.
    pub(crate) github_note: String,
    /// The support link's name.
    pub(crate) support: String,
    /// The support link's one-word note.
    pub(crate) support_note: String,
    /// The copy affordance's tooltip.
    pub(crate) copy: String,
    /// The tooltip just after a copy.
    pub(crate) copied: String,
    /// The footer's adapter label.
    pub(crate) adapter_label: String,
    /// The adapter's name, backend and driver.
    pub(crate) adapter: String,
    /// The lit-pixel check, with its count already in it.
    pub(crate) verify: String,
}

impl AboutModel {
    /// Builds the model from what the frame measured and named.
    pub(crate) fn new(
        localizer: &Localizer,
        adapter: &str,
        lit_pixels: (u32, u32),
        commit: &str,
        built: &str,
    ) -> Self {
        let profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        Self {
            version: localizer.tr_args(
                "about-version",
                &[("version", env!("CARGO_PKG_VERSION").to_owned())],
            ),
            build: localizer.tr_args(
                "about-build",
                &[
                    ("commit", commit.to_owned()),
                    ("date", built.to_owned()),
                    ("profile", profile.to_owned()),
                ],
            ),
            author: localizer.tr("about-author"),
            role: localizer.tr("about-role"),
            github: localizer.tr("about-github"),
            github_note: localizer.tr("about-github-note"),
            support: localizer.tr("about-support"),
            support_note: localizer.tr("about-support-note"),
            copy: localizer.tr("about-copy"),
            copied: localizer.tr("about-copied"),
            adapter_label: localizer.tr("about-adapter"),
            adapter: adapter.to_owned(),
            verify: format!(
                "{} {}x{}",
                localizer.tr("about-verify"),
                lit_pixels.0,
                lit_pixels.1
            ),
        }
    }
}

impl Shell {
    /// The About window: the brand, the build identity and the two links.
    pub(crate) fn about_window(&mut self, ctx: &egui::Context) {
        if !self.menus.show_about {
            return;
        }
        let mut open = true;
        let screen = ctx.content_rect();
        let target = ABOUT_WINDOW.open_rect(self.layout.windows.get("about").copied(), screen);
        let forcing = self.ui.about.rect_force.step(open, target);
        let model = AboutModel::new(
            &self.localizer,
            &self.frame.adapter,
            self.frame.lit_pixels,
            self.build_commit,
            self.build_date,
        );
        let theme = self.theme;
        let window = sized_window(
            self.localizer.tr("about-title"),
            "about",
            ABOUT_WINDOW,
            target,
            forcing,
        )
        .open(&mut open);
        let wordmark = &mut self.ui.about.wordmark;
        let copy = &mut self.ui.about.copy;
        let shown = window.show(ctx, |ui| {
            let height = bound_content(ui, target);
            about_body(ui, &model, theme, wordmark, copy, height);
        });
        let keep = keep_window_rect(
            &mut self.ui.about.rect_force,
            ABOUT_WINDOW,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
        if self.layout.windows.get("about") != Some(&keep) {
            self.layout.windows.insert("about".to_owned(), keep);
        }
        if !open {
            self.menus.show_about = false;
        }
    }
}

/// Draws every row of the About body into the bounded content.
///
/// Returns whether the footer elided the adapter. The caller ignores the flag;
/// the narrow-window test does not.
fn about_body(
    ui: &mut egui::Ui,
    model: &AboutModel,
    theme: Theme,
    wordmark: &mut brand::WordmarkCache,
    copy: &mut CopyState,
    height: f32,
) -> bool {
    let width = ui.available_width();
    let top = ui.cursor().top();
    ui.vertical_centered(|ui| {
        let wordmark_width = (width * WORDMARK_SHARE).max(1.0);
        let ppp = ui.ctx().pixels_per_point();
        let pixels = (wordmark_width * ppp).round().max(1.0) as u32;
        let texture = wordmark.texture(ui.ctx(), pixels, ppp);
        let size = egui::vec2(wordmark_width, wordmark_width * brand::WORDMARK_ASPECT);
        ui.add(
            egui::Image::from_texture(egui::load::SizedTexture::new(texture.id(), size))
                .fit_to_exact_size(size),
        );
        ui.add_space(9.0);
        ui.label(version_line(model, theme, width));
    });
    ui.add_space(10.0);
    // The author and the links are one column, centred under the wordmark: the
    // block is narrower than the window, so the rows must not stretch to its
    // edges or the composition leans left.
    let block = width.min(BLOCK_WIDTH);
    ui.horizontal(|ui| {
        ui.add_space(block_offset(width));
        ui.vertical(|ui| {
            ui.set_width(block);
            author_row(ui, model, theme);
            ui.add_space(10.0);
            link_row(
                ui,
                model,
                theme,
                copy,
                0,
                &model.github,
                &model.github_note,
                GITHUB_URL,
                true,
            );
            ui.add_space(6.0);
            link_row(
                ui,
                model,
                theme,
                copy,
                1,
                &model.support,
                &model.support_note,
                SPONSORS_URL,
                false,
            );
        });
    });
    let footer_top = top + height - FOOTER_HEIGHT;
    let gap = footer_top - ui.cursor().top();
    if gap > 0.0 {
        ui.add_space(gap);
    }
    about_footer(ui, model, theme, width)
}

/// The space to the left of the centred block: zero once it fills the width.
fn block_offset(width: f32) -> f32 {
    ((width - width.min(BLOCK_WIDTH)) * 0.5).max(0.0)
}

/// The version in its strong size, with the build identity beside it, centred.
fn version_line(model: &AboutModel, theme: Theme, width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    job.append(
        &model.version,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::proportional(14.0),
            color: theme.text(),
            ..Default::default()
        },
    );
    job.append(
        "  ",
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::proportional(9.0),
            color: theme.text_tertiary(),
            ..Default::default()
        },
    );
    job.append(
        &model.build,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::monospace(9.0),
            color: theme.text_tertiary(),
            ..Default::default()
        },
    );
    job
}

/// The 24-point monogram tile, the author, the handle and the role.
fn author_row(ui: &mut egui::Ui, model: &AboutModel, theme: Theme) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(width, 24.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let (tile, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
            ui.painter().rect(
                tile,
                egui::CornerRadius::same(6),
                theme.field(),
                egui::Stroke::new(1.0, theme.panel_stroke()),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                tile.center(),
                egui::Align2::CENTER_CENTER,
                MONOGRAM,
                egui::FontId::monospace(8.5),
                theme.text(),
            );
            ui.add_space(2.0);
            let text_width = ui.available_width().max(0.0);
            ui.allocate_ui_with_layout(
                egui::vec2(text_width, 24.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&model.author).size(11.0).strong());
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("@{}", model.author))
                                    .monospace()
                                    .size(9.0)
                                    .color(theme.text_tertiary()),
                            )
                            .truncate(),
                        );
                    });
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&model.role)
                                .size(9.5)
                                .color(theme.text_secondary()),
                        )
                        .truncate(),
                    );
                },
            );
        },
    );
}

/// One link row: the glyph, a real hyperlink, the note, the URL and copy.
#[allow(clippy::too_many_arguments)]
fn link_row(
    ui: &mut egui::Ui,
    model: &AboutModel,
    theme: Theme,
    copy: &mut CopyState,
    row: usize,
    name: &str,
    note: &str,
    url: &str,
    primary: bool,
) {
    let width = ui.available_width();
    let height = if width >= NOTE_WIDTH { 34.0 } else { 25.0 };
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let glyph = if primary {
                crate::fonts::ICON_EXTERNAL
            } else {
                crate::fonts::ICON_HEART
            };
            let ink = if primary {
                theme.accent()
            } else {
                theme.text_secondary()
            };
            ui.add_sized(
                [14.0, 14.0],
                egui::Label::new(egui::RichText::new(glyph).size(11.0).color(ink)),
            );
            let body_width = (ui.available_width() - 30.0).max(0.0);
            ui.allocate_ui_with_layout(
                egui::vec2(body_width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.hyperlink_to(
                            egui::RichText::new(name).size(11.0).strong(),
                            url.to_owned(),
                        );
                        if width >= NOTE_WIDTH {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(note)
                                        .size(9.5)
                                        .color(theme.text_secondary()),
                                )
                                .truncate(),
                            );
                        }
                    });
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(url)
                                .monospace()
                                .size(8.5)
                                .color(theme.text_tertiary()),
                        )
                        .truncate(),
                    );
                },
            );
            copy_button(ui, model, theme, copy, row, url);
        },
    );
}

/// The copy affordance: the URL on the clipboard and a tooltip that changes.
fn copy_button(
    ui: &mut egui::Ui,
    model: &AboutModel,
    theme: Theme,
    copy: &mut CopyState,
    row: usize,
    url: &str,
) {
    let tooltip = if copy.shows_copied(row) {
        model.copied.as_str()
    } else {
        model.copy.as_str()
    };
    let response = ui
        .add(
            egui::Button::new(
                egui::RichText::new(COPY_GLYPH)
                    .size(10.0)
                    .color(theme.text_secondary()),
            )
            .min_size(egui::vec2(22.0, 20.0)),
        )
        .on_hover_text(tooltip);
    if response.clicked() {
        ui.ctx().copy_text(url.to_owned());
        copy.remember(row);
        ui.ctx().request_repaint_after(COPIED_HOLD);
    }
}

/// The footer: the adapter clipped on the left, the lit-pixel count on the right.
fn about_footer(ui: &mut egui::Ui, model: &AboutModel, theme: Theme, width: f32) -> bool {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, FOOTER_HEIGHT), egui::Sense::hover());
    let quiet = theme.text_tertiary();
    let top = rect.top() + 1.0;
    let verify =
        ui.painter()
            .layout_no_wrap(model.verify.clone(), egui::FontId::monospace(9.0), quiet);
    let verify_left = rect.right() - verify.size().x;
    ui.painter()
        .galley(egui::pos2(verify_left, top), verify, quiet);
    let label = ui.painter().layout_no_wrap(
        model.adapter_label.clone(),
        egui::FontId::proportional(9.0),
        quiet,
    );
    let label_width = label.size().x;
    ui.painter()
        .galley(egui::pos2(rect.left(), top), label, quiet);
    let mut job = egui::text::LayoutJob::single_section(
        model.adapter.clone(),
        egui::TextFormat {
            font_id: egui::FontId::monospace(9.0),
            color: quiet,
            ..Default::default()
        },
    );
    job.wrap.max_width =
        (verify_left - FOOTER_GAP - (rect.left() + label_width + FOOTER_GAP)).max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let adapter = ui.painter().layout_job(job);
    let clipped = adapter.elided;
    ui.painter().galley(
        egui::pos2(rect.left() + label_width + FOOTER_GAP, top),
        adapter,
        quiet,
    );
    clipped
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn model(adapter: &str) -> AboutModel {
        let localizer = Localizer::new("en").expect("the locale loads");
        AboutModel::new(&localizer, adapter, (1920, 1080), "8ea1c3f", "2026-11-23")
    }

    /// The About window as the shell mounts it, without the shell.
    struct Probe {
        size: WindowSize,
        remembered: Option<[f32; 4]>,
        force: RectForce,
        wordmark: brand::WordmarkCache,
        copy: CopyState,
        model: AboutModel,
        clipped: bool,
    }

    impl Probe {
        fn new(remembered: Option<[f32; 4]>, adapter: &str) -> Self {
            Self {
                size: ABOUT_WINDOW,
                remembered,
                force: RectForce::default(),
                wordmark: brand::WordmarkCache::default(),
                copy: CopyState::default(),
                model: model(adapter),
                clipped: false,
            }
        }
    }

    fn probe_window(ui: &mut egui::Ui, state: &mut Probe) {
        let screen = ui.ctx().content_rect();
        let target = state.size.open_rect(state.remembered, screen);
        let mut open = true;
        let forcing = state.force.step(open, target);
        let window = sized_window("About", "about", state.size, target, forcing);
        let window = window.open(&mut open);
        let shown = window.show(ui.ctx(), |ui| {
            let height = bound_content(ui, target);
            let Probe {
                model,
                wordmark,
                copy,
                clipped,
                ..
            } = state;
            *clipped = about_body(ui, model, Theme::Dark, wordmark, copy, height);
        });
        let _ = keep_window_rect(
            &mut state.force,
            state.size,
            window_rect(&shown),
            target,
            forcing,
            screen,
        );
    }

    fn frame(harness: &Harness<'_, Probe>) -> egui::Rect {
        harness
            .ctx
            .memory(|memory| memory.area_rect(egui::Id::new(("floating-window", "about"))))
            .expect("the About window was shown")
    }

    #[test]
    fn the_window_opens_at_its_default_size_after_two_frames() {
        let mut harness = Harness::builder()
            .with_size([1000.0, 900.0])
            .build_ui_state(probe_window, Probe::new(None, "test adapter"));
        for _ in 0..2 {
            harness.run();
        }
        let shown = frame(&harness);
        let outer = harness.state().force.outer_rect(shown).size();
        assert_eq!(outer, egui::vec2(400.0, 340.0));
        assert_eq!(harness.state().size.default, [400.0, 340.0]);
    }

    #[test]
    fn the_narrow_window_clips_the_adapter_and_does_not_widen() {
        let adapter = "AMD Radeon RX 6800 (RADV NAVI21) [Vulkan, 24.2.7] — a long adapter name";
        let mut harness = Harness::builder()
            .with_size([1000.0, 900.0])
            .build_ui_state(
                probe_window,
                Probe::new(Some([100.0, 100.0, 360.0, 320.0]), adapter),
            );
        for _ in 0..2 {
            harness.run();
        }
        assert_eq!(frame(&harness).width(), 360.0, "the footer widened it");
        assert!(harness.state().clipped, "the adapter was not elided");
    }

    #[test]
    fn about_reopening_forces_the_rect_again() {
        let target = ABOUT_WINDOW.open_rect(
            None,
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 1000.0)),
        );
        let mut force = RectForce::default();
        assert!(force.step(true, target));
        assert!(force.step(true, target));
        assert!(!force.step(true, target));
        assert!(!force.step(false, target));
        assert!(force.step(true, target), "a reopen was not forced");
    }

    #[test]
    fn the_two_link_names_show_their_urls() {
        let model = model("test adapter");
        let mut harness = Harness::builder().with_size([420.0, 360.0]).build_ui_state(
            move |ui, state: &mut (brand::WordmarkCache, CopyState)| {
                Theme::Dark.apply(ui.ctx());
                let height = ui.available_height();
                about_body(ui, &model, Theme::Dark, &mut state.0, &mut state.1, height);
            },
            (brand::WordmarkCache::default(), CopyState::default()),
        );
        harness.run();
        harness.get_by_label(GITHUB_URL);
        harness.get_by_label(SPONSORS_URL);
    }

    #[test]
    fn both_locales_carry_every_about_key() {
        let keys = [
            "about-title",
            "about-version",
            "about-build",
            "about-author",
            "about-role",
            "about-github",
            "about-github-note",
            "about-support",
            "about-support-note",
            "about-copy",
            "about-copied",
            "about-adapter",
            "about-verify",
        ];
        for locale in etcharion_i18n::AVAILABLE {
            let localizer = Localizer::new(locale).expect("the locale loads");
            for key in keys {
                assert!(localizer.has(key), "{locale}: {key} is missing");
            }
        }
    }
}

#[cfg(test)]
mod centring {
    use super::*;

    /// The block is centred: equal margins once there is room, none when the
    /// window is narrower than the block itself.
    #[test]
    fn the_block_sits_in_the_middle_and_never_overflows() {
        assert_eq!(block_offset(400.0), (400.0 - BLOCK_WIDTH) * 0.5);
        assert_eq!(block_offset(360.0), (360.0 - BLOCK_WIDTH) * 0.5);
        assert_eq!(block_offset(BLOCK_WIDTH), 0.0);
        assert_eq!(block_offset(200.0), 0.0, "no negative margin");
    }
}
