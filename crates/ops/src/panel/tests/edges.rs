use super::*;

#[test]
fn rails_on_the_ends_leave_the_field_edges_to_the_boards() {
    let spec = PanelSpec {
        rails: RailSides::TopBottom,
        ..PanelSpec::default()
    };
    let (panel, summary) = panelize(&round_board(), &spec).unwrap();
    let outline = layer(&panel, "Panel_Outline").expect("the rail outline");
    assert_eq!(
        outline.objects.len(),
        2,
        "one U per rail, not a frame around the field"
    );
    let inner = layer(&panel, "Panel_Inner_Border").expect("the rail inner edge");
    assert_eq!(
        inner.objects.len(),
        4,
        "two cells against each rail, one side each"
    );
    assert_eq!(summary.boxed, summary.instances);
    let width = summary.width_nm;
    for object in &inner.objects {
        let points = inner.object_points(object);
        let framed = |x: i64| points.iter().all(|point| point.x.get() == x);
        assert!(
            !framed(0) && !framed(width),
            "a box side still frames the field"
        );
    }
}
