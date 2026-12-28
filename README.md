<!-- markdownlint-disable MD033 MD041 -->
<div align="center">

<img src="design/logo/etcharion-wordmark.svg" width="460" alt="Etcharion">

Open-source CAM/DFM workstation for PCB fabrication

Turn Gerber, drill and CAD files into checked, editable, production-ready boards — locally, in one native Rust application.

[![English](https://img.shields.io/badge/English-selected-2ea043?style=flat-square&labelColor=1f2328)](README.md)
[![Русский](https://img.shields.io/badge/%D0%A0%D1%83%D1%81%D1%81%D0%BA%D0%B8%D0%B9-switch-2f81f7?style=flat-square&labelColor=1f2328)](README.ru.md)

![License: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-2ea043?style=flat-square&labelColor=1f2328)
![Rust](https://img.shields.io/badge/Rust-1.95%2B-dea584?style=flat-square&labelColor=1f2328)
![Renderer](https://img.shields.io/badge/renderer-wgpu%20%2F%20Vulkan-2ea043?style=flat-square&labelColor=1f2328)
[![GitHub](https://img.shields.io/badge/GitHub-source-181717?style=flat-square&labelColor=1f2328)](https://github.com/YumiShiroma/Etcharion)
[![Boosty](https://img.shields.io/badge/Boosty-subscribe-f15f2c?style=flat-square&labelColor=1f2328)](https://boosty.to/etcharion)
[![DaLink](https://img.shields.io/badge/DaLink-donate-6f42c1?style=flat-square&labelColor=1f2328)](https://dalink.to/etcharion)

<a href="#what-it-is">What it is</a> · <a href="#install">Install</a> · <a href="#projects-keys-and-recovery">Projects & encryption</a> · <a href="#support">Support</a> · <a href="#status">Status</a> · <a href="#features">Features</a> · <a href="#formats">Formats</a> · <a href="#documentation">Documentation</a>

<p><img src="design/readme/board-cam.png" width="100%" alt="Etcharion CAM workspace: layer stack, board canvas, inspector and status line"></p>

</div>

## What it is

Etcharion is a desktop preparation tool for printed circuit boards. It reads the files a
fabricator receives, shows the board on the GPU, lets you inspect and edit the artwork,
checks it against fabrication limits, arrays it into a panel and exports the result.

Everything happens in one local application. There is no service, account or database:
the program only opens the files you point it at. An optional update-check helper can
make one request to the GitHub releases list when enabled in Preferences → Files; it is
off by default and the application itself opens no network connection. The model uses
exact integer nanometres, and every edit and geometry operation is deterministic.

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

## Install

Prebuilt packages for `0.1.2-2812` are attached to the
[GitHub release](https://github.com/YumiShiroma/Etcharion/releases/tag/v0.1.2-2812);
`SHA256SUMS.txt` in the same release lists every asset.

### Linux

- **Arch Linux:** download `etcharion-bin-0.1.2-2812-x86_64.pkg.tar.zst` and run
  `sudo pacman -U etcharion-bin-0.1.2-2812-x86_64.pkg.tar.zst`. The `etcharion-bin`
  AUR recipe is prepared; once published it will also install through an AUR helper.
- **Debian / Ubuntu:** `sudo apt install ./etcharion_0.1.2-2812_amd64.deb`
- **Fedora / RHEL family:** `sudo dnf install ./etcharion-0.1.2-2812.x86_64.rpm`
- **AppImage:** `chmod +x Etcharion-0.1.2-2812-x86_64.AppImage && ./Etcharion-0.1.2-2812-x86_64.AppImage`
- **Flatpak:** `flatpak install --user ./Etcharion-0.1.2-2812-x86_64.flatpak`
- **tar.gz:** `etcharion-0.1.2-2812-linux-x86_64.tar.gz` is the staged `usr` tree for a
  custom prefix.

Linux builds need a Vulkan 1.2 driver (Intel, AMD, NVIDIA or lavapipe).

### Windows

Download `Etcharion-0.1.2-2812-x64-setup.exe` and run it. The package is not code-signed
yet, so SmartScreen may warn on first launch.

### macOS

Download `Etcharion-0.1.2-2812-macos-arm64.dmg` or `.zip` for Apple Silicon (M1+). The app
is ad-hoc signed and not notarized; allow it under System Settings → Privacy & Security on
first launch.

### Build from source

Requirements: Rust 1.100.1 (pinned in `rust-toolchain.toml`; MSRV 1.95) and, on Linux, a
C linker, pkg-config, X11/Wayland and libxkbcommon headers plus a Vulkan loader.
Debian/Ubuntu:

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev libvulkan-dev mesa-vulkan-drivers
```

```bash
cargo xtask check                                    # architecture, style, standards,
                                                     # conformance, links, i18n, fmt,
                                                     # clippy and the test suite
cargo run --package etcharion-app                    # empty workspace
cargo run --package etcharion-app -- view <path>     # open a board or a source folder
cargo build --release -p etcharion-app               # binary at target/release/etcharion-app
```

`cargo xtask conformance --local --allow-missing` runs the conformance cases against the
built application, and `cargo xtask legacy` checks the frozen legacy corpus byte for byte.
Packaging is described in [docs/windows.md](docs/windows.md),
[docs/macos.md](docs/macos.md) and [docs/linux.md](docs/linux.md); the build scripts are
under `packaging/`.

If no window appears, read the startup log: `$XDG_STATE_HOME/etcharion/startup.log`
(usually `~/.local/state/etcharion/startup.log`) on Linux or
`%LOCALAPPDATA%\etcharion\startup.log` on Windows.

## Projects, keys and recovery

`.etchio` is an encrypted project container. Version 7 wraps the v6 ZIP payload
(manifest, sources, current board, panel, stencil, origins and layer types) in
XChaCha20-Poly1305 frames, so the file is not a readable ZIP and contains no
plaintext title, member name or source byte. Version 6 ZIP projects from older
builds are still read; a save writes the current version through a temporary
file and renames it into place, so a refused write leaves the previous project
intact.

- **Installation key.** Every save generates a fresh random project key and
  wraps it with a per-installation key stored outside the project folder:
  `%APPDATA%\etcharion\project.key` on Windows, or
  `$XDG_CONFIG_HOME/etcharion/project.key` (`~/.config/etcharion/project.key`)
  on Linux and macOS. The file is 32 random bytes with owner-only permissions
  (`0600` on Unix) and is created on the first save. A copied `.etchio` without
  that key cannot be decrypted; copying `project.key` to another installation
  opens the same projects there.
- **Program updates keep the key.** `project.key` lives in the user
  configuration folder, not in the program files, and the application never
  replaces an existing key. Installing a newer Etcharion version therefore
  keeps opening existing projects; container versions and key slots are read
  independently of the application version. Deleting the configuration folder,
  resetting the profile or moving the project to another PC without the key
  makes device-key projects unreadable.
- **Shared copy.** `File → Save a copy for sharing…` writes a password-only
  copy (password at least 8 characters, confirmed twice): the recipient opens
  it on any installation with `Password required`, and a wrong password can be
  retried. The copy contains no installation key. A forgotten password cannot
  be recovered.
- **Unprotected copy.** For a project that does not need protection, tick
  `Save without password` in the share card (or run
  `etcharion project share <file> -o <file> --plain` /
  `etcharion project write <source> -o <file> --unprotected`). The copy is a
  plain v6 ZIP `.etchio` with the same sources and editable documents, opens
  without a password or installation key, and can be read or edited by anyone.
  Ordinary saves and the default shared copy stay encrypted.
- **Recovery password.** `Preferences → Files → Recovery password` sets an
  optional password for ordinary saves on this installation. Only its
  Argon2id-derived wrapping key, salt and parameters are stored in
  `recovery.key` beside `project.key` (owner-only, `0600` on Unix); the
  password itself is never stored. While `recovery.key` exists, every ordinary
  save carries a second key slot, so the file opens on another PC or after
  losing `project.key` with the recovery password. Setting, changing or
  removing the password rewrites the open project; other existing projects
  keep their old slot until saved again. The recovery password is independent
  of the installation key: a forgotten recovery password cannot be recovered,
  and `recovery.key` together with the `.etchio` file is as sensitive as
  `project.key`.
- **Headless commands.** `etcharion project recovery status`,
  `project recovery set --password-file <file>`, `project recovery clear`,
  `project read <file> --password-file <file>` and `ETCHARION_PROJECT_PASSWORD_FILE`
  cover checking, setting and opening protected projects from scripts.

The full format, key-slot rules and limits are in
[docs/formats/project.md](docs/formats/project.md) and
[ADR 0019](docs/adr/0019-recovery-password-slot.md).

## Status

Current release [`0.1.2-2812`](https://github.com/YumiShiroma/Etcharion/releases/tag/v0.1.2-2812).
The core workflow — import, review, edit, DFM, panel,
stencil and export — works end to end and is covered by the repository gate. Stages and
measurements are recorded in [docs/roadmap.md](docs/roadmap.md) and
[docs/metrics-log.md](docs/metrics-log.md).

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

## Documentation

- [Documentation index](docs/README.md)
- [Architecture and crate boundaries](docs/architecture.md)
- [Project format, encryption, keys and recovery password](docs/formats/project.md)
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

## Support

The source code, issues and releases live at
[github.com/YumiShiroma/Etcharion](https://github.com/YumiShiroma/Etcharion).
Etcharion is maintained by one author. Two official ways to support it:

- **Monthly subscription — [Boosty](https://boosty.to/etcharion)** — ongoing
  support for development and releases.
- **One-off donation — [DaLink](https://dalink.to/etcharion)** — a single
  contribution.

The same links are in the application's **About** window under `Support the
author` and `One-off donation`.

## Contributing

Read [AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md). Every commit needs
a Signed-off-by line (git commit -s). Real customer fabrication data is never
committed; use a synthetic fixture or point the tests at a local file through
ETCHARION_FIXTURES.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE). The Etcharion name and logo are covered by
[TRADEMARK.md](TRADEMARK.md): forks are welcome, but they must not use the Etcharion
name or artwork.
