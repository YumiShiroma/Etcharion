# 0010. Persist the panel as a specification, not as layers

Status: superseded by [0017](0017-stored-panel.md)
Date: 2026-11-09

## Context

A panel is a derived document: the source board plus a `PanelSpec` produce the
array, rails, fiducials, V-cuts, tabs and their layers. The spec is already kept
in `Layout`, so it survives a restart, but it is not part of the project archive.
Reopening a saved project therefore gives the source board and no panel, even
though the manifest has carried `panel_spec` and `panel_source` placeholders
since version 6.

Saving the panel itself is possible, but it duplicates the source in the archive,
and the two copies can drift: an edit to the source after the build would leave a
panel that no longer matches it. The archive already has a revision counter for
exactly this kind of comparison inside a session.

## Options

| Option | Cost |
| --- | --- |
| Store the built panel layers | Exact reproduction, but the archive grows by the panel size and the copy can drift from the source |
| Store only the spec, rebuild on open | Small, always consistent with the saved source, but a future change to the panel algorithm changes an old project's panel |
| Store the spec and a fingerprint of the source | Detects drift explicitly, at the cost of hashing the board and a new rule for what to do when it differs |

## Decision

Store the **specification** in `board.panel_spec` and rebuild the panel when the
archive is opened. `board.panel_source` stays `null` until a source fingerprint
is needed; the field is reserved and already part of version 6.

- The writer serialises `PanelSpec` from the layout that saved the project, and
  keeps the key in the manifest instead of replacing the whole `board` object.
- The reader returns the spec next to the board. The UI builds the panel from
  the loaded source and spec on open, using the same `panelize` call as the
  Build button, and parks it as the panel document.
- The built panel layers and paste generated into a panel are not stored: the
  first is derived, and paste belongs to the document that owns the paste
  layers. The panel camera is a local view preference and lives in `Layout`, not
  in the archive.
- Version 6 is unchanged. An archive with `panel_spec: null` opens without a
  panel, exactly as before.

## Consequences

A reopened panel is always the panel of the source in the same archive, so it
cannot be stale on open. Its camera comes from the local layout: opening the
same project on another machine starts the panel at the fitted view. After opening, the existing revision check marks it
stale when the source is edited, and Build refreshes it. The archive stays
small and the format keeps its reserved fields.

The accepted trade-off is that the panel algorithm is part of the archive's
meaning: changing panelization changes how an old project's panel looks. That is
consistent with the rest of the derived UI — the panel has never been a document
the user edits.
