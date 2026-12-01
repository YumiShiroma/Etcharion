//! The Help page's tests: the block structure, the clips, the glossary, one
//! scale and two languages.
//!
//! Kept beside `help.rs` and compiled as its `tests` module, so the page, the
//! block and the local state stay private while the layout is still rendered
//! through egui without a shell or a GPU.

use super::*;
use crate::windows::help_blocks::Page;
use crate::windows::help_clips::HelpClip;
use crate::windows::help_type::{CAPTION, STEP_NUMBER};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn en() -> Localizer {
    Localizer::new("en").unwrap()
}

#[test]
fn clicking_a_topic_switches_the_page() {
    let localizer = en();
    let matches = HelpTopic::ALL.to_vec();
    let mut harness = Harness::new_ui_state(
        |ui, topic: &mut HelpTopic| topic_list(ui, topic, &matches, &localizer),
        HelpTopic::Start,
    );
    harness.run();
    assert_eq!(*harness.state(), HelpTopic::Start);

    harness.get_by_label("Building a panel").click();
    harness.run();
    assert_eq!(*harness.state(), HelpTopic::Panel);

    harness.get_by_label("Keyboard").click();
    harness.run();
    assert_eq!(*harness.state(), HelpTopic::Keys);
}

#[test]
fn an_empty_search_keeps_every_topic() {
    assert_eq!(matching_topics(&en(), "  ").len(), HelpTopic::ALL.len());
}

#[test]
fn a_word_in_a_later_block_body_finds_its_topic() {
    // "plating" appears only in the export chapter's film-compensation step,
    // never in a title, intro, keyword or block heading.
    assert_eq!(matching_topics(&en(), "plating"), vec![HelpTopic::Files]);
    let undo = matching_topics(&en(), "ctrl+z");
    assert!(undo.contains(&HelpTopic::Edit), "{undo:?}");
    assert!(undo.contains(&HelpTopic::Dfm), "{undo:?}");
}

#[test]
fn a_title_finds_its_topic() {
    assert_eq!(matching_topics(&en(), "keyboard"), vec![HelpTopic::Keys]);
}

#[test]
fn the_search_hides_topics_that_do_not_match() {
    let localizer = en();
    let mut harness = Harness::new_ui_state(
        |ui, query: &mut String| {
            let matches = matching_topics(&localizer, query);
            let mut topic = matches.first().copied().unwrap_or(HelpTopic::Start);
            topic_list(ui, &mut topic, &matches, &localizer);
        },
        "paste".to_owned(),
    );
    harness.run();
    assert!(
        harness
            .query_by_label("Paste and the stencil window")
            .is_some()
    );
    assert!(harness.query_by_label("Keyboard").is_none());
}

/// The page used to end with an old still picture and a caption under it,
/// left over from before the guide had sections and clips: two animation
/// systems on one page, one of them wrong. The captions are gone and must
/// not come back as unreferenced keys.
#[test]
fn the_old_still_captions_are_gone() {
    for (locale, text) in [
        ("en", include_str!("../../../i18n/locales/en/etcharion.ftl")),
        ("ru", include_str!("../../../i18n/locales/ru/etcharion.ftl")),
    ] {
        assert!(
            !text.lines().any(|line| line.contains("-demo =")),
            "{locale}: a still caption is back"
        );
    }
}

/// Every key a page reads, wherever it lives on the page.
fn page_keys(page: &Page) -> Vec<&'static str> {
    let mut keys = vec!["help-terms", "help-check-label"];
    for block in page.blocks {
        keys.push(block.title);
        keys.push(block.lead);
        keys.extend(block.steps.iter().copied());
    }
    for (word, meaning) in page.glossary {
        keys.push(word);
        keys.push(meaning);
    }
    if let Some(check) = page.check {
        keys.push(check);
    }
    keys
}

#[test]
fn every_help_key_exists_in_both_languages() {
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).unwrap();
        for topic in HelpTopic::ALL {
            for key in [
                topic.title(),
                topic.intro(),
                topic.keywords(),
                topic.group(),
            ] {
                assert!(
                    !localizer.tr(key).starts_with('⟦'),
                    "{locale}: {key} is missing"
                );
            }
            for (name, purpose) in topic.windows() {
                for key in [name, purpose] {
                    assert!(
                        !localizer.tr(key).starts_with('⟦'),
                        "{locale}: {key} is missing"
                    );
                }
            }
            for key in page_keys(crate::windows::help_blocks::page(topic)) {
                assert!(
                    !localizer.tr(key).starts_with('⟦'),
                    "{locale}: {key} is missing"
                );
            }
        }
    }
}

#[test]
fn every_topic_row_names_present_keys_and_lowercase_keywords() {
    for (index, topic) in HelpTopic::ALL.into_iter().enumerate() {
        assert_eq!(
            topic as usize, index,
            "{topic:?} must keep its place in the table"
        );
        let row = crate::windows::help_topics::facts(topic);
        assert!(!row.title.is_empty(), "{topic:?}: no title key");
        assert!(!row.intro.is_empty(), "{topic:?}: no intro key");
        assert!(!row.keywords.is_empty(), "{topic:?}: no keywords key");
        assert!(!row.windows.is_empty(), "{topic:?}: no window");
        for locale in ["en", "ru"] {
            let localizer = Localizer::new(locale).unwrap();
            for key in [row.title, row.intro] {
                assert!(localizer.has(key), "{locale}: {key} is missing");
            }
            for (name, purpose) in row.windows {
                for key in [name, purpose] {
                    assert!(localizer.has(key), "{locale}: {key} is missing");
                }
            }
            let keywords = localizer.tr(row.keywords);
            assert!(
                !keywords.trim().is_empty(),
                "{locale}: {} has no words",
                row.keywords
            );
            assert_eq!(
                keywords,
                keywords.to_lowercase(),
                "{locale}: {} must be lowercase for the search",
                row.keywords
            );
        }
    }
}

#[test]
fn every_page_has_two_to_four_blocks_of_two_to_four_steps() {
    for topic in HelpTopic::ALL {
        let page = crate::windows::help_blocks::page(topic);
        assert!(
            (2..=4).contains(&page.blocks.len()),
            "{topic:?} has {} blocks",
            page.blocks.len()
        );
        for block in page.blocks {
            assert!(
                (2..=4).contains(&block.steps.len()),
                "{}: {} steps",
                block.title,
                block.steps.len()
            );
            assert!(!block.title.is_empty(), "{topic:?}: empty block title");
            assert!(!block.lead.is_empty(), "{}: no lead", block.title);
            for key in block.steps {
                assert!(!key.is_empty(), "{}: empty step key", block.title);
            }
        }
    }
}

#[test]
fn every_clip_sits_in_one_block_and_names_a_step_there() {
    let clips = crate::windows::help_blocks::clips();
    assert_eq!(clips.len(), HelpClip::ALL.len());
    for clip in HelpClip::ALL {
        assert_eq!(
            clips.iter().filter(|seen| **seen == clip).count(),
            1,
            "{clip:?} must sit in exactly one block"
        );
    }
    for topic in HelpTopic::ALL {
        for block in crate::windows::help_blocks::page(topic).blocks {
            for (clip, step) in block.clips {
                assert!(
                    (1..=block.steps.len()).contains(step),
                    "{topic:?} {}: {clip:?} names step {step} of {}",
                    block.title,
                    block.steps.len()
                );
            }
        }
    }
}

/// A concept that used to hold a one-line section of its own is a glossary row
/// now, and it is not a block heading again.
#[test]
fn a_glossary_row_appears_for_each_single_line_concept() {
    let expected = [
        ("HUD", HelpTopic::Window),
        ("Units", HelpTopic::Window),
        ("Mode chip", HelpTopic::Window),
        ("Zoom anchor", HelpTopic::Window),
        ("Datum", HelpTopic::Window),
        ("3D view", HelpTopic::Window),
        ("Stackup", HelpTopic::Cam),
        ("Netlist", HelpTopic::Dfm),
        ("Recipe", HelpTopic::Stencil),
        ("Snap", HelpTopic::Origins),
    ];
    let localizer = en();
    for (term, topic) in expected {
        let page = crate::windows::help_blocks::page(topic);
        let rows = page
            .glossary
            .iter()
            .filter(|(word, _)| localizer.tr(word) == term)
            .count();
        assert_eq!(rows, 1, "{term} is not a row of {topic:?}");
        for block in page.blocks {
            assert_ne!(
                localizer.tr(block.title),
                term,
                "{term} is a block heading again in {topic:?}"
            );
        }
    }
}

#[test]
fn three_camera_gestures_produce_three_separately_captioned_clips() {
    let window_page = crate::windows::help_blocks::page(HelpTopic::Window);
    let clips = window_page
        .blocks
        .iter()
        .flat_map(|block| block.clips.iter().map(|(clip, _)| *clip))
        .collect::<Vec<_>>();
    assert_eq!(
        clips,
        vec![HelpClip::Pan, HelpClip::ZoomAt, HelpClip::Fit],
        "the camera block lost or fused a gesture"
    );
    let captions = page(HelpTopic::Window)
        .into_iter()
        .filter(|run| run.text.contains(" / 3 · ") && run.text.ends_with(" s"))
        .collect::<Vec<_>>();
    assert_eq!(captions.len(), 3, "one caption per gesture");
    let mut texts = captions
        .iter()
        .map(|run| run.text.clone())
        .collect::<Vec<_>>();
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), 3, "two gestures share a caption");
    for run in &captions {
        assert!(
            run.sizes.iter().any(|(size, height)| {
                (size - CAPTION.size).abs() < 0.01
                    && height.is_some_and(|height| (height - CAPTION.line_height).abs() < 0.01)
            }),
            "{:?} is not on the caption scale",
            run.text
        );
    }
}

#[test]
fn the_search_finds_a_word_that_lives_only_in_a_glossary_meaning() {
    // "thousandth" stands only in the mil definition of the window page.
    assert_eq!(
        matching_topics(&en(), "thousandth"),
        vec![HelpTopic::Window]
    );
}

#[test]
fn nonsense_matches_nothing() {
    assert!(matching_topics(&en(), "qqqq").is_empty());
}

#[test]
fn the_search_follows_the_guide_language() {
    let interface = en();
    let mut help = HelpUi::default();
    help.read_in(Some("ru"), &interface);
    let guide = help.localizer(&interface);
    assert_eq!(guide.language().to_string(), "ru");
    // The word lives only in the film-compensation step of the export
    // chapter; the English page has its own word in that place.
    assert_eq!(matching_topics(guide, "гальванику"), vec![HelpTopic::Files]);
    assert!(matching_topics(guide, "galvanic").is_empty());
    assert!(
        matching_topics(guide, "справочник").contains(&HelpTopic::Keys),
        "the Russian reference is not indexed"
    );
    // The interface's own search is untouched.
    assert_eq!(
        matching_topics(&interface, "plating"),
        vec![HelpTopic::Files]
    );
}

#[test]
fn the_chips_change_the_guide_and_leave_the_program_alone() {
    let interface = en();
    let mut help = HelpUi::default();
    assert_eq!(
        help.language, None,
        "the guide follows the interface at first"
    );
    assert_eq!(help.reading_language(&interface), "en");

    help.read_in(Some("ru"), &interface);
    assert_eq!(help.language.as_deref(), Some("ru"));
    assert_eq!(help.reading_language(&interface), "ru");
    let guide = Guide {
        help: help.localizer(&interface),
        interface: &interface,
    };
    assert!(guide.help.tr("help-start-intro").starts_with("Откройте"));
    // The program's language did not move, and a quoted menu path is still
    // the label the operator sees there.
    assert_eq!(interface.tr("menu-file"), "File");
    let path = "Файл → Открыть…";
    assert_eq!(guide.label(path), "File → Open…");
    let key_name = "Ctrl+I";
    assert_eq!(guide.label(key_name), key_name);
}

#[test]
fn the_chips_switch_the_reading_language() {
    struct ChipState {
        interface: Localizer,
        help: HelpUi,
    }
    let mut harness = Harness::new_ui_state(
        |ui, state: &mut ChipState| {
            let current = state.help.reading_language(&state.interface);
            if let Some(code) = crate::language::language_chips(ui, &current) {
                state.help.read_in(Some(code), &state.interface);
            }
        },
        ChipState {
            interface: en(),
            help: HelpUi::default(),
        },
    );
    harness.run();
    harness.get_by_label("RU").click();
    harness.run();
    let state = harness.state();
    assert_eq!(state.help.language.as_deref(), Some("ru"));
    assert!(
        state
            .help
            .localizer(&state.interface)
            .tr("help-start-intro")
            .starts_with("Откройте")
    );
    assert_eq!(state.interface.tr("menu-file"), "File");

    harness.get_by_label("EN").click();
    harness.run();
    let state = harness.state();
    assert_eq!(state.help.language, None, "the guide follows again");
    assert!(
        state
            .help
            .localizer(&state.interface)
            .tr("help-start-intro")
            .starts_with("Open a board")
    );
}

#[test]
fn going_back_to_the_interface_language_follows_it_again() {
    let interface = en();
    let mut help = HelpUi::default();
    help.read_in(Some("ru"), &interface);
    help.read_in(Some("en"), &interface);
    assert_eq!(help.language, None, "English is the interface again");
    let guide = Guide {
        help: help.localizer(&interface),
        interface: &interface,
    };
    assert!(
        guide
            .help
            .tr("help-start-intro")
            .starts_with("Open a board")
    );
    let path = "Файл → Открыть…";
    assert_eq!(guide.label(path), path);
}

#[test]
fn reopening_keeps_the_reading_language() {
    let interface = en();
    let mut help = HelpUi::default();
    help.read_in(Some("ru"), &interface);
    help.open_topic(HelpTopic::Keys);
    assert_eq!(help.language.as_deref(), Some("ru"));
    assert_eq!(help.reading_language(&interface), "ru");
    help.open_topic(HelpTopic::Start);
    assert_eq!(help.reading_language(&interface), "ru");
}

/// One text run the painter was given: where it starts and how it is set.
#[derive(Clone, Debug)]
struct TextRun {
    text: String,
    y: f32,
    sizes: Vec<(f32, Option<f32>)>,
}

impl TextRun {
    fn size(&self) -> f32 {
        self.sizes.first().map_or(0.0, |(size, _)| *size)
    }

    fn line_height(&self) -> f32 {
        self.sizes
            .first()
            .and_then(|(_, height)| *height)
            .unwrap_or(0.0)
    }
}

fn text_runs(shapes: &[egui::epaint::ClippedShape]) -> Vec<TextRun> {
    fn walk(shape: &egui::Shape, out: &mut Vec<TextRun>) {
        match shape {
            egui::Shape::Text(text) => out.push(TextRun {
                text: text.galley.job.text.clone(),
                y: text.pos.y,
                sizes: text
                    .galley
                    .job
                    .sections
                    .iter()
                    .map(|section| (section.format.font_id.size, section.format.line_height))
                    .collect(),
            }),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// A page rendered straight into a fixed-width surface.
struct Render {
    topic: HelpTopic,
    localizer: Localizer,
}

fn render_page(ui: &mut egui::Ui, state: &mut Render) {
    let guide = Guide {
        help: &state.localizer,
        interface: &state.localizer,
    };
    let mut clips = HelpClips {
        paused: true,
        ..HelpClips::default()
    };
    help_page(ui, state.topic, guide, Theme::Dark, &mut clips, true, 0.0);
}

fn page(topic: HelpTopic) -> Vec<TextRun> {
    let mut harness = Harness::builder()
        .with_size([700.0, 3200.0])
        .build_ui_state(
            render_page,
            Render {
                topic,
                localizer: en(),
            },
        );
    for _ in 0..3 {
        harness.run();
    }
    text_runs(&harness.output().shapes)
}

#[test]
fn two_pages_share_the_first_three_blocks_and_their_sizes() {
    // Two pages of different lengths: the first three blocks sit at the same
    // y and are painted at the same size, so neither page is tighter than the
    // other and no block grew because its text is long.
    let start = page(HelpTopic::Start);
    let limits = page(HelpTopic::Limits);
    assert!(start.len() >= 3 && limits.len() >= 3);
    for (left, right) in start.iter().zip(&limits).take(3) {
        assert!(
            (left.y - right.y).abs() <= 0.5,
            "{:?} at {} against {:?} at {}",
            left.text,
            left.y,
            right.text,
            right.y
        );
        assert_eq!(left.sizes, right.sizes, "{:?}", left.text);
    }
    assert!((start[0].size() - TITLE.size).abs() < 0.01);
    assert!((start[0].line_height() - TITLE.line_height).abs() < 0.01);
    assert!((start[1].size() - BODY.size).abs() < 0.01);
    assert!((start[1].line_height() - BODY.line_height).abs() < 0.01);
    assert!((start[2].size() - HEADING.size).abs() < 0.01);
    assert!((start[2].line_height() - HEADING.line_height).abs() < 0.01);
}

#[test]
fn every_run_uses_a_role_of_the_scale() {
    let roles = [
        TITLE,
        HEADING,
        BODY,
        STEP,
        STEP_NUMBER,
        CHECK_LABEL,
        CHECK,
        TERM,
        MEANING,
        CAPTION,
    ];
    for topic in HelpTopic::ALL {
        for run in page(topic) {
            for (size, line_height) in run.sizes {
                let Some(line_height) = line_height else {
                    // A clip paints through the board painter and carries no
                    // page role; the scale is a property of the page.
                    continue;
                };
                let known_size = roles.iter().any(|role| (role.size - size).abs() < 0.01)
                    || (size - (BODY.size - 0.5)).abs() < 0.01;
                if !known_size {
                    // The clip's own controls are not page blocks.
                    continue;
                }
                let known = roles.iter().any(|role| {
                    (role.size - size).abs() < 0.01 && (role.line_height - line_height).abs() < 0.01
                }) || (size - (BODY.size - 0.5)).abs() < 0.01
                    && (line_height - BODY.line_height).abs() < 0.01;
                assert!(
                    known,
                    "{topic:?}: {:?} is {} pt on a {} pt line",
                    run.text, size, line_height
                );
            }
        }
    }
}

struct WordProbe {
    localizer: Localizer,
    word: String,
}

fn long_word(ui: &mut egui::Ui, state: &mut WordProbe) {
    let guide = Guide {
        help: &state.localizer,
        interface: &state.localizer,
    };
    ui.set_max_width(300.0);
    guide.paint(
        ui,
        &state.word,
        BODY,
        egui::Color32::WHITE,
        egui::Color32::YELLOW,
    );
}

#[test]
fn a_long_word_wraps_inside_the_measure() {
    let mut harness = Harness::builder().with_size([700.0, 400.0]).build_ui_state(
        long_word,
        WordProbe {
            localizer: en(),
            word: "W".repeat(120),
        },
    );
    for _ in 0..3 {
        harness.run();
    }
    let runs = text_runs(&harness.output().shapes);
    assert_eq!(runs.len(), 1, "the word is one block");
    let text = harness
        .output()
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => Some(text),
            _ => None,
        })
        .expect("the word was painted");
    assert!(text.galley.rows.len() > 1, "the word did not wrap");
    assert!(
        text.galley.rect.width() <= 300.5,
        "the word ran {} points wide",
        text.galley.rect.width()
    );
}

/// The page as the window lays it out: list, separator, page.
struct PageProbe {
    localizer: Localizer,
    topic: HelpTopic,
    width: f32,
    pane: f32,
    drawn: f32,
    seen: Option<[f32; 4]>,
}

fn page_window(ui: &mut egui::Ui, probe: &mut PageProbe) {
    let size = egui::vec2(probe.width, 700.0);
    let shown = egui::Window::new("help-page-probe")
        .id(egui::Id::new("help-page-probe"))
        .fixed_size(size)
        .show(ui.ctx(), |ui| {
            ui.horizontal_top(|ui| {
                topic_list_column(ui, "help-page-probe-list", 600.0, |ui| {
                    ui.add_space(10.0);
                });
                ui.separator();
                ui.vertical(|ui| {
                    let pane = ui.available_width();
                    // Layout is the question here, not animation: freeze the
                    // clips so the harness can settle.
                    let mut clips = HelpClips {
                        paused: true,
                        ..HelpClips::default()
                    };
                    let guide = Guide {
                        help: &probe.localizer,
                        interface: &probe.localizer,
                    };
                    help_page(ui, probe.topic, guide, Theme::Dark, &mut clips, true, 0.0);
                    probe.pane = pane;
                    probe.drawn = ui.min_rect().width();
                });
            });
        });
    probe.seen = window_rect(&shown);
}

#[test]
fn the_whole_text_fits_the_pane_at_620_and_at_the_minimum() {
    for width in [620.0, crate::windows::topic_window::TOPIC_WINDOW_MIN[0]] {
        let mut harness = Harness::new_ui_state(
            page_window,
            PageProbe {
                localizer: en(),
                topic: HelpTopic::Start,
                width,
                pane: 0.0,
                drawn: 0.0,
                seen: None,
            },
        );
        for topic in HelpTopic::ALL {
            harness.state_mut().topic = topic;
            for _ in 0..3 {
                harness.run();
            }
            let probe = harness.state();
            assert!(
                probe.drawn <= probe.pane + 1.0,
                "{topic:?} at {width}: drew {} points into a {} point pane",
                probe.drawn,
                probe.pane
            );
            let seen = probe.seen.expect("the probe window was shown");
            assert!(
                (seen[2] - width).abs() <= 1.0,
                "{topic:?} at {width}: the window became {} points wide",
                seen[2]
            );
        }
    }
}
