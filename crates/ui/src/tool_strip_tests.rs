//! Tests for the tool-options strip: what it shows and how wide it asks to be.

use super::*;
use etcharion_model::{ApertureShape, Deg, Nm};

#[test]
fn the_strip_appears_only_for_the_armed_tool() {
    assert_eq!(strip_for(false, None, None, false), None);
    assert_eq!(strip_for(true, None, None, false), Some(StripTool::Trace));
    assert_eq!(strip_for(false, None, None, true), Some(StripTool::Flash));
    assert_eq!(
        strip_for(false, Some(PolygonMode::Contour), None, false),
        Some(StripTool::Polygon(PolygonMode::Contour))
    );
    for kind in [RoundKind::Circle, RoundKind::Ellipse, RoundKind::Arc] {
        assert_eq!(
            strip_for(false, None, Some(kind), false),
            Some(StripTool::from_round(kind))
        );
    }
}

#[test]
fn an_unarmed_tool_leaves_the_band_unallocated() {
    // Measure and Trim arm no drawing tool, so they reach `strip_for` as the
    // same all-false state and the band keeps the canvas height.
    let layout = Layout::default();
    let strip = strip_for(false, None, None, false);
    assert_eq!(strip, None, "an unarmed tool built a strip");
    assert_eq!(
        layout.strip_band(strip.is_some()),
        0.0,
        "an unarmed tool reserved the band"
    );

    // Every drawing tool does ask for it, so the zero above is a decision.
    for strip in [
        strip_for(true, None, None, false),
        strip_for(false, Some(PolygonMode::Basic), None, false),
        strip_for(false, None, Some(RoundKind::Circle), false),
        strip_for(false, None, None, true),
    ] {
        assert!(strip.is_some(), "an armed drawing tool built no strip");
        assert_eq!(
            layout.strip_band(strip.is_some()),
            layout.strip_h + crate::layout::CHROME_GAP,
            "an armed tool left the band unallocated"
        );
    }
}

#[test]
fn the_polygon_flow_shares_one_width_and_aperture() {
    let basic = StripTool::Polygon(PolygonMode::Basic);
    let contour = StripTool::Polygon(PolygonMode::Contour);
    assert_eq!(basic.key(), contour.key());
    assert_ne!(basic, contour);
}

#[test]
fn a_chosen_aperture_sets_the_width_and_the_shape() {
    let round = Aperture {
        code: 12,
        shape: ApertureShape::Circle {
            diameter: Nm::new(500_000),
        },
    };
    let choice = ApertureChoice::of(&round);
    assert_eq!(choice.code, 12);
    assert_eq!(choice.shape, DrawShape::Round);
    assert!((choice.line_width_mm - 0.5).abs() < 1e-6);

    let plate = Aperture {
        code: 13,
        shape: ApertureShape::Rectangle {
            width: Nm::new(1_600_000),
            height: Nm::new(800_000),
            rotation: Deg::ZERO,
            corner: etcharion_model::CornerStyle::Square,
            mirror: etcharion_model::Mirror::default(),
            corner_size: Nm::ZERO,
        },
    };
    let choice = ApertureChoice::of(&plate);
    assert_eq!(choice.shape, DrawShape::Rectangular);
    assert_eq!(
        plate.shape.stroke_width(),
        Nm::ZERO,
        "a rectangle has no width"
    );
    assert!(
        (choice.line_width_mm - 0.8).abs() < 1e-5,
        "falls back to its shorter side"
    );
}

#[test]
fn an_aperture_without_a_size_is_not_offered() {
    let mut layer = Layer::default();
    layer.apertures.insert(
        10,
        Aperture {
            code: 10,
            shape: ApertureShape::Unsupported,
        },
    );
    assert!(aperture_choices(&layer).is_empty());
}

#[test]
fn the_picker_prints_one_size_for_a_round_aperture() {
    let choice = ApertureChoice::of(&Aperture {
        code: 10,
        shape: ApertureShape::Circle {
            diameter: Nm::new(500_000),
        },
    });
    assert_eq!(choice.size_text(false), "D10 · 0.50 mm");
}

#[test]
fn the_flash_draft_builds_each_offered_shape() {
    let circle = FlashDraft {
        shape: FlashShape::Circle,
        width_mm: 1.5,
        height_mm: 0.8,
        rotation_deg: 45.0,
    };
    assert!(matches!(
        circle.aperture_shape(),
        ApertureShape::Circle { diameter } if diameter == Nm::new(1_500_000)
    ));
    let plate = FlashDraft {
        shape: FlashShape::Rectangle,
        width_mm: 1.6,
        height_mm: 0.8,
        rotation_deg: 30.0,
    };
    assert!(matches!(
        plate.aperture_shape(),
        ApertureShape::Rectangle { width, height, rotation, .. }
            if width == Nm::new(1_600_000)
                && height == Nm::new(800_000)
                && rotation == Deg::new(30.0)
    ));
    let stadium = FlashDraft {
        shape: FlashShape::Obround,
        rotation_deg: 45.0,
        ..circle
    };
    assert!(matches!(
        stadium.aperture_shape(),
        ApertureShape::Obround { width, rotation, .. }
            if width == Nm::new(1_500_000) && rotation == Deg::new(45.0)
    ));
    let polygon = FlashDraft {
        shape: FlashShape::Polygon,
        rotation_deg: -15.0,
        ..circle
    };
    assert!(matches!(
        polygon.aperture_shape(),
        ApertureShape::Polygon { vertices: 8, rotation, .. }
            if rotation == Deg::new(-15.0)
    ));
}

#[test]
fn a_zero_draft_size_is_made_usable_before_it_reaches_the_layer() {
    let draft = FlashDraft {
        width_mm: 0.0,
        height_mm: f32::NAN,
        ..FlashDraft::default()
    };
    assert_eq!(draft.aperture_shape().stroke_width(), Nm::new(50_000));
    let rotated = FlashDraft {
        shape: FlashShape::Rectangle,
        rotation_deg: f32::NAN,
        ..FlashDraft::default()
    };
    assert!(matches!(
        rotated.aperture_shape(),
        ApertureShape::Rectangle { rotation, .. } if rotation == Deg::ZERO
    ));
}

#[test]
fn every_strip_tool_asks_for_the_items_it_draws() {
    let trace = needed_width(StripTool::Trace);
    let polygon = needed_width(StripTool::Polygon(PolygonMode::Basic));
    let circle = needed_width(StripTool::Circle);
    let ellipse = needed_width(StripTool::Ellipse);
    let arc = needed_width(StripTool::Arc);
    let flash = needed_width(StripTool::Flash);

    assert!(trace >= picker_width() + width_field_width());
    assert!(polygon >= trace + polygon_row_width());
    assert!(arc >= picker_width() + width_field_width() + text_width(18, CHIP_SIZE));
    assert!(flash >= flash_row_width());
    assert_eq!(circle, trace, "a round tool shows the same row as a trace");

    assert!(flash > polygon, "the flash row carries the shape chips");
    assert!(flash > trace, "the flash row is the widest tool");
    assert!(polygon > trace);
    assert!(arc > trace);
    assert!(ellipse > trace);
    assert!(trace > 0.0);
}

#[test]
fn the_strip_rect_centres_its_content_width() {
    let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 900.0));
    let margin = crate::layout::CHROME_MARGIN;
    let width = needed_width(StripTool::Flash)
        .max(360.0)
        .min(screen.width() - margin * 2.0);
    let (x, drawn) = crate::layout::strip_span(screen, width, margin);
    assert_eq!(drawn, width);
    assert_eq!(x, screen.center().x - width * 0.5);
    assert_eq!(x + drawn - screen.center().x, drawn * 0.5);
}

#[test]
fn a_screen_narrower_than_the_content_keeps_the_clamped_width_and_a_bar() {
    let screen = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(520.0, 400.0));
    let margin = crate::layout::CHROME_MARGIN;
    let content = needed_width(StripTool::Flash);
    let width = content
        .max(360.0)
        .min((screen.width() - margin * 2.0).max(1.0));
    let (x, drawn) = crate::layout::strip_span(screen, width, margin);
    assert_eq!(drawn, screen.width() - margin * 2.0);
    assert_eq!(x, screen.min.x + margin);
    assert_eq!(x + drawn, screen.max.x - margin);
    assert!(
        content > drawn,
        "a screen this narrow leaves the hidden bar as the fallback"
    );
}

#[test]
fn an_old_flash_draft_opens_unrotated() {
    let draft: FlashDraft =
        serde_json::from_str(r#"{"shape":"rectangle","width_mm":1.6,"height_mm":0.8}"#).unwrap();
    assert_eq!(draft.rotation_deg, 0.0);
}
