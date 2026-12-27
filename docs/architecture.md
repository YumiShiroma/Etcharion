# Architecture

Etcharion separates the fabrication model from input formats, from operations and
from presentation. The canonical model is format-independent; adapters own all
third-party parsing; the UI consumes the model and is never a source of truth.

## Data flow

```text
Gerber / Excellon / ODB++ / IPC-2581 / DXF / .etchio
        |
        v
gerber, excellon, odbpp, ipc2581, dxf, project parse and normalise
        |
        v
model                                          integer-nanometre board
        |
        +--> geom          booleans, offsets, tessellation, arcs
        +--> ops           editing commands, panelization, stencils
        +--> dfm           rule engine and reports
        +--> netlist       connectivity extraction and IPC-D-356
        +--> diff          revision comparison
        |
        +--> render        wgpu batches, LOD, glyph atlas
        +--> ui            egui shell
```

## Crate graph

```text
model <- geom <- ops
model <- {gerber, excellon, odbpp, ipc2581, dxf}
model <- {dfm, netlist, diff}
{model, geom, gerber, excellon, ops, dfm, netlist} <- project <- ui <- app
model <- render <- ui
ui <- update
```

Read `a <- b` as "b depends on a". The graph is enforced by
`cargo xtask check-arch`, which walks `cargo metadata` and fails on any edge that
is not in the table below.

| Crate | May depend on |
| --- | --- |
| `etcharion-model` | — |
| `etcharion-geom` | model |
| `etcharion-gerber` | model, geom |
| `etcharion-excellon` | model |
| `etcharion-odbpp` | model |
| `etcharion-ipc2581` | model |
| `etcharion-ops` | model, geom |
| `etcharion-dfm` | model, netlist |
| `etcharion-netlist` | model |
| `etcharion-diff` | model |
| `etcharion-dxf` | model |
| `etcharion-project` | model, geom, gerber, excellon, ops, dfm, netlist |
| `etcharion-render` | model |
| `etcharion-i18n` | — |
| `etcharion-update` | — |
| `etcharion-ui` | model, ops, dfm, netlist, project, render, i18n, update |
| `etcharion-app` | every product crate |

## The allowed set is a ceiling

A row lists what a crate *may* depend on, not what it must. Every extra edge
costs compile time, couples two release rhythms and widens the blast radius of a
refactor. Add an edge only when the alternative is worse, and change the table
and `xtask` in the same commit.

## Why these boundaries

- **`model` depends on nothing.** It is reused by the CLI, by tests and by the
  frozen-corpus comparator. Any dependency here leaks into all of them.
- **Parsers do not know about operations.** A Gerber reader that can launch a
  boolean operation has stopped being a parser. `project` owns the `.etchio`
  archive and the source records it bundles; format dispatch for a path lives
  in `etcharion-app`, which implements the open hook the UI calls.
- **`render` does not know about `ops`.** Drawing is a projection of the model,
  not a participant in editing. Overlays arrive as plain data from `ui`.
- **`ui` never depends on a parser.** Loading goes through the `OpenHook`
  implemented by `etcharion-app`, which decides which adapter to call and hands
  the UI a board, a name and its sources. That keeps the GUI honest when a new
  format arrives and keeps parser changes out of UI review.
- **`i18n` depends on nothing** so the UI, the application and the guide can
  share one string catalogue without a cycle.

## Format adapters

Each adapter converts into the canonical model and never leaks source-library
types upward. For a path the application loader recognises a `.etchio` project
by extension, an ODB++ job from its `matrix/matrix` or archive, an IPC-2581
root element and a DXF file by extension, or a folder containing one DXF,
before falling back to Gerber/Excellon content and suffix rules. The Import
type card only narrows what the dialog offers; the loader still detects the
actual format from the file bytes.

## Standards and conformance

`standards/` holds fabrication requirements as data (identifier, limit, unit,
source), and `conformance/` holds the cases that exercise them. Neither is
compiled into the product: the DFM profiles carry a `requirements` map that
`cargo xtask standards` checks against the directory, so a profile number
cannot drift from its citation. The reasoning is in ADR 0007; the coverage
matrix is generated from the same data.

## Where state lives

There is no global mutable state. The document is owned by the application,
immutable layer snapshots are handed to worker threads as `Arc`, and the
renderer owns the GPU state. Settings are a single versioned struct loaded from
the platform configuration directory (`$XDG_CONFIG_HOME` on Unix,
`%APPDATA%` on Windows).

## Enforcing it

```bash
cargo xtask check
```

The aggregate task runs the architecture walk, the code-shape ratchet, the
translation check, `fmt`, `clippy -D warnings` and the tests. In CI the same
gates are separate steps, so a failure names itself.

`check-arch` prints the crate count and edge count on success, and every
violation on failure.

## Code shape

A file that outgrows a screen and a function that outgrows a page are how this
tree lost its shape once already. `cargo xtask check-style` enforces three
limits — 120 lines per function, 1 000 lines per file, nesting depth 7 — against
`xtask/style-baseline.txt`.

The baseline is a ratchet: current offenders are listed with their size, a
listed item may not grow, and the check fails when an item shrank but the
baseline was not lowered. New code cannot be added to the baseline; it is
decomposed instead.
