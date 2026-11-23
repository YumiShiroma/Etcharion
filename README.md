# Etcharion

Open-source CAM/DFM workstation for PCB fabrication. Linux, Rust, native
Vulkan.

Etcharion prepares printed circuit boards for production: Gerber, Excellon,
ODB++ and IPC-2581 import, layer and drill review, CAM editing, panelization,
design-for-manufacturing checks, fabrication exports and revision comparison.

This repository is a **from-scratch Rust port**. It starts at 0.0.1 and grows one
stage at a time. The output is checked against a frozen corpus and the standards
in `standards/`; see [`docs/legacy-parity.md`](docs/legacy-parity.md) and
[`docs/conformance.md`](docs/conformance.md).

## Status

Stages 0.0.1–0.531 are complete: the viewer, the canonical model, Gerber and
Excellon writers, ODB++ and IPC-2581, editing with undo, DFM against cited
fabricator requirements, panelization, stackup, connectivity, libraries,
recipes, the release package, conformance cases and the test machinery.

The stage history and what each one accepted is in
[`docs/roadmap.md`](docs/roadmap.md); what remains is tracked in the private
`etcharion-internal` repository, which is not published. `0.1.0` is not declared:
it waits for an explicit decision from the maintainer.

## Requirements

- Linux
- Rust 1.99.1 (pinned in `rust-toolchain.toml`; MSRV is 1.95)
- A Vulkan 1.2 driver (Intel, AMD, NVIDIA, or lavapipe)

## Build and run

```bash
cargo xtask check            # every gate: graph, code shape, i18n, fmt, clippy, tests
cargo run --package etcharion-app                        # empty scene, open a file from the dialog
cargo run --package etcharion-app -- view <path>         # a board straight away
cargo run --package etcharion-app -- parts <path> --frames  # the part frame the viewer draws, as numbers
```

`cargo xtask check` is the one command to run before a commit; CI runs the same
gates in the `lint` job.

`ETCHARION_LANG=en|ru` selects the interface language and wins over everything
else. Without it the interface follows the system locale (`LC_ALL`,
`LC_MESSAGES`, `LANG`) and falls back to English for a language it is not
translated into; a language chosen in the settings is stored in `layout.json`
and survives restarts.

## Layout

```text
crates/
  model/     canonical integer-nanometre model, units, geometry
  geom/      integer geometry: booleans, offsets, tessellation, arcs
  gerber/    RS-274X/X2/X3 read and write
  excellon/  drill and mill data
  odbpp/     ODB++ job directories and archives
  ipc2581/   IPC-2581 XML
  ops/       editing commands, booleans, panelization, stencils
  dfm/       rule engine, profiles, streams, reports
  netlist/   connectivity extraction and IPC-D-356 comparison
  diff/      revision comparison
  project/   .etcharion archive and format migrations
  render/    wgpu renderer: batches, tiles, LOD, glyph atlas
  ui/        egui interface
  i18n/      Fluent resources and the `tr!` surface
  app/       binary and command-line dispatch
fuzz/        cargo-fuzz targets, outside the workspace
xtask/       repository tasks: check, check-arch, check-style, i18n-check,
             standards, conformance, legacy, bench
```

## Documentation

- [Architecture and crate boundaries](docs/architecture.md)
- [Geometry, units and determinism](docs/geometry.md)
- [Renderer and GPU selection](docs/render.md)
- [Roadmap](docs/roadmap.md). Remaining work and the current agreed plan live in
  the private `etcharion-internal` repository.
- [A practical DFM guide](docs/dfm-guide.md) ([по-русски](docs/dfm-guide.ru.md))
- [Conformance matrix](docs/conformance.md)
- [Frozen parity corpus](docs/legacy-parity.md)
- [Benchmarks](docs/benchmarks.md)
- [Decisions](docs/adr/)

## Contributing

Read [`AGENTS.md`](AGENTS.md) and [`CONTRIBUTING.md`](CONTRIBUTING.md). Every
commit needs a `Signed-off-by` line (`git commit -s`).

## Licensing

GPL-3.0-or-later. See [`LICENSE`](LICENSE).

The name and logo are covered by the trademark policy in
[`TRADEMARK.md`](TRADEMARK.md): forks are welcome, but they must not use the
Etcharion name or artwork.
