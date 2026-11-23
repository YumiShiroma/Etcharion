# 0009. Defer the iced migration

Status: accepted
Date: 2026-10-30

## Context

ADR 0008 accepted a move from egui to iced, motivated by a defect where the
board and the `Space origin` marker separated during a vertical pan. A branch
(`feat/iced`, worktree `../Etcharion-iced`) started the migration:

- renderer moved to wgpu 27, the version iced 0.14 uses;
- an iced shell draws the board with `BoardGpu` as a shader widget;
- grid and origin markers were an iced canvas over that widget;
- pan, zoom and click-to-pick worked.

The same separation of layers reproduced in the iced shell: the board is a wgpu
primitive, the grid and markers were a 2D canvas. That pointed at the split, not
at egui.

Commit `8413d99` on master then moved the grid and the origin marker **into the
board's wgpu pass** (`BoardGpu::set_grid`). With one camera and one render pass,
the pan is synchronous; the owner confirmed the board and the marker move
together.

## Decision

Pause the iced migration. Keep the branch and its history; do not merge it.
Resume when the interface work in the main branch is finished, or earlier if a
concrete limitation of egui blocks a feature.

The branch is a patch set, not a dependency: master does not reference it. If it
is resumed, rebase onto master; the `view::View` transform and the wgpu grid are
toolkit-independent and are reused.

## Consequences

- The interface stays on egui 0.36 / wgpu 30 for now.
- The `feat/iced` branch is red by design: the egui crates in it still expect
  wgpu 30, and it must be brought to a green build before any merge.
- The reminder lives in `docs/backlog.md` (#22) and in this ADR. A closed UI list
  without that line would lose the branch.

> Note (2026-11-23): `docs/backlog.md` now lives in the private
> `etcharion-internal` repository. This ADR is not otherwise edited; the decision
> above stands, and the planning files it names are no longer in the public tree.

## Resume criteria

1. The UI items in `docs/backlog.md` that touch the shell and panels are closed.
2. The branch builds and passes `cargo xtask check` with iced and without egui.
3. The iced shell reproduces the acceptance list of ADR 0008, including the
   single-pass grid and origin markers.
