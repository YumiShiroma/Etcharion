use super::*;

#[test]
fn the_bridge_tool_sits_after_place_tab_with_its_own_name_icon_and_hint() {
    let action = RibbonAction::Tool(Tool::Bridge);
    assert!(catalogue().contains(&action));
    assert!(action.applies(Mode::Panelize));
    assert_eq!(action.key(), "bridge");
    assert_eq!(action.label_key(), "action-bridge");
    assert_eq!(action.icon(), Icon::Connect);
    assert_ne!(
        action.icon(),
        RibbonAction::Tool(Tool::PlaceTab).icon(),
        "Bridge draws its own glyph, not the tab's stamp"
    );
    let panel = actions(&default_order(Mode::Panelize));
    let place = panel
        .iter()
        .position(|entry| *entry == RibbonAction::Tool(Tool::PlaceTab))
        .expect("Place tab is in the Panel factory");
    assert_eq!(
        panel[place + 1],
        action,
        "Bridge follows Place tab in the Panel row"
    );
    for locale in ["en", "ru"] {
        let localizer = Localizer::new(locale).expect("the test locale loads");
        for key in [
            action.label_key(),
            "tool-hint-bridge",
            "bridge-armed",
            "bridge-length",
            "bridge-not-a-cut-path",
            "panel-bridges",
        ] {
            assert!(localizer.has(key), "{locale} is missing {key}");
        }
    }
}
