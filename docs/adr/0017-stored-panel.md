# 0017. Store the built panel as a board

Status: accepted
Date: 2026-12-05

## Context

ADR [0010](0010-panel-in-project.md) kept the panel as its `PanelSpec` and
rebuilt it from the source on open. That kept the archive small and the panel
always consistent with the saved source, but it made the panelization algorithm
part of the archive's meaning: a later change to the algorithm would change how
an old project's panel looks. The owner asked for the panel to reopen as the
array that was built, the same way the stencil job now reopens its own copy.

## Decision

Write the built panel layers into the archive beside the board and the
specification:

- `panel/` members carry the array's layers, and `panel/layer_types.json` keeps
  the types and colours the version 6 manifest cannot.
- `panel` in the manifest names those members and carries the origins, the
  library, and the `PanelSummary` / `PanelMetrics` frozen with the build, so the
  settings card reads the same numbers after a restart.
- The reader prefers that block; an archive written before it still rebuilds the
  panel from `board.panel_spec` exactly as ADR 0010 did.
- The source revision check stays for the session: editing the source marks the
  stored panel stale, and Build replaces the stored array.

The specification remains in the archive because Build and the settings card
need a recipe, not just a result.

## Consequences

Reopening a project no longer depends on the panelizer producing the same array,
and a panel edited before saving reopens with those edits. The panel is a board
like the source: the board tools edit it, its undo stack is its own, and Build
is the one command that replaces it. The archive grows by
the panel's size; a large array can add hundreds of megabytes. A panel that was
built from an older source and saved without a Build now reopens stale relative
to the source, which is the honest answer; the panel is a document, not a live
projection. The stencil job follows the same rule, so the two derived documents
behave the same way.
