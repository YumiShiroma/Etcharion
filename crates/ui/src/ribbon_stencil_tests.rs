//! The stencil aperture: its own tool, its factory row and the old key.

use super::*;

/// The commands of a list, separators left out.
fn actions(entries: &[RibbonEntry]) -> Vec<RibbonAction> {
    entries.iter().filter_map(|entry| entry.action()).collect()
}

#[test]
fn the_stencil_aperture_is_its_own_catalogued_tool() {
    let action = RibbonAction::Tool(Tool::StencilAperture);
    assert!(catalogue().contains(&action), "the tool is catalogued");
    assert_eq!(action.key(), "stencil_aperture");
    assert_eq!(action.label_key(), "action-new-stencil-aperture");
    assert_ne!(
        action.key(),
        RibbonAction::Tool(Tool::NewAperture).key(),
        "the editor and the stencil collection keep separate keys"
    );
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).expect("the test locale loads");
        assert!(localizer.has(action.label_key()), "{locale} names it");
        assert!(
            localizer.has("tool-hint-stencil-aperture"),
            "{locale} explains what it collects"
        );
    }
}

#[test]
fn the_stencil_factory_carries_the_collection_not_the_editor() {
    let stencil = actions(&default_order(Mode::Stencil));
    assert!(
        stencil.contains(&RibbonAction::Tool(Tool::StencilAperture)),
        "the Stencil ribbon arms the pad collection"
    );
    assert!(
        !stencil.contains(&RibbonAction::Tool(Tool::NewAperture)),
        "the editor took the old row and is no longer the factory entry"
    );
}

#[test]
fn a_stored_new_aperture_key_still_loads_the_editor() {
    assert_eq!(
        RibbonAction::from_key("new_aperture"),
        Some(RibbonAction::Tool(Tool::NewAperture)),
        "an old layout opens the editor, which is what NewAperture is now"
    );
    assert_eq!(
        RibbonAction::from_key("stencil_aperture"),
        Some(RibbonAction::Tool(Tool::StencilAperture)),
        "the new key reads back"
    );
}
