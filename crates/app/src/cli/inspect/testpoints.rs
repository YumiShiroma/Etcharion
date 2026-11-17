//! Testpoint arguments and the three ways the command writes its points.

use super::*;

/// What the testpoint command was asked for.
pub(super) struct TestpointArgs<'a> {
    pub(super) path: &'a str,
    pub(super) minimum_mm: f64,
    pub(super) csv: Option<PathBuf>,
    pub(super) ipc356: Option<PathBuf>,
    pub(super) json: bool,
}

/// Reads the flags, printing the complaint and returning the exit code.
pub(super) fn parse_testpoint_args(args: &[String]) -> Result<TestpointArgs<'_>, i32> {
    let mut path: Option<&str> = None;
    let mut minimum_mm = etcharion_netlist::testpoints::DEFAULT_MINIMUM_MM;
    let mut csv: Option<PathBuf> = None;
    let mut ipc356: Option<PathBuf> = None;
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--min" => {
                let Some(value) = args.get(index + 1).and_then(|value| value.parse().ok()) else {
                    eprintln!("--min expects millimetres");
                    return Err(2);
                };
                minimum_mm = value;
                index += 2;
            }
            "--csv" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--csv needs a path");
                    return Err(2);
                };
                csv = Some(PathBuf::from(value));
                index += 2;
            }
            "--ipc356" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("--ipc356 needs a path, or - for stdout");
                    return Err(2);
                };
                ipc356 = Some(PathBuf::from(value));
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return Err(2);
            }
            other => {
                path = Some(other);
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("testpoints needs a file or directory");
        return Err(2);
    };
    Ok(TestpointArgs {
        path,
        minimum_mm,
        csv,
        ipc356,
        json,
    })
}

/// Writes an IPC-D-356A netlist the reader can round-trip, or says why not.
pub(super) fn write_testpoint_netlist(
    path: &std::path::Path,
    board: &Board,
    points: &[etcharion_netlist::testpoints::TestPoint],
) -> i32 {
    let borrowed = points.iter().collect::<Vec<_>>();
    let text = etcharion_netlist::write_ipc356(board, &borrowed);
    if path.as_os_str() == "-" {
        print!("{text}");
        return 0;
    }
    if let Err(error) = std::fs::write(path, &text) {
        eprintln!("testpoints: cannot write {}: {error}", path.display());
        return 1;
    }
    println!(
        "testpoints: {} record(s) -> {}",
        points.len(),
        path.display()
    );
    0
}

/// Writes the CSV, or says why it could not.
pub(super) fn write_testpoint_csv(
    path: &std::path::Path,
    points: &[etcharion_netlist::testpoints::TestPoint],
) -> i32 {
    let mut text = String::from("x_mm,y_mm,diameter_mm,layer,net\n");
    for point in points {
        text.push_str(&format!(
            "{:.4},{:.4},{:.4},{},{}\n",
            Nm::new(point.position[0]).to_mm(),
            Nm::new(point.position[1]).to_mm(),
            Nm::new(point.diameter_nm).to_mm(),
            point.layer,
            point.net.map_or_else(String::new, |net| net.to_string())
        ));
    }
    if let Err(error) = std::fs::write(path, text) {
        eprintln!("testpoints: cannot write {}: {error}", path.display());
        return 1;
    }
    println!("wrote {} points to {}", points.len(), path.display());
    0
}

pub(super) fn print_testpoint_json(points: &[etcharion_netlist::testpoints::TestPoint]) -> i32 {
    let values = points
        .iter()
        .map(|point| {
            serde_json::json!({
                "x_mm": Nm::new(point.position[0]).to_mm(),
                "y_mm": Nm::new(point.position[1]).to_mm(),
                "diameter_mm": Nm::new(point.diameter_nm).to_mm(),
                "layer": point.layer,
                "net": point.net,
            })
        })
        .collect::<Vec<_>>();
    match serde_json::to_string_pretty(&values) {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(error) => {
            eprintln!("testpoints: {error}");
            1
        }
    }
}

pub(super) fn print_testpoint_table(
    points: &[etcharion_netlist::testpoints::TestPoint],
    minimum_mm: f64,
) {
    println!(
        "{} probe candidates at {:.2} mm or larger",
        points.len(),
        minimum_mm
    );
    for point in points.iter().take(20) {
        println!(
            "  {:.3}, {:.3} mm  {:.3} mm  {:<16} net {}",
            Nm::new(point.position[0]).to_mm(),
            Nm::new(point.position[1]).to_mm(),
            Nm::new(point.diameter_nm).to_mm(),
            point.layer,
            point
                .net
                .map_or_else(|| "—".to_owned(), |net| net.to_string())
        );
    }
    if points.len() > 20 {
        println!("  ... {} more", points.len() - 20);
    }
}
