//! The ring layer is a profile of its own, and only when the mode is on.

use super::*;
use etcharion_ops::{FrameAttachment, InnerRails, PanelSpec, panelize};

/// The 2 × 2 ring spec: gap 4, rail 4, an inner rail 4 both ways.
fn ring_spec() -> PanelSpec {
    PanelSpec {
        columns: 2,
        rows: 2,
        gap_mm: 4.0,
        rail_mm: 4.0,
        inner_rails: InnerRails::Cross,
        inner_rail_mm: 4.0,
        attachment: FrameAttachment::Tabs,
        tabs_per_edge: 1,
        tab_holes: 5,
        mouse_bite_mm: 0.5,
        fiducial_mm: 0.0,
        ..PanelSpec::default()
    }
}

#[test]
fn the_ring_is_its_own_profile_file() {
    let dir = tempfile::tempdir().unwrap();
    let (panel, summary) = panelize(&pad_with_hole(), &ring_spec()).unwrap();
    assert_eq!(summary.rings, 4);
    let written = crate::cli::export::write_layers(&panel, dir.path(), "etcharion").unwrap();
    assert_eq!(written, panel.layers.len());
    let ring = dir.path().join("Panel_Ring.gbr");
    assert!(ring.exists(), "the ring is a profile of its own");
    let bytes = std::fs::read(&ring).unwrap();
    let parsed = etcharion_gerber::parse("Panel_Ring.gbr", &bytes).expect("a valid Gerber");
    // Four grown contours, each a long polyline: a bare rectangle would be a
    // handful of points, so the count also proves the corners were sampled.
    assert!(
        parsed.layer.objects.len() >= 100,
        "the ring lost its contours: {} objects",
        parsed.layer.objects.len()
    );
    let bounds = parsed.layer.bounds().expect("the ring has bounds");
    // The four grown contours span the array: 2 × 20 + 4 + 4 + 2 × 6 = 60
    // across and 2 × 10 + 4 + 4 + 2 × 6 = 40 high, the ring inset by 6 and the
    // far side left with the 4 mm rail.
    assert_eq!(bounds.min().x, etcharion_model::Nm::new(4_000_000));
    assert_eq!(bounds.max().x, etcharion_model::Nm::new(56_000_000));
    assert_eq!(bounds.min().y, etcharion_model::Nm::new(4_000_000));
    assert_eq!(bounds.max().y, etcharion_model::Nm::new(36_000_000));
}

#[test]
fn a_panel_without_the_mode_writes_no_ring() {
    let dir = tempfile::tempdir().unwrap();
    let spec = PanelSpec {
        inner_rails: InnerRails::None,
        ..ring_spec()
    };
    let (panel, summary) = panelize(&pad_with_hole(), &spec).unwrap();
    assert_eq!(summary.rings, 0);
    crate::cli::export::write_layers(&panel, dir.path(), "etcharion").unwrap();
    assert!(!dir.path().join("Panel_Ring.gbr").exists());
}
