//! The edit command's arguments and the object it edits.

use super::*;

/// What the edit command was asked for.
pub(super) struct EditArgs {
    pub(super) x: Option<f64>,
    pub(super) y: Option<f64>,
    pub(super) rotate_deg: f64,
    pub(super) nudge_mm: f64,
    pub(super) width_mm: Option<f64>,
    pub(super) output: Option<PathBuf>,
    pub(super) path: PathBuf,
}

pub(super) fn parse_edit_args(args: &[String]) -> Result<EditArgs, i32> {
    let mut x: Option<f64> = None;
    let mut y: Option<f64> = None;
    let mut rotate_deg = 0.0f64;
    let mut nudge_mm = 0.0f64;
    let mut width_mm: Option<f64> = None;
    let mut output: Option<PathBuf> = None;
    let mut path: Option<PathBuf> = None;
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--x" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--x expects millimetres");
                    return Err(2);
                };
                x = Some(value);
                index += 2;
            }
            "--y" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--y expects millimetres");
                    return Err(2);
                };
                y = Some(value);
                index += 2;
            }
            "--rotate" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--rotate expects degrees");
                    return Err(2);
                };
                rotate_deg = value;
                index += 2;
            }
            "--nudge" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--nudge expects millimetres");
                    return Err(2);
                };
                nudge_mm = value;
                index += 2;
            }
            "--width" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--width expects millimetres");
                    return Err(2);
                };
                width_mm = Some(value);
                index += 2;
            }
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a value");
                    return Err(2);
                };
                output = Some(PathBuf::from(value));
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return Err(2);
            }
            other => {
                path = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }

    let Some(path) = path else {
        eprintln!("edit needs a file or directory");
        return Err(2);
    };
    Ok(EditArgs {
        x,
        y,
        rotate_deg,
        nudge_mm,
        width_mm,
        output,
        path,
    })
}

/// The object to edit: the pick, or the first flash when the pick misses.
///
/// Headless runs need a deterministic target when the caller has no idea where
/// the copper is; the first flash is as good as any.
pub(super) fn edit_target(
    index: &etcharion_render::PickIndex,
    board: &etcharion_model::Board,
    point: etcharion_model::Point,
    visible: &[bool],
) -> Option<etcharion_render::Hit> {
    if let Some(hit) = index.pick(board, point, 50_000, visible) {
        return Some(hit);
    }
    let bounds = board
        .bounds()
        .unwrap_or_else(|| etcharion_model::BBox::from_point(etcharion_model::Point::ORIGIN));
    let fallback = index.query(
        board,
        bounds.min(),
        bounds.max(),
        visible,
        Some(etcharion_model::ObjectKind::Flash),
        1,
    );
    let hit = fallback.first().copied();
    if let Some(hit) = hit {
        println!(
            "no object at {:.3}, {:.3} mm; using the first flash",
            point.x.to_mm(),
            point.y.to_mm()
        );
        return Some(hit);
    }
    eprintln!(
        "edit: nothing at {:.3}, {:.3} mm",
        point.x.to_mm(),
        point.y.to_mm()
    );
    None
}

/// Runs the requested edits as one history step each.
///
/// A headless run is a CAM job, so it turns around the same Space origin the
/// window's CAM path uses. The object's bounding-box centre is not the datum:
/// a board imported far from `(0, 0)` would land somewhere else in the window.
pub(super) fn apply_edits(
    board: &mut etcharion_model::Board,
    history: &mut etcharion_ops::History,
    hit: &etcharion_render::Hit,
    args: &EditArgs,
) -> Result<(), &'static str> {
    let pivot = board.origins.space();
    if args.rotate_deg != 0.0
        && etcharion_ops::rotate(
            board,
            history,
            hit.layer,
            &[hit.object],
            pivot,
            args.rotate_deg,
        )
        .is_err()
    {
        return Err("rotate failed");
    }
    if args.nudge_mm != 0.0
        && etcharion_ops::translate(
            board,
            history,
            hit.layer,
            &[hit.object],
            etcharion_model::Nm::new((args.nudge_mm * 1_000_000.0) as i64),
            etcharion_model::Nm::ZERO,
        )
        .is_err()
    {
        return Err("move failed");
    }
    if let Some(width) = args.width_mm
        && etcharion_ops::set_width(
            board,
            history,
            hit.layer,
            &[hit.object],
            etcharion_model::Nm::new((width * 1_000_000.0) as i64),
        )
        .is_err()
    {
        return Err("width change failed");
    }
    Ok(())
}

/// The edited point count, then one undo and one redo as a history check.
pub(super) fn report_history(
    board: &mut etcharion_model::Board,
    history: &mut etcharion_ops::History,
    hit: &etcharion_render::Hit,
    before: &[etcharion_model::Point],
) {
    let after = board.layers[hit.layer]
        .object_points(&board.layers[hit.layer].objects[hit.object])
        .to_vec();
    println!(
        "edited: {} points before, {} after",
        before.len(),
        after.len()
    );

    let undone = history.undo(board).is_some();
    let restored = board.layers[hit.layer]
        .object_points(&board.layers[hit.layer].objects[hit.object])
        .to_vec();
    let redo_ok = history.redo(board).is_some();
    println!(
        "history: undo={undone} restores={} redo={redo_ok} depth={}",
        restored == before,
        history.depth()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use etcharion_model::{Layer, LayerKind, LayerSide, ObjectKind, OriginKind, Point};

    fn point(x: i64, y: i64) -> Point {
        Point::new(Nm::new(x), Nm::new(y))
    }

    #[test]
    fn a_rotate_turns_around_the_space_origin_not_the_object_centre() {
        let mut board = etcharion_model::Board::new();
        let mut layer = Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top);
        // The trace's bounding-box centre is (25, 10) mm, the Space origin is
        // (10, 10) mm: a quarter turn tells the two apart.
        layer.add_object(
            ObjectKind::Trace,
            0,
            Nm::new(100_000),
            &[point(20_000_000, 10_000_000), point(30_000_000, 10_000_000)],
            &[],
        );
        board.push(layer);
        board
            .origins
            .set(OriginKind::Space, Some(point(10_000_000, 10_000_000)));
        let mut history = etcharion_ops::History::new(4);
        let args = EditArgs {
            x: None,
            y: None,
            rotate_deg: 90.0,
            nudge_mm: 0.0,
            width_mm: None,
            output: None,
            path: PathBuf::new(),
        };
        let hit = etcharion_render::Hit {
            layer: 0,
            object: 0,
        };

        apply_edits(&mut board, &mut history, &hit, &args).expect("the rotate applies");

        let points = board.layers[0].object_points(&board.layers[0].objects[0]);
        assert_eq!(
            points,
            [point(10_000_000, 20_000_000), point(10_000_000, 30_000_000)],
            "a turn around the bbox centre would land at (25, 15) and (25, 5)"
        );
    }
}
