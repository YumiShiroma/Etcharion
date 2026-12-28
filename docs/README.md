# Documentation

| Page | What it answers |
| --- | --- |
| [architecture.md](architecture.md) | What the crates are, what may depend on what, and who enforces it |
| [geometry.md](geometry.md) | Which units are canonical, which invariants hold, how determinism is guaranteed |
| [render.md](render.md) | How the board is drawn, how the GPU is chosen, what the frame budget is |
| [roadmap.md](roadmap.md) | What each `0.0.x` stage delivers and how it is accepted |
| [legacy-parity.md](legacy-parity.md) | The frozen corpus, how to change it on purpose, what it does not prove |
| [conformance.md](conformance.md) | Generated matrix: every requirement, its source and the case that proves it |
| [benchmarks.md](benchmarks.md) | Curated measurements with their environment |
| [metrics-log.md](metrics-log.md) | Append-only history of every measured number, for before-and-after |
| [dfm.md](dfm.md) | Rule engine, streams and reports |
| [dfm-guide.md](dfm-guide.md) | A practical guide to reading and repairing DFM findings ([по-русски](dfm-guide.ru.md)) |
| [help-guide.md](help-guide.md) | The first-run guide the Help window carries (Russian) |
| [netlist.md](netlist.md) | Connectivity extraction from copper geometry |
| [diff.md](diff.md) | Comparing two revisions of a board |
| [stackup.md](stackup.md) | Physical layer stack, materials and validation |
| [cam-plan.md](cam-plan.md) | Owner-approved engineering plan for clearance-aware CAM edits, NC preparation and panel/HDI growth (plan, not current behaviour) |
| [film.md](film.md) | Film compensation: etch growth, film scale and what they do to board geometry |
| [libraries.md](libraries.md) | Reusable apertures, footprints, stencils and symbols |
| [stencil.md](stencil.md) | The stencil document, frames, fiducials, openings and export |
| [automation.md](automation.md) | JSON recipes that run the pipeline headlessly |
| [api.md](api.md) | The public Rust crate surface, conventions and examples |
| [shell.md](shell.md) | Modes, overlay panels, layout persistence and keys |
| [updates.md](updates.md) | The opt-in update helper, its cache and privacy boundary |
| [windows.md](windows.md) | The Windows x64 build: cross-compilation, GPU backend, settings, installer |
| [macos.md](macos.md) | The macOS arm64 build: Metal backend, app bundle, Gatekeeper, state paths |
| [linux.md](linux.md) | Linux packages: tar.gz, deb, rpm, Arch/AUR, AppImage and Flatpak |
| [icons.md](icons.md) | The `.zip` icon pack: manifest, keys, refusal rules and where it lives |
| [panelization.md](panelization.md) | Panel specification and fabrication features |
| [security-queue.md](security-queue.md) | Untrusted input, archives and the robustness checklist |
| [formats/project.md](formats/project.md) | The encrypted `.etchio` project container, keys, sharing and recovery password |
| [formats/](formats/) | What must round-trip for each input format |
| [adr/](adr/) | Irreversible decisions and their consequences |

Rules for writing here: a page describes the current design, not a plan; a plan
belongs to the roadmap. When behaviour and a page disagree, the page is wrong.

Last complete review against the tree: 2026-12-22.
