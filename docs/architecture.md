# Architecture

Etcharion separates the fabrication model from input formats, from operations and
from presentation. The canonical model is format-independent; adapters own all
third-party parsing; the UI consumes the model and is never a source of truth.

## Data flow

```text
Gerber / Excellon / ODB++ / IPC-2581 / .etcharion
        |
        v
gerber, excellon, odbpp, ipc2581, project      parse and normalise
        |
        v
model                                          integer-nanometre board
        |
        +--> columnar      columnar layers, copy-on-write slices
        +--> geom          booleans, offsets, tessellation, arcs
        +--> ops           editing commands, panelization, stencils
        +--> dfm           rule engine and reports
        +--> netlist       connectivity extraction and IPC-D-356
        +--> diff          revision comparison
        |
        +--> cli           headless commands
        +--> render        wgpu batches, tiles, LOD
        +--> ui            egui shell
```

## Crate graph

```text
model <- geom <- {gerber, excellon, odbpp, ipc2581} <- ops
      <- dfm/netlist/diff <- project <- cli
model <- columnar <- render <- ui <- app
```

Read `a <- b` as "b depends on a". The graph is enforced by
`cargo xtask check-arch`, which walks `cargo metadata` and fails on any edge that
is not in the table below.

| Crate | May depend on |
|---|---|
| `etcharion-model` | — |
| `etcharion-geom` | model |
| `etcharion-gerber` | model, geom |
| `etcharion-excellon` | model, geom |
| `etcharion-odbpp` | model, geom |
| `etcharion-ipc2581` | model, geom |
| `etcharion-columnar` | model |
| `etcharion-ops` | model, geom, columnar, gerber, excellon, odbpp, ipc2581 |
| `etcharion-dfm` | model, geom, columnar, ops |
| `etcharion-netlist` | model, geom, columnar, ops |
| `etcharion-diff` | model, geom, columnar, ops |
| `etcharion-project` | model, geom, columnar, gerber, excellon, odbpp, ipc2581, ops, dfm, netlist, diff |
| `etcharion-render` | model, geom, columnar |
| `etcharion-i18n` | — |
| `etcharion-ui` | model, geom, columnar, ops, dfm, netlist, diff, project, render, i18n |
| `etcharion-cli` | model, geom, columnar, ops, dfm, netlist, diff, project |
| `etcharion-app` | every product crate |

## The allowed set is a ceiling

A row lists what a crate *may* depend on, not what it must. Every extra edge
costs compile time, couples two release rhythms and widens the blast radius of a
refactor. Add an edge only when the alternative is worse, and change the table
and `xtask` in the same commit.

## Why these boundaries

- **`model` depends on nothing.** It is reused by the CLI, by tests and by the
  comparator that checks a Rust-written project against the Python oracle. Any
  dependency here leaks into all of them.
- **Parsers do not know about operations.** A Gerber reader that can launch a
  boolean operation has stopped being a parser. `project` is the only crate that
  knows every format, because it has to write and read archives.
- **`render` does not know about `ops`.** Drawing is a projection of the model,
  not a participant in editing. Overlays arrive as plain data from `ui`.
- **`ui` never depends on a parser.** Loading goes through `project`, which
  decides which adapter to call. That keeps the GUI honest when a new format
  arrives and keeps parser changes out of UI review.
- **`i18n` depends on nothing** so that every layer, including `model`'s future
  error messages, may use it without a cycle.

## Format adapters

Each adapter converts into the canonical model and never leaks source-library
types upward. Auto detection recognises an ODB++ `matrix/matrix` first, then an
IPC-2581 root element, and otherwise falls back to Gerber/Excellon suffix rules.
A mismatch between a forced type and the detected type is an error, not a guess.

## Where state lives

There is no global mutable state. The document is owned by the application,
immutable layer snapshots are handed to worker threads as `Arc`, and the
renderer owns the GPU state. Settings are a single versioned struct loaded from
the XDG configuration directory.

## Enforcing it

```bash
cargo xtask check-arch
```

The task prints the crate count and edge count on success, and every violation on
failure. It runs in CI on every push.
