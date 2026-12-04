//! The view command's arguments, its export and print hooks, and its startup.

use super::*;

/// What the view command was asked for.
pub(super) struct ViewArgs {
    /// The board to open, or nothing for the bare launch that opens empty.
    pub(super) path: Option<PathBuf>,
    pub(super) preference: GpuPreference,
    pub(super) language: String,
    pub(super) vsync: bool,
    pub(super) exit_after: Option<u32>,
    pub(super) zoom: f32,
    pub(super) labels: bool,
    pub(super) no_recent: bool,
}

/// Reads the view command's options.
pub(super) fn parse_view_args(args: &[String]) -> Result<ViewArgs, i32> {
    let mut parsed = ViewArgs {
        path: None,
        preference: GpuPreference::default(),
        language: offered_language(),
        vsync: true,
        exit_after: None,
        zoom: 1.0,
        labels: false,
        no_recent: false,
    };
    let mut path = None;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        let value = || args.get(index + 1);
        match argument {
            "--gpu" => {
                let Some(value) = value() else {
                    eprintln!("--gpu needs a value");
                    return Err(2);
                };
                parsed.preference = value.parse::<GpuPreference>().map_err(|message| {
                    eprintln!("{message}");
                    2
                })?;
                index += 2;
            }
            "--lang" => {
                let Some(value) = value() else {
                    eprintln!("--lang needs a value");
                    return Err(2);
                };
                parsed.language = value.clone();
                index += 2;
            }
            "--frames" => {
                let Some(frames) = value().and_then(|value| value.parse().ok()) else {
                    eprintln!("--frames expects a positive integer");
                    return Err(2);
                };
                parsed.exit_after = Some(frames);
                index += 2;
            }
            "--no-vsync" => {
                parsed.vsync = false;
                index += 1;
            }
            "--labels" => {
                parsed.labels = true;
                index += 1;
            }
            "--no-recent" => {
                parsed.no_recent = true;
                index += 1;
            }
            "--zoom" => {
                let Some(zoom) = value().and_then(|value| value.parse().ok()) else {
                    eprintln!("--zoom expects a factor");
                    return Err(2);
                };
                parsed.zoom = zoom;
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
        // A bare launch has no board to read: the window opens on the empty
        // scene, with the open dialog one click away.
        return Ok(parsed);
    };
    parsed.path = Some(path);
    Ok(parsed)
}

/// Writes a board in the format the export dialog chose, through the writers
/// the application owns.
pub(super) fn export_hook() -> etcharion_ui::ExportHook {
    std::sync::Arc::new(
        |board: &etcharion_model::Board,
         layers: &[usize],
         frame: Option<etcharion_model::Layer>,
         fiducials: Option<etcharion_model::Layer>,
         format: etcharion_ui::ExportFormat,
         options: etcharion_ui::ExportOptions,
         path: &std::path::Path,
         progress: &etcharion_ui::Progress|
         -> Result<usize, String> {
            match format {
                etcharion_ui::ExportFormat::Gerber => {
                    crate::cli::export::write_selected_with_options(
                        board,
                        path,
                        "etcharion",
                        layers,
                        Some(progress),
                        Some(board.origins.space()),
                        None,
                        None,
                        &options,
                    )
                }
                etcharion_ui::ExportFormat::StencilGerber => {
                    // The stencil job reads from its own datum when the operator
                    // set one, else from the project origin. The frame, when the
                    // switch is on, is written beside the paste from that same
                    // datum.
                    crate::cli::export::write_selected_with_options(
                        board,
                        path,
                        "etcharion",
                        layers,
                        Some(progress),
                        Some(board.origins.stencil_or_grid()),
                        frame.as_ref(),
                        fiducials.as_ref(),
                        &options,
                    )
                }
                etcharion_ui::ExportFormat::Odb => {
                    if progress.cancelled() {
                        return Err("cancelled".to_owned());
                    }
                    let moved = crate::cli::export::board_at(board, board.origins.space());
                    etcharion_odbpp::write(&moved, path)
                        .map(|()| {
                            progress.advance();
                            board.layers.len()
                        })
                        .map_err(|error| error.to_string())
                }
                etcharion_ui::ExportFormat::Ipc => {
                    if progress.cancelled() {
                        return Err("cancelled".to_owned());
                    }
                    let moved = crate::cli::export::board_at(board, board.origins.space());
                    etcharion_ipc2581::write(&moved, path)
                        .map(|_| {
                            progress.advance();
                            1
                        })
                        .map_err(|error| error.to_string())
                }
                etcharion_ui::ExportFormat::Dxf => {
                    let moved = crate::cli::export::board_at(board, board.origins.space());
                    crate::dxf::write_dxf_with(
                        &moved,
                        layers,
                        path,
                        Some(progress),
                        options.dxf_units,
                    )
                }
                etcharion_ui::ExportFormat::NcDrill => {
                    let drills = layers
                        .iter()
                        .copied()
                        .filter(|index| {
                            board.layers.get(*index).is_some_and(|layer| {
                                layer.kind() == etcharion_model::LayerKind::Drill
                            })
                        })
                        .collect::<Vec<_>>();
                    if drills.is_empty() {
                        return Err("no drill layers on this board".to_owned());
                    }
                    crate::cli::export::write_selected_with_options(
                        board,
                        path,
                        "etcharion",
                        &drills,
                        Some(progress),
                        Some(board.origins.space()),
                        None,
                        None,
                        &options,
                    )
                }
            }
        },
    )
}

/// Writes the selected layers as a PDF through the application's plotter.
pub(super) fn print_hook() -> etcharion_ui::PrintHook {
    std::sync::Arc::new(
        |board: &etcharion_model::Board, options: &etcharion_ui::PrintOptions| {
            let ours = crate::print::PrintOptions {
                layers: options.layers.clone(),
                colour: options.colour,
                placement: options.placement,
                landscape: options.landscape,
                scale: options.scale,
                separate: options.separate,
                rotate: options.rotate,
                mirror: options.mirror,
                tile: options.tile,
                path: options.path.clone(),
                printer: options.printer,
            };
            crate::print::write_pdf(board, &ours)
        },
    )
}

/// What the window opens on: a loaded board, the promise of one, or none.
pub(super) enum Startup {
    /// Read before the window, which is what a frame-limited run needs.
    Now(Box<crate::cli::load::Loaded>),
    /// Read after the window is up, so the interface never waits.
    Later,
    /// Nothing to read: a bare launch starts on the empty scene, exactly as a
    /// load that failed leaves it.
    Empty,
}

/// Reads the board now, or says the window should do it after opening.
pub(super) fn startup(path: Option<&std::path::Path>, deferred: bool) -> Result<Startup, String> {
    let Some(path) = path else {
        return Ok(Startup::Empty);
    };
    if deferred {
        return Ok(Startup::Later);
    }
    let loaded = load(path)?;
    println!("{}", loaded.summary);
    Ok(Startup::Now(Box::new(loaded)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_recent_records_nothing_but_still_opens_the_file() {
        let path = "/tmp/sample-job/board.etchio";
        let parsed = parse_view_args(&["--no-recent".to_owned(), path.to_owned()])
            .expect("the flag and the path parse");
        assert!(parsed.no_recent);
        assert_eq!(parsed.path, Some(PathBuf::from(path)));

        // A bare launch accepts the same flag without asking for a board.
        let parsed = parse_view_args(&["--no-recent".to_owned()]).expect("the flag parses");
        assert!(parsed.no_recent);
        assert!(parsed.path.is_none());
    }
}
