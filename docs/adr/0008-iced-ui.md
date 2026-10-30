# 0008. Move the interface from egui to iced

Status: accepted
Date: 2026-10-30

## Context

The interface is built on `egui` 0.36 and `eframe`. The board is a custom `wgpu`
paint callback inside the same render pass as the panels; the grid, the origin
markers and the hit testing are egui shapes.

One defect survived several fixes: during a vertical pan the `Space origin`
marker and the board did not move together. The camera changed, the marker
followed it, and the board did not follow at the same rate. The grid, the
markers, the picking and the board now share one `view::View` transform
(0.0.87), which proved the arithmetic is consistent; the remaining divergence is
inside the egui/eframe callback integration, and it has not been isolated.

The owner has decided to move the interface to `iced`. This ADR records that
decision and the consequences; it does not claim that the toolkit caused the
defect.

## Constraint: wgpu versions

`iced` 0.14 (current stable) depends on `wgpu` **27.0.1**. `etcharion-render`
depends on `wgpu` **30.0.1**. wgpu types are not interchangeable between
versions: a device from one cannot create pipelines or buffers for the other.

iced's custom shader widget renders with iced's own device, so the renderer must
use the same wgpu version as iced unless the window is split into two surfaces,
which is not supported. The migration therefore starts with a `wgpu` downgrade
in `etcharion-render`, not with UI code.

Waiting for iced to adopt wgpu 30 is not a schedule; the version is pinned by the
0.14 release.

## Decision

1. Downgrade `etcharion-render` (and `etcharion-ui`) from wgpu 30 to wgpu 27,
   keeping the existing pipelines, picking and camera behaviour. This is the
   prerequisite and is verifiable on its own: the app must render every fixture
   and pass the frame benchmark before UI work starts.
2. Build an `iced` shell beside the egui one: window, top bar, status bar and the
   board as a custom shader widget. The canvas uses `view::View` and the same
   `BoardGpu` data.
3. Move panels, dialogs, menus, shortcuts, layout persistence and i18n in
   stages. Each stage keeps the egui shell runnable.
4. Rewrite the widget tests against iced's test surface; snapshots are
   regenerated with the same PNG baselines where the geometry is unchanged.
5. Remove egui, eframe and egui_kittest only when the iced shell reaches parity
   on the acceptance list below.

## Acceptance

- `cargo xtask check`, conformance and legacy gates unchanged.
- The same fixtures open; object counts, DFM results and hit testing match the
  egui build.
- A vertical pan moves the board, the grid and the `Space origin` marker by the
  same screen delta; a test covers it.
- 60 FPS at 1080p on OpenAir-Max, no worse than the recorded egui frame budget.
- The layout file and project archive remain compatible.

## Consequences

- Two UI toolkits coexist for the duration; the workspace grows temporarily.
- The renderer's wgpu downgrade touches adapters, surface setup, pipelines and
  benchmarks, and may change driver behaviour.
- The egui-specific tests (widgets, snapshots) are rewritten, not ported.
- The `View` transform from 0.0.87 is toolkit-independent and is reused.

## Alternatives considered

- **Stay on egui and keep debugging the callback.** Cheapest, but the owner has
  lost confidence in the toolkit; the decision is theirs, not a measurement.
- **Wait for iced to move to wgpu 30.** No date; blocks the work indefinitely.
- **Write a custom immediate-mode GUI on wgpu.** Maximum control, months of work
  for menus, text editing, accessibility and dialogs; rejected.
