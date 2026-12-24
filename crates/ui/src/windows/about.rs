//! The About window: the finished brand, the build identity and the links.
//!
//! The compact v3 mockup (in the private `etcharion-internal` repository): the
//! wordmark, one version line, the author, three inline link rows and a footer
//! pinned to the bottom. The window follows the shared size rule, so the adapter
//! is clipped with an ellipsis at the minimum width instead of asking for a
//! wider frame.

use std::time::{Duration, Instant};

use super::stable_window::{RectForce, WindowSize, bound_content, keep_window_rect, sized_window};
use crate::brand;
use crate::*;

/// The stable size of the About window: the compact corner popup opens at 400 by
/// 420; a drag may reach 480 by 500 and never below 360 by 420, where the link
/// notes drop and the adapter still reads as one clipped line.
pub(crate) const ABOUT_WINDOW: WindowSize =
    WindowSize::new([400.0, 420.0], [360.0, 420.0], [480.0, 500.0]);

/// The project's repository, the one line the owner changes here.
pub(crate) const GITHUB_URL: &str = "https://github.com/YumiShiroma/Etcharion";

/// Monthly support subscription, the one line the owner changes here.
pub(crate) const BOOSTY_URL: &str = "https://boosty.to/etcharion";

/// One-off donation, the one line the owner changes here.
pub(crate) const DALINK_URL: &str = "https://dalink.to/etcharion";

/// The public releases page, opened in the system browser for updates.
pub(crate) const RELEASES_URL: &str = "https://github.com/YumiShiroma/Etcharion/releases/latest";

/// The author's profile, which the name in [`author_row`] links to.
const AUTHOR_URL: &str = "https://github.com/YumiShiroma";

/// The author's handle, drawn beside the real name.
const AUTHOR_HANDLE: &str = "YumiShiroma";

/// The tile's letters: the author's initials, not copy.
const MONOGRAM: &str = "VK";
/// The copy affordance's glyph.
const COPY_GLYPH: &str = crate::fonts::ICON_COPY;
/// How long the copy button says the URL was copied.
const COPIED_HOLD: Duration = Duration::from_secs(1);
/// Width of the author-and-links column, centred under the wordmark.
const BLOCK_WIDTH: f32 = 300.0;
/// The monogram tile's side.
const TILE: f32 = 24.0;
/// Gap between the monogram tile and the author's name.
const TILE_GAP: f32 = 2.0;
/// Point size of the author's name.
const NAME_SIZE: f32 = 12.5;
/// Point size of the author's handle.
const HANDLE_SIZE: f32 = 10.5;
/// Point size of the author's role.
const ROLE_SIZE: f32 = 10.5;
/// Width the copy affordance asks for, so a row can reserve it at its right.
const COPY_WIDTH: f32 = 30.0;
/// Share of the content width the wordmark takes.
const WORDMARK_SHARE: f32 = 0.68;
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
    /// The updates link's name.
    pub(crate) update: String,
    /// The updates link's one-word note.
    pub(crate) update_note: String,
    /// The support link's name.
    pub(crate) support: String,
    /// The support link's one-word note.
    pub(crate) support_note: String,
    /// The donation link's name.
    pub(crate) donate: String,
    /// The donation link's note.
    pub(crate) donate_note: String,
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
        version: &str,
    ) -> Self {
        let profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        Self {
            // The version is settled at build time: a release prints its own
            // number, a development build the stage the log counts.
            version: localizer.tr_args("about-version", &[("version", version.to_owned())]),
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
            update: localizer.tr("about-update"),
            update_note: localizer.tr("about-update-note"),
            support: localizer.tr("about-support"),
            support_note: localizer.tr("about-support-note"),
            donate: localizer.tr("about-donate"),
            donate_note: localizer.tr("about-donate-note"),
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
        let screen = crate::window_area(&self.layout, ctx);
        let target = ABOUT_WINDOW.open_rect(self.layout.windows.get("about").copied(), screen);
        let forcing = self.ui.about.rect_force.step(open, target);
        let model = AboutModel::new(
            &self.localizer,
            &self.frame.adapter,
            self.frame.lit_pixels,
            self.build_commit,
            self.build_date,
            self.build_version,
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
    // block is narrower than the window, so `set_max_width` hands the layout a
    // box of exactly the block, and the centred layout places that box on the
    // window's axis instead of leaving a hand-computed offset to be spent on
    // item spacing.
    let block = width.min(BLOCK_WIDTH);
    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
        ui.set_max_width(block);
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
            crate::fonts::ICON_EXTERNAL,
            true,
        );
        ui.add_space(6.0);
        link_row(
            ui,
            model,
            theme,
            copy,
            1,
            &model.update,
            &model.update_note,
            RELEASES_URL,
            crate::fonts::ICON_EXTERNAL,
            false,
        );
        ui.add_space(6.0);
        link_row(
            ui,
            model,
            theme,
            copy,
            2,
            &model.support,
            &model.support_note,
            BOOSTY_URL,
            crate::fonts::ICON_HEART,
            false,
        );
        ui.add_space(6.0);
        link_row(
            ui,
            model,
            theme,
            copy,
            3,
            &model.donate,
            &model.donate_note,
            DALINK_URL,
            crate::fonts::ICON_HEART,
            false,
        );
    });
    let footer_top = top + height - FOOTER_HEIGHT;
    let gap = footer_top - ui.cursor().top();
    if gap > 0.0 {
        ui.add_space(gap);
    }
    about_footer(ui, model, theme, width)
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
            font_id: egui::FontId::proportional(10.5),
            color: theme.text_tertiary(),
            ..Default::default()
        },
    );
    job.append(
        &model.build,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::monospace(10.5),
            color: theme.text_tertiary(),
            ..Default::default()
        },
    );
    job
}

/// The 24-point monogram tile, the author, the handle and the role, as one
/// group: the centred column places the group, so the tile and the last text
/// keep equal margins instead of an offset computed from the block.
fn author_row(ui: &mut egui::Ui, model: &AboutModel, theme: Theme) {
    let spacing = ui.spacing().item_spacing.x;
    let handle = format!("@{AUTHOR_HANDLE}");
    let (line, role) = {
        let measure = |text: &str, font: egui::FontId| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font, theme.text())
                .size()
                .x
        };
        let name = measure(&model.author, egui::FontId::proportional(NAME_SIZE));
        let handle = measure(&handle, egui::FontId::monospace(HANDLE_SIZE));
        let role = measure(&model.role, egui::FontId::proportional(ROLE_SIZE));
        (name + spacing + handle, role)
    };
    let room = (ui.available_width() - TILE - TILE_GAP - spacing).max(0.0);
    let column = line.max(role).min(room);
    ui.allocate_ui_with_layout(
        egui::vec2(TILE + TILE_GAP + spacing + column, TILE),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            author_tile(ui, theme);
            ui.add_space(TILE_GAP);
            ui.allocate_ui_with_layout(
                egui::vec2(column, TILE),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.hyperlink_to(
                            egui::RichText::new(&model.author).size(NAME_SIZE).strong(),
                            AUTHOR_URL,
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&handle)
                                    .monospace()
                                    .size(HANDLE_SIZE)
                                    .color(theme.text_tertiary()),
                            )
                            .truncate(),
                        );
                    });
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&model.role)
                                .size(ROLE_SIZE)
                                .color(theme.text_secondary()),
                        )
                        .truncate(),
                    );
                },
            );
        },
    );
}

/// The monogram tile: the author's initials on a rounded field.
fn author_tile(ui: &mut egui::Ui, theme: Theme) {
    let (tile, response) = ui.allocate_exact_size(egui::vec2(TILE, TILE), egui::Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), MONOGRAM)
    });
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
        egui::FontId::monospace(10.5),
        theme.text(),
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
    glyph: &str,
    primary: bool,
) {
    let width = ui.available_width();
    let spacing = ui.spacing().item_spacing.x;
    let height = 34.0;
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let ink = if primary {
                theme.accent()
            } else {
                theme.text_secondary()
            };
            ui.add_sized(
                [14.0, 14.0],
                egui::Label::new(egui::RichText::new(glyph).size(11.5).color(ink)),
            );
            let body_width = (ui.available_width() - COPY_WIDTH - spacing).max(0.0);
            ui.allocate_ui_with_layout(
                egui::vec2(body_width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    // Take the whole reserved width, so the copy button after it
                    // lands on the column's right edge instead of after the text.
                    ui.set_min_width(body_width);
                    ui.horizontal(|ui| {
                        ui.hyperlink_to(
                            egui::RichText::new(name).size(11.5).strong(),
                            url.to_owned(),
                        );
                        if width >= NOTE_WIDTH {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(note)
                                        .size(10.5)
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
                                .size(10.5)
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
                    .size(10.5)
                    .color(theme.text_secondary()),
            )
            .min_size(egui::vec2(COPY_WIDTH, 20.0)),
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
            .layout_no_wrap(model.verify.clone(), egui::FontId::monospace(10.5), quiet);
    let verify_left = rect.right() - verify.size().x;
    ui.painter()
        .galley(egui::pos2(verify_left, top), verify, quiet);
    let label = ui.painter().layout_no_wrap(
        model.adapter_label.clone(),
        egui::FontId::proportional(10.5),
        quiet,
    );
    let label_width = label.size().x;
    ui.painter()
        .galley(egui::pos2(rect.left(), top), label, quiet);
    let mut job = egui::text::LayoutJob::single_section(
        model.adapter.clone(),
        egui::TextFormat {
            font_id: egui::FontId::monospace(10.5),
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
        let localizer = crate::test_support::english();
        AboutModel::new(
            &localizer,
            adapter,
            (1920, 1080),
            "8ea1c3f",
            "2026-11-23",
            "0.0.1055",
        )
    }

    #[test]
    fn the_version_is_what_the_build_settled_and_the_build_names_the_source() {
        let model = model("test adapter");
        assert_eq!(model.version, "Etcharion 0.0.1055");
        assert!(
            model.build.starts_with("8ea1c3f · 2026-11-23"),
            "{}",
            model.build
        );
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
        assert_eq!(outer, egui::vec2(400.0, 420.0));
        assert_eq!(harness.state().size.default, [400.0, 420.0]);
    }

    #[test]
    fn the_narrow_window_clips_the_adapter_and_does_not_widen() {
        let adapter = "AMD Radeon RX 6800 (RADV NAVI21) [Vulkan, 24.2.7] — a long adapter name";
        let mut harness = Harness::builder()
            .with_size([1000.0, 900.0])
            .build_ui_state(
                probe_window,
                Probe::new(Some([100.0, 100.0, 360.0, 420.0]), adapter),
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
    fn the_link_names_show_their_urls() {
        let model = model("test adapter");
        let mut harness = Harness::builder().with_size([420.0, 440.0]).build_ui_state(
            move |ui, state: &mut (brand::WordmarkCache, CopyState)| {
                Theme::Dark.apply(ui.ctx());
                let height = ui.available_height();
                about_body(ui, &model, Theme::Dark, &mut state.0, &mut state.1, height);
            },
            (brand::WordmarkCache::default(), CopyState::default()),
        );
        harness.run();
        harness.get_by_label(GITHUB_URL);
        harness.get_by_label(RELEASES_URL);
        harness.get_by_label(BOOSTY_URL);
        harness.get_by_label(DALINK_URL);
    }

    #[test]
    fn the_update_link_opens_the_latest_release_page() {
        let about = model("test adapter");
        let update = about.update.clone();
        let mut harness = Harness::builder().with_size([420.0, 440.0]).build_ui_state(
            move |ui, state: &mut (brand::WordmarkCache, CopyState)| {
                Theme::Dark.apply(ui.ctx());
                let height = ui.available_height();
                about_body(ui, &about, Theme::Dark, &mut state.0, &mut state.1, height);
            },
            (brand::WordmarkCache::default(), CopyState::default()),
        );
        harness.run();
        harness.get_by_label(&update).click();
        harness.step();
        let opened = harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                egui::OutputCommand::OpenUrl(url) => Some(url.url.clone()),
                _ => None,
            });
        assert_eq!(opened.as_deref(), Some(RELEASES_URL));
    }

    #[test]
    fn the_author_name_is_a_link_to_the_profile() {
        let about = model("test adapter");
        let name = about.author.clone();
        assert_eq!(name, "Viktor Kunavin");
        let mut harness = Harness::builder().with_size([420.0, 440.0]).build_ui_state(
            move |ui, state: &mut (brand::WordmarkCache, CopyState)| {
                Theme::Dark.apply(ui.ctx());
                let height = ui.available_height();
                about_body(ui, &about, Theme::Dark, &mut state.0, &mut state.1, height);
            },
            (brand::WordmarkCache::default(), CopyState::default()),
        );
        harness.run();
        harness.get_by_label(&name).click();
        harness.step();
        let opened = harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                egui::OutputCommand::OpenUrl(url) => Some(url.url.clone()),
                _ => None,
            });
        assert_eq!(opened.as_deref(), Some(AUTHOR_URL));
    }

    /// Every rect of the About body that carries its horizontal axis, as the
    /// accessibility tree reports it.
    struct Axis {
        body: egui::Rect,
        tile: egui::Rect,
        author: egui::Rect,
        last: egui::Rect,
        last_link: egui::Rect,
        buttons: Vec<egui::Rect>,
    }

    /// Renders the body in a harness of `size` and collects the axis rects.
    fn about_axis(size: [f32; 2]) -> Axis {
        let about = model("test adapter");
        let mut harness = Harness::builder().with_size(size).build_ui_state(
            move |ui, state: &mut (brand::WordmarkCache, CopyState, egui::Rect)| {
                Theme::Dark.apply(ui.ctx());
                state.2 = ui.max_rect();
                let height = ui.available_height();
                about_body(ui, &about, Theme::Dark, &mut state.0, &mut state.1, height);
            },
            (
                brand::WordmarkCache::default(),
                CopyState::default(),
                egui::Rect::NOTHING,
            ),
        );
        harness.run();
        let probe = model("test adapter");
        let last = harness
            .get_by_label(&format!("@{AUTHOR_HANDLE}"))
            .rect()
            .union(harness.get_by_label(&probe.role).rect());
        Axis {
            body: harness.state().2,
            tile: harness.get_by_label(MONOGRAM).rect(),
            author: harness.get_by_label(&probe.author).rect(),
            last,
            last_link: harness.get_by_label(DALINK_URL).rect(),
            buttons: harness
                .get_all_by_label(COPY_GLYPH)
                .map(|node| node.rect())
                .collect(),
        }
    }

    /// The margins the eye compares: the monogram tile's on the left, the last
    /// text of the author row on the right.
    fn margins(axis: &Axis) -> (f32, f32) {
        (
            axis.tile.left() - axis.body.left(),
            axis.body.right() - axis.last.right(),
        )
    }

    /// The author row is one unit whose first element is the monogram tile and
    /// whose last is the handle or the role; it sits as far from the right edge
    /// as the tile does from the left, and a copy button mirrors that margin.
    #[test]
    fn the_author_row_and_the_copy_buttons_share_the_window_axis() {
        let axis = about_axis([400.0, 420.0]);
        let (left, right) = margins(&axis);
        assert!(
            (left - right).abs() <= 1.0,
            "the author row leans: {left} pt left, {right} pt right"
        );
        assert!(
            axis.author.left() > axis.tile.right(),
            "the author's name is not after the tile"
        );
        assert_eq!(axis.buttons.len(), 4);
        assert_links_clear_footer(&axis);
        let edge = (axis.body.width() - axis.body.width().min(BLOCK_WIDTH)) * 0.5;
        for button in &axis.buttons {
            let margin = axis.body.right() - button.right();
            assert!(
                (margin - edge).abs() <= 1.0,
                "a copy button ends {margin} pt from the edge, the block ends {edge} pt from it"
            );
        }
    }

    /// The last link row stays above the painted footer line.
    fn assert_links_clear_footer(axis: &Axis) {
        let footer_top = axis.body.bottom() - FOOTER_HEIGHT;
        assert!(
            axis.last_link.bottom() <= footer_top + 0.5,
            "the last link ends at {} but the footer starts at {footer_top}",
            axis.last_link.bottom()
        );
    }

    /// The minimum window keeps the same axis and nothing leaves the content.
    #[test]
    fn the_narrow_about_row_keeps_the_axis_and_nothing_overflows() {
        let axis = about_axis([360.0, 420.0]);
        let (left, right) = margins(&axis);
        assert!(
            (left - right).abs() <= 1.0,
            "the narrow author row leans: {left} pt left, {right} pt right"
        );
        for rect in [axis.tile, axis.author, axis.last] {
            assert!(
                rect.left() >= axis.body.left() && rect.right() <= axis.body.right(),
                "{rect:?} leaves {:?}",
                axis.body
            );
        }
        for button in &axis.buttons {
            assert!(
                button.right() <= axis.body.right() + 1.0,
                "a copy button leaves {:?}",
                axis.body
            );
        }
        assert_links_clear_footer(&axis);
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
            "about-update",
            "about-update-note",
            "about-support",
            "about-support-note",
            "about-donate",
            "about-donate-note",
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
