# Etcharion

Open-source CAM/DFM workstation for PCB fabrication. Linux and Windows 10/11
x64, Rust, native Vulkan (DX12 on Windows when Vulkan is absent).

Etcharion prepares printed circuit boards for production: Gerber, Excellon,
ODB++, IPC-2581 and DXF import, layer and drill review, CAM editing,
panelization, design-for-manufacturing checks, fabrication exports and revision
comparison.

This repository is a **from-scratch Rust port**. It starts at 0.0.1 and grows one
stage at a time. The output is checked against a frozen corpus and the standards
in `standards/`; see [`docs/legacy-parity.md`](docs/legacy-parity.md) and
[`docs/conformance.md`](docs/conformance.md).

## Status

Stages up to the current one are complete: the viewer, the canonical model,
Gerber and Excellon writers, ODB++ and IPC-2581, DXF import, editing with undo
including the two Trim modes, DFM against cited fabricator requirements, panelization,
stackup, connectivity, libraries, recipes, the release package, the first-run
guide and the About window, the file dialog's places and volume list, the Linux
and Windows 10/11 x64 builds, conformance cases and the test machinery. What
each stage accepted is in [`docs/roadmap.md`](docs/roadmap.md).

What remains is tracked privately by the maintainer and is not part
of this repository. `0.1.0` is not declared:
it waits for an explicit decision from the maintainer.

## Requirements

- Linux (X11 or Wayland) or Windows 10/11 x64
- Rust 1.100.1 (pinned in `rust-toolchain.toml`; MSRV is 1.95)
- A Vulkan 1.2 driver (Intel, AMD, NVIDIA, or lavapipe); on Windows a DX12
  driver is the fallback when no Vulkan adapter is present
- On Linux, the build needs a C linker, `pkg-config`, the X11/Wayland and
  `libxkbcommon` development headers and a Vulkan loader. Debian and Ubuntu:
  `sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev
  libvulkan-dev mesa-vulkan-drivers`

## Build and run

```bash
cargo xtask check            # arch, style, standards, conformance cases and
                             # matrix, links, i18n, fmt, clippy, tests
cargo xtask conformance --local --allow-missing   # conformance cases against the app
cargo xtask legacy           # frozen legacy corpus byte comparison
cargo run --package etcharion-app                        # empty scene, open a file from the dialog
cargo run --package etcharion-app -- view <path>         # a board straight away
cargo run --package etcharion-app -- parts <path> --frames  # the part frame the viewer draws, as numbers
```

`cargo xtask check` is the one command to run before a commit. CI runs the same
static checks in the `lint` job and the suite in `test`; standards,
conformance and the frozen corpus have their own jobs.

On Windows the package is cross-built from Linux with
`packaging/windows/build.sh`; [docs/windows.md](docs/windows.md) covers the
toolchain, the GPU backends and the installer. A downloaded setup carries the
Mark of the Web: unblock it before running (file Properties → Unblock) or
Windows SmartScreen may refuse to start the exe without a message.

`ETCHARION_LANG=en|ru` selects the interface language and wins over everything
else. Without it the interface follows the system locale (`LC_ALL`,
`LC_MESSAGES`, `LANG`) and falls back to English for a language it is not
translated into; a language chosen in the settings is stored in `layout.json`
and survives restarts.

## Troubleshooting

If no window appears, read the startup log first:
`$XDG_STATE_HOME/etcharion/startup.log` (usually
`~/.local/state/etcharion/startup.log`) on Linux, `%LOCALAPPDATA%\etcharion\startup.log`
on Windows. It names the step that failed, every GPU adapter the program saw
and the full error. If the file itself is missing, the process died before
`main`; on Windows that is almost always the loader, not the interface.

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
  dxf/       DXF drawings: outlines, drills and placements
  project/   .etchio archive and format migrations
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
- [Roadmap](docs/roadmap.md). Remaining work and the current agreed plan are
  kept privately by the maintainer.
- [A practical DFM guide](docs/dfm-guide.md) ([по-русски](docs/dfm-guide.ru.md))
- [Fabricator capability form](docs/fabricator-template.md) — what to ask a
  shop for, and how to turn the answers into a profile
- [The Windows package](docs/windows.md)
- [The icon pack](docs/icons.md)
- [Conformance matrix](docs/conformance.md)
- [Format notes and declared limits](docs/formats/limits.md)
- [Security queue](docs/security-queue.md)
- [Frozen parity corpus](docs/legacy-parity.md)
- [Benchmarks](docs/benchmarks.md)
- [Decisions](docs/adr/)

## Contributing

Read [`AGENTS.md`](AGENTS.md) and [`CONTRIBUTING.md`](CONTRIBUTING.md). The
engineering rules are written in Russian with a short English summary at the
top; the detailed first-run guide (`docs/help-guide.md`) is Russian-only.
Every commit needs a `Signed-off-by` line (`git commit -s`).

## Licensing

GPL-3.0-or-later. See [`LICENSE`](LICENSE).

The name and logo are covered by the trademark policy in
[`TRADEMARK.md`](TRADEMARK.md): forks are welcome, but they must not use the
Etcharion name or artwork.
