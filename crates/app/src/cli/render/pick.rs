//! The pick command's arguments and the hit it prints.

use super::*;

/// What the pick command was asked for.
pub(super) struct PickArgs {
    pub(super) x: Option<f64>,
    pub(super) y: Option<f64>,
    pub(super) tolerance_mm: f64,
    pub(super) path: PathBuf,
}

pub(super) fn parse_pick_args(args: &[String]) -> Result<PickArgs, i32> {
    let mut x: Option<f64> = None;
    let mut y: Option<f64> = None;
    let mut tolerance_mm = 0.05f64;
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
            "--tolerance" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--tolerance expects millimetres");
                    return Err(2);
                };
                tolerance_mm = value;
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
        eprintln!("pick needs a file or directory");
        return Err(2);
    };
    Ok(PickArgs {
        x,
        y,
        tolerance_mm,
        path,
    })
}

/// The point the command probes: the flags, or the board centre.
pub(super) fn pick_point(
    board: &etcharion_model::Board,
    x: Option<f64>,
    y: Option<f64>,
) -> etcharion_model::Point {
    let bounds = board
        .bounds()
        .unwrap_or_else(|| etcharion_model::BBox::from_point(etcharion_model::Point::ORIGIN));
    let centre = [bounds.centre().x.get(), bounds.centre().y.get()];
    let px = x.map_or(centre[0], |value| (value * 1_000_000.0) as i64);
    let py = y.map_or(centre[1], |value| (value * 1_000_000.0) as i64);
    etcharion_model::Point::new(etcharion_model::Nm::new(px), etcharion_model::Nm::new(py))
}

/// Prints the hit and returns the exit code: 0 found, 1 nothing.
pub(super) fn print_pick_hit(
    board: &etcharion_model::Board,
    hit: Option<etcharion_render::Hit>,
) -> i32 {
    let Some(hit) = hit else {
        println!("hit: nothing");
        return 1;
    };
    let layer = &board.layers[hit.layer];
    let object = &layer.objects[hit.object];
    let bounds = layer.object_bounds_geometry(object);
    println!(
        "hit: layer {} ({:?}), object {} ({:?}), D{}, {:.3} x {:.3} mm",
        layer.name,
        layer.kind(),
        hit.object,
        object.kind,
        object.aperture,
        bounds.map_or(0.0, |b| b.width().to_mm()),
        bounds.map_or(0.0, |b| b.height().to_mm()),
    );
    0
}
