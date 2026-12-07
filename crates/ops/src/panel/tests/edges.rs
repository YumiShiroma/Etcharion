use super::*;

#[test]
fn rails_on_the_ends_leave_the_field_edges_to_the_boards() {
    let spec = PanelSpec {
        rails: RailSides::TopBottom,
        ..PanelSpec::default()
    };
    let (panel, _summary) = panelize(&round_board(), &spec).unwrap();
    let outline = layer(&panel, "Panel_Outline").expect("the rail outline");
    assert_eq!(
        outline.objects.len(),
        2,
        "one U per rail, not a frame around the field"
    );
}
