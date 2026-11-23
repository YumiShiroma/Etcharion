# Project format (`.etcharion`)

A project archive is a ZIP containing `project.json` plus the fabrication
sources. The manifest lists every member; geometry is re-read from those members.

Declared limits and what happens above them: [limits.md](limits.md).

## Decision for 0.0.x

**Read v6, write v6, with an optional geometry copy (ADR 0006).**

- v6 is the version this project writes and reads.
- Compatibility is proven by a round trip — write, read back, compare the model —
  not by our own tests agreeing with themselves.
- Edited layers are stored under `board/` and listed in `board.layers`. This is
  additive: a reader that predates the extra members ignores them and still
  reads the sources, and an archive without them is read exactly as before.
- v7 is only considered at 0.1.0, and only if a field genuinely cannot be
  expressed in v6.

Changing the format requires an ADR.

## What this build writes

```text
project.json
gerbers/<original file name>.gbr|.gtl|.gbl|...
drills/<original file name>.drl
board/<index>-<layer name>.gbr|.drl     # edited geometry, optional
```

The source members are the **original source bytes**, copied verbatim. The
`board/` members are the layers regenerated from the current model, so an edit
survives a save. `read` uses `board/` when it is present and the sources
otherwise; the sources stay because older readers use them.

The consequence of keeping both is deliberate and worth stating:

- an archive written here reopens with the edited geometry, and the sources still
  describe the board as it was imported;
- the regenerated members went through our writer, so arcs are polylines and
  aperture codes are reassigned;
- an archive without `board/` is read from the sources exactly as before.

Both are valid v6.

The manifest carries the fields the reader needs: `format`, `version`, `title`,
`view`, one `layers` entry per artwork file with `path`, `name`, `kind`, `side`
and `index: null`, one `drills` entry per drill file with `nc_role`, and a
`board` section whose arrays are empty. Net, stackup, component and library
semantics are not written yet; they land with the model that holds them.

## Interop check

The acceptance is a round trip on the Arduino Mega fixture:

```bash
etcharion-app project write <board-dir> -o /tmp/mega.etcharion
etcharion-app project read /tmp/mega.etcharion
```

The written archive reopens with 19 members and their layer kinds and sides, and
the model it produces matches the loaded board. The board-D archive is the same
check at production size: 958,957 objects written and read back.

## Contents

| Member | Contents |
|---|---|
| `manifest.json` | format version, title, view, layer and drill entries, board semantics |

## Migration

Every older version migrates on load. A migration is a pure function from the old
manifest to the new one, covered by a fixture per version. A broken archive is an
error with a member name and a reason, never a best-effort parse.

## Testing

- Round trip inside Rust: write, read, compare counts.
- A foreign manifest and a future version are rejected with a specific error.
- Drill members become drill layers.
- The round-trip check above, on the Arduino Mega and board-D fixtures.

## Components

The manifest's `board.components` array carries reference, part, side,
position in nanometres, rotation, attributes and pins with their nets. This is
the payload shape a project written here keeps for all 204 OpenAir-Max
components and their pins.

A package import (ODB++, IPC-2581) has no Gerber members to archive. `project
write` normalises the loaded board back to Gerber/Excellon members first, then
writes the manifest, so a package round-trips through the project format.
