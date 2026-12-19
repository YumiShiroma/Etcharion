//! Style C layout checks: the three-column rule and the outline's clicks.

use super::*;
use crate::windows::help_type::{BODY, MEASURE};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn en() -> Localizer {
    crate::test_support::english()
}

#[test]
fn every_walkthrough_topic_has_a_clip() {
    for topic in &HelpTopic::ALL[..=HelpTopic::Trouble as usize] {
        let count: usize = crate::windows::help_blocks::page(*topic)
            .blocks
            .iter()
            .map(|block| block.clips.len())
            .sum();
        assert!(count > 0, "{topic:?} is a walkthrough topic with no video");
    }
}

#[test]
fn the_help_window_has_its_own_three_column_rule() {
    use crate::windows::help_view::{
        HELP_OUTLINE_WIDTH, HELP_SIDEBAR_WIDTH, HELP_WINDOW_MAX, HELP_WINDOW_MIN, HELP_WINDOW_SIZE,
    };
    assert_eq!(HELP_WINDOW_SIZE, [1000.0, 780.0]);
    assert_eq!(HELP_WINDOW_MIN, [780.0, 520.0]);
    assert_eq!(HELP_WINDOW_MAX, [1240.0, 900.0]);
    assert_eq!(HELP_SIDEBAR_WIDTH, 220.0);
    assert_eq!(HELP_OUTLINE_WIDTH, 200.0);
    assert!((MEASURE - 532.0).abs() < 0.01);
    assert_eq!(help_remembered([10.0, 20.0, 860.0, 700.0]), None);
    assert_eq!(help_remembered([10.0, 20.0, 860.0, 520.0]), None);
    assert_eq!(
        help_remembered([40.0, 60.0, 900.0, 720.0]),
        Some([40.0, 60.0, 900.0, 720.0])
    );
}

#[test]
fn the_help_window_opens_below_the_ribbon() {
    use crate::windows::help_view::{HELP_WINDOW, help_work_area};
    for (width, height) in [(1280.0, 744.0), (1920.0, 1080.0)] {
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, height));
        let ribbon_bottom = 150.0;
        let work = help_work_area(screen, ribbon_bottom);
        let rect = HELP_WINDOW.open_rect(None, work);
        assert!(rect.min.y >= ribbon_bottom, "{width}x{height}: {rect:?}");
        assert!(rect.max.y <= screen.max.y - 12.0 + 0.01, "{rect:?}");
        let remembered = HELP_WINDOW.open_rect(Some([0.0, 0.0, 1000.0, 780.0]), work);
        assert!(remembered.min.y >= ribbon_bottom, "{remembered:?}");
    }
}

#[test]
fn clicking_an_outline_row_reports_its_block() {
    let block_title = crate::windows::help_blocks::page(HelpTopic::Start).blocks[1].title;
    let localizer = en();
    let label = localizer.tr(block_title).to_owned();
    struct OutlineState {
        localizer: Localizer,
        clicked: Option<usize>,
    }
    let mut harness = Harness::new_ui_state(
        |ui, state: &mut OutlineState| {
            if let Some(index) =
                help_outline(ui, HelpTopic::Start, 0, &state.localizer, Theme::Dark)
            {
                state.clicked = Some(index);
            }
        },
        OutlineState {
            localizer,
            clicked: None,
        },
    );
    harness.run();
    harness.get_by_label(&label).click();
    harness.run();
    assert_eq!(harness.state().clicked, Some(1));
}

#[test]
fn every_clip_has_its_own_step() {
    for topic in HelpTopic::ALL {
        for block in crate::windows::help_blocks::page(topic).blocks {
            let mut steps = block
                .clips
                .iter()
                .map(|(_, step)| *step)
                .collect::<Vec<_>>();
            let total = steps.len();
            steps.sort_unstable();
            steps.dedup();
            assert_eq!(
                steps.len(),
                total,
                "{topic:?} {}: two clips share one step",
                block.title
            );
        }
    }
}

#[test]
fn every_clip_follows_the_step_it_explains() {
    struct OrderProbe;
    fn render(ui: &mut egui::Ui, _: &mut OrderProbe) {
        let localizer = en();
        let guide = Guide {
            help: &localizer,
            interface: &localizer,
        };
        let mut clips = HelpClips::default();
        for clip in HelpClip::ALL {
            clips.set_paused(clip, true);
        }
        help_page(
            ui,
            HelpTopic::Window,
            guide,
            Theme::Dark,
            &mut clips,
            true,
            0.0,
        );
    }
    let mut harness = Harness::builder()
        .with_size([700.0, 3200.0])
        .build_ui_state(render, OrderProbe);
    for _ in 0..3 {
        harness.run();
    }
    let mut runs = Vec::new();
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, f32)>) {
        match shape {
            egui::Shape::Text(text) => out.push((text.galley.job.text.clone(), text.pos.y)),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, out);
                }
            }
            _ => {}
        }
    }
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, &mut runs);
    }
    let y = |needle: &str| {
        runs.iter()
            .find(|(text, _)| text.contains(needle))
            .unwrap_or_else(|| panic!("no run contains {needle:?}"))
            .1
    };
    let order = [
        y("Pan with the middle button"),
        y("The wheel pans the view vertically"),
        y("wheel pans the board"),
        y("zooms at the zoom anchor"),
        y("Ctrl+wheel zooms at the cursor"),
        y("to fit the board into the free area"),
        y("fits the board"),
    ];
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "camera clips must sit under their own steps: {order:?}"
    );
}

#[test]
fn inline_code_chips_stay_inside_their_line_box() {
    struct ChipProbe;
    fn render(ui: &mut egui::Ui, _: &mut ChipProbe) {
        let guide = Guide {
            help: &en(),
            interface: &en(),
        };
        guide.paint_code(
            ui,
            "The `Selection filter` panel reads `filter active` while a gate is closed.",
            BODY,
            Theme::Dark.text(),
            Theme::Dark.accent_strong(),
            Theme::Dark.accent_soft(),
        );
    }
    let mut harness = Harness::builder()
        .with_size([360.0, 160.0])
        .build_ui_state(render, ChipProbe);
    for _ in 0..3 {
        harness.run();
    }
    let color = Theme::Dark.accent_soft();
    let mut chips = Vec::new();
    let mut text_rects = Vec::new();
    fn walk(
        shape: &egui::Shape,
        color: egui::Color32,
        chips: &mut Vec<egui::Rect>,
        text_rects: &mut Vec<egui::Rect>,
    ) {
        match shape {
            egui::Shape::Rect(rect) if rect.fill == color => chips.push(rect.rect),
            egui::Shape::Text(text) => {
                text_rects.push(text.galley.rect.translate(text.pos.to_vec2()));
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, color, chips, text_rects);
                }
            }
            _ => {}
        }
    }
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, color, &mut chips, &mut text_rects);
    }
    assert!(!chips.is_empty(), "the inline labels painted no chips");
    assert_eq!(text_rects.len(), 1);
    let text = text_rects[0];
    for chip in chips {
        assert!(
            chip.height() <= BODY.line_height - 1.0,
            "a chip is {} points tall in a {} point line",
            chip.height(),
            BODY.line_height
        );
        assert!(chip.top() >= text.top(), "chip above its text block");
        assert!(chip.bottom() <= text.bottom(), "chip below its text block");
    }
}
