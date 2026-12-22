<!-- markdownlint-disable MD033 MD041 -->
<div align="center">

<img src="design/logo/etcharion-wordmark.svg" width="460" alt="Etcharion">

Open-source CAM/DFM workstation for PCB fabrication

Turn Gerber, drill and CAD files into checked, editable, production-ready boards — locally, in one native Rust application.

![License: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-2ea043?style=flat-square&labelColor=1f2328)
![Rust](https://img.shields.io/badge/Rust-1.95%2B-dea584?style=flat-square&labelColor=1f2328)
![Renderer](https://img.shields.io/badge/renderer-wgpu%20%2F%20Vulkan-2ea043?style=flat-square&labelColor=1f2328)

<a href="#what-it-is">What it is</a> · <a href="#status">Status</a> · <a href="#features">Features</a> · <a href="#formats">Formats</a> · <a href="#build-and-run">Build and run</a> · <a href="#documentation">Documentation</a>

<p><img src="design/readme/board-cam.png" width="100%" alt="Etcharion CAM workspace: layer stack, board canvas, inspector and status line"></p>

</div>

## What it is

Etcharion is a desktop preparation tool for printed circuit boards. It reads the files a
fabricator receives, shows the board on the GPU, lets you inspect and edit the artwork,
checks it against fabrication limits, arrays it into a panel and exports the result.

Everything happens in one local application. There is no service, account, database or
network access: the program only opens the files you point it at. The model uses exact
integer nanometres, and every edit and geometry operation is deterministic.

- One project, many formats. Bring in Gerber, Excellon, ODB++, IPC-2581 and DXF sources,
  work on them together, and save the result as an encrypted `.etchio` project file.
  A copy for another PC or colleague can be protected with a password, and an
  optional recovery password keeps ordinary saves open if the installation key
  is lost.
- A native desktop view. The board is drawn by a wgpu renderer on Vulkan (DX12 on
  Windows when Vulkan is absent, Metal on macOS), with layers, drills, overlays, picking and hit-testing
  on the same scene.
- Fabrication checks with editable rules. DFM profiles are user data built from a
  template or an empty form, with waivers and reports; each requirement in standards/
  cites its source.

## Status

Pre-1.0 development build. The core workflow — import, review, edit, DFM, panel,
stencil and export — works end to end and is covered by the repository gate. Stages and
measurements are recorded in [docs/roadmap.md](docs/roadmap.md) and
[docs/metrics-log.md](docs/metrics-log.md). 0.1.0 has not been declared yet.

Windows packages are cross-built from Linux and are not code-signed yet, so SmartScreen
may warn on first launch. Linux builds expect a Vulkan 1.2 driver (Intel, AMD,
NVIDIA or lavapipe); macOS builds are Apple Silicon bundles using Metal, ad-hoc signed
and not notarized. Linux packages include tar.gz, Debian, RPM, Arch/AUR, AppImage and
Flatpak recipes; the free GitHub `packages` workflow builds Linux, Flatpak, macOS and
Windows artifacts.

## Features

Import and inspect. Gerber RS-274X/X2/X3, Excellon drill and routed data, ODB++
job directories, ZIP and .tgz archives, IPC-2581 XML, DXF mechanical drawings and
.etchio projects. Layers, apertures, drills, components, nets, attributes and bounds
are all available in the viewer and the CLI; info --nets and IPC-D-356A test-netlist
comparison help follow connectivity.

CAM editing with undo. Move, copy, rotate, mirror, delete, trim, measure, align layers,
draw traces, place flashes, place quick parts, edit apertures and move datum origins.
Edits are reversible and snapshot-based; saves go through a temporary file so a refused
write leaves the previous project intact.

DFM in the board. Build a profile from a fabricator template or an empty form, run
copper, mask, paste, silkscreen, drill, annular-ring, board-edge and stackup rules, and
waive individual findings. Net-aware checks distinguish real shorts and junctions from
copper that only touches inside one net; reports open in the window, as Markdown/JSON and
through the CLI.

Panelization. Array a board into a panel with rails, V-cut scoring, routed tabs,
mouse bites, fiducials and vent holes. A panel is a normal board, so the same
viewer, DFM, export and diff tools apply to it.

Stencils. Generate paste openings from the board with editable expansion and stencil
thickness, keep reusable aperture recipes and stencil frames, and export the paste job
from the Stencil mode.

Stackup, film and release. Edit and validate the physical stackup, estimate film
compensation, generate assembly drawings and build a fabrication package. A revision
diff compares two .etchio projects or source inputs layer by layer, with component,
pin, net and connectivity summaries.

The interface is available in English and Russian.

## Formats

| Format | Read | Write |
| --- | --- | --- |
| Gerber RS-274X/X2/X3 | Layers, apertures, attributes, regions and holes | Gerber and Excellon, with naming and precision options |
| Excellon | Drill, tools, routed slots and mills | NC drill; separate or single-file output |
| ODB++ | Job directory, ZIP and .tgz, including nets, components and pins | ODB++ job directory |
| IPC-2581 | Layers, pads, user primitives, inline features, nets, components and pins | IPC-2581 XML with round-trip shapes |
| DXF | Lines, arcs, circles, polylines, solids and units | R12 DXF in millimetres or mils |
| .etchio project | v6 ZIP archives and v7 encrypted containers | v7 encrypted containers with source members and edits |

Limits and refusal rules for every reader are listed in
[docs/formats/limits.md](docs/formats/limits.md).

## Build and run

Requirements: Rust 1.100.1 (pinned in rust-toolchain.toml; MSRV 1.95) and, on
Linux, a C linker, pkg-config, X11/Wayland and libxkbcommon headers plus a Vulkan
loader. Debian/Ubuntu:

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev libvulkan-dev mesa-vulkan-drivers
```

```bash
cargo xtask check                                    # architecture, style, standards,
                                                     # conformance, links, i18n, fmt,
                                                     # clippy and the test suite
cargo run --package etcharion-app                    # empty workspace
cargo run --package etcharion-app -- view <path>     # open a board or a source folder
```

cargo xtask conformance --local --allow-missing runs the conformance cases against the
built application, and cargo xtask legacy checks the frozen legacy corpus byte for byte.
Packaging is described in [docs/windows.md](docs/windows.md), [docs/macos.md](docs/macos.md)
and [docs/linux.md](docs/linux.md); the build scripts are under packaging/.

If no window appears, read the startup log: $XDG_STATE_HOME/etcharion/startup.log
(usually ~/.local/state/etcharion/startup.log) on Linux or
%LOCALAPPDATA%\etcharion\startup.log on Windows.

## Documentation

- [Documentation index](docs/README.md)
- [Architecture and crate boundaries](docs/architecture.md)
- [Rust API and crate surface](docs/api.md)
- [Geometry, units and determinism](docs/geometry.md)
- [Format notes and declared limits](docs/formats/limits.md)
- [DFM guide](docs/dfm-guide.md) ([по-русски](docs/dfm-guide.ru.md))
- [Panelization](docs/panelization.md) and [stackup](docs/stackup.md)
- [Stencil](docs/stencil.md), [netlist](docs/netlist.md) and [diff](docs/diff.md)
- [Help guide](docs/help-guide.md) (Russian)
- [Conformance matrix](docs/conformance.md)
- [Security queue](docs/security-queue.md)
- [Frozen legacy corpus](docs/legacy-parity.md)
- [Benchmarks](docs/benchmarks.md)
- [Windows package](docs/windows.md)
- [macOS package](docs/macos.md)
- [Linux packages](docs/linux.md)
- [Decisions (ADRs)](docs/adr/)

## Contributing

Read [AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md). Every commit needs
a Signed-off-by line (git commit -s). Real customer fabrication data is never
committed; use a synthetic fixture or point the tests at a local file through
ETCHARION_FIXTURES.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE). The Etcharion name and logo are covered by
[TRADEMARK.md](TRADEMARK.md): forks are welcome, but they must not use the Etcharion
name or artwork.
