# Rust API

The workspace crates are the Rust API. The desktop application and its CLI are
built from the same public types and operations, so a script or another Rust
program can load a board, inspect it, run the checks and write the result
without going through `etcharion`.

The API is at the `0.1.2-2712` release: the workspace version is `0.1.2-2712`,
every crate has `publish = false`, and breaking changes need a new release
decision.
The command-line syntax, JSON reports and the `.etchio` project container are the
supported interchange; the Rust surface follows the same release cadence and
keeps its public items documented.

## Documentation and checks

```bash
cargo doc --workspace --no-deps --open
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps
cargo test --workspace
```

Every crate denies `unsafe_code` and warns on `missing_docs`, so rustdoc is the
signature reference. This page describes the shape of the surface, the crate to
reach for and the conventions every crate follows. Crate boundaries and the
dependency ceiling are enforced by `cargo xtask check-arch` and listed in
[architecture.md](architecture.md).

## Conventions

- **Units are types.** Coordinates and lengths are `Nm(i64)` nanometres, angles
  are `Deg(f64)` degrees, and millimetre input is converted once at the boundary.
  Floating point never becomes the stored geometry.
- **Determinism.** Operations, report order and exported bytes are stable for
  the same input; ordering is by key or document order, never hash iteration.
- **Untrusted input returns errors.** Parsers bound sizes and counts and return
  `Result` values; malformed geometry is refused or skipped and counted, never
  panicked on. Test code is the only place that unwraps.
- **Results are values.** DFM findings, diffs and summaries are immutable data
  with public fields and deterministic ordering.
- **One model.** Every crate consumes `etcharion_model::Board`; operations
  mutate it through `etcharion-ops`, and no parser or renderer owns a parallel
  board representation.

## Crates

| Crate | What it provides | Main entry points |
| --- | --- | --- |
| `etcharion-model` | Canonical board, layers, objects, apertures, components, library, stackup, units | `Board`, `Layer`, `GraphicObject`, `ApertureShape`, `Component`, `Library`, `Nm`, `Deg`, `Point`, `BBox` |
| `etcharion-geom` | Exact integer boolean geometry, offsets, stroking and rings | `boolean`, `union_all`, `grow`, `shrink`, `stroke`, `area`, `bounds` |
| `etcharion-gerber` | Gerber RS-274X/X2/X3 reader and writer | `parse`, `gerber_text`, `gerber_text_with`, `MacroDef`, `parse_macro`, `Format` |
| `etcharion-excellon` | Excellon drill and mill reader and writer | `parse`, `excellon_text`, `excellon_text_with`, `excellon_text_merged` |
| `etcharion-odbpp` | ODB++ job directory and archive reader and writer | `read`, `write`, `is_job` |
| `etcharion-ipc2581` | IPC-2581 XML reader and writer | `parse`, `read`, `write`, `to_string`, `to_string_with_stats` |
| `etcharion-dxf` | DXF mechanical drawing reader | `read_dxf`, `read_dxf_with_stats`, `DxfError`, `MAX_BYTES` |
| `etcharion-netlist` | Connectivity extraction, IPC-D-356 and test points | `extract`, `compare`, `parse_ipc356`, `write_ipc356`, `testpoints` |
| `etcharion-dfm` | Rule profiles, templates, findings, waivers and reports | `Profile`, `Template`, `run`, `run_with_nets`, `run_with_netlist`, `Report`, `Severity` |
| `etcharion-diff` | Board revision comparison | `compare`, `compare_with`, `BoardDiff`, `debris` |
| `etcharion-ops` | Board editing, undo history, library, panelization, stencil, film, pours, fiducials and reports | `History`, `Commit`, edit commands, `panelize`, `generate_paste`, `compensate`, `pour_layer`, `add_footprint_with`, `place_footprint_part` |
| `etcharion-project` | `.etchio` v7 encrypted containers (device key, recovery and password slots), v6 reading and automation recipes | `read`, `read_with_password`, `write_board`, `write_board_with_documents`, `write_board_with_documents_shared`, `set_recovery_password`, `clear_recovery_password`, `recovery_password_is_set`, `read_recipe`, `run_recipe`, `Archive` |
| `etcharion-render` | Headless wgpu scene, picking, probing and snapshots | `Scene`, `BoardGpu`, `PickIndex`, `run_snapshot`, `run_probe`, `run_bench`, `select_index` |
| `etcharion-ui` | Native eframe shell and its widgets | `run`, `ViewOptions`, `Theme`; the remaining UI modules are crate-internal |
| `etcharion-i18n` | Fluent localisation for interface strings | `Localizer`, `Localizer::new`, `tr`, `tr_args`, `AVAILABLE` |
| `etcharion-update` | Isolated update checker, version comparison and local cache | `UpdateCache`, `read_cache`, `write_cache`, `is_newer_version`, `fetch_latest` |
| `etcharion-app` | The `etcharion` binary and its CLI commands | run the binary; this crate is not a library |

DXF writing is an application export path (`crates/app/src/dxf.rs`), reached
through the CLI and the GUI rather than through `etcharion-dxf`.

## Loading and inspecting

Each parser returns its own result type; the common destination is a `Board`.

```rust
use etcharion_model::{Board, LayerKind, LayerSide};

let parsed = etcharion_gerber::parse("F_Cu.gbr", &bytes)?;
let mut board = Board::new();
board.push(parsed.layer);

let parsed = etcharion_excellon::parse("drill.drl", &drill_bytes)?;
board.push(parsed.layer);

let project = etcharion_project::read(std::path::Path::new("board.etchio"))?;
let board = project.board;
```

A Gerber parse yields a `Layer`, an Excellon parse yields a `Layer` of kind
`Drill`, and ODB++, IPC-2581, DXF and project readers return a `Board` (or a
`Project` carrying the board and its stored panel, stencil and film data).
Limits for each reader are in [formats/limits.md](formats/limits.md).

## Editing and undo

`etcharion_ops` exposes single operations and a snapshot-based `History` that
groups edits into `Commit` values. Callers that need undo push one commit per
user action; the library, layer, component and panel operations take the
history when they should be undoable.

```rust
use etcharion_model::{Layer, LayerKind, LayerSide, Nm, Point};
use etcharion_ops::{FootprintPad, FootprintPin, add_footprint_with, place_footprint_part};

let mut board = etcharion_model::Board::new();
board.push(Layer::new("F.Cu", LayerKind::Copper, LayerSide::Top));

let symbol = etcharion_ops::add_symbol(&mut board.library, "Op-amp", &[]);
let pads = [FootprintPad { x_nm: 0, y_nm: 0, diameter_nm: 600_000 }];
let pins = [FootprintPin { number: "1".into(), name: "IN".into(), pad: 0 }];
let id = add_footprint_with(&mut board.library, "SOT-23-1", &pads, &pins, Some(&symbol));
let placed = place_footprint_part(
    &mut board,
    0,
    &id,
    Point::new(Nm::new(2_000_000), Nm::new(3_000_000)),
    "U1",
)?;
```

A footprint carries circular pads (`pads`), optional pins referencing pad
indices (`pins`) and an optional symbol item id (`symbol`). `place_footprint`
writes pads only; `place_footprint_part` also creates the component and its
`ComponentPin` positions when pins are present. `History` and `Commit` are in
`etcharion-ops::edit`; the library payload readers and writers are in
`etcharion-ops::library` and re-exported at the crate root.

## Checks, stencils and archives

```rust
let profile = etcharion_dfm::Profile::read(std::path::Path::new("profile.json"))?;
let report = etcharion_dfm::run(&board, &profile);

let paste = etcharion_ops::generate_paste(&mut paste_board, 50_000, 120_000)?;
let panel = etcharion_ops::panelize(&board, &spec)?;
let diff = etcharion_diff::compare(&old_board, &new_board);
let netlist = etcharion_netlist::extract(&board);

etcharion_project::write_board_with_documents(
    std::path::Path::new("out.etchio"),
    "Board",
    &sources,
    &board,
    etcharion_project::Extras::default(),
    None,
    Some(&paste_board),
)?;
```

`etcharion_project::read_recipe` and `run_recipe` drive the same recipe steps as
`etcharion batch` and `etcharion recipe`; [automation.md](automation.md) lists
the step schema. `etcharion_render` is the headless path for snapshots, pick
probes and benchmarks, and `etcharion_ui::run` starts the native shell.

## Error handling

Every crate exposes its own error enum or error string where the operation can
fail; all are `std::error::Error` values or documented `String` messages at the
CLI boundary. `?` propagates them in library code. The application binary is the
only place that uses `anyhow`, and worker panics are caught at the job boundary
so one malformed board cannot end a batch.

## Compatibility

The public items documented under `cargo doc` are the surface tracked with the
source. Names and signatures may still change in later releases by the owner's
decision; from `0.1.0-2312` semantic-versioning rules apply to the public items
between releases. The `.etchio`
project format (v7 encrypted container, v6 reading), the CLI commands and the JSON
report schemas are the interchange
contracts and have their own format and compatibility notes in
[formats/](formats/) and [automation.md](automation.md).
