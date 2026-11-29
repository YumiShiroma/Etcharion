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
`board` section whose arrays are empty. Net values are written only when they
are known (see below); stackup, component and library semantics are not written
yet; they land with the model that holds them.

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

## Per-net voltage

`board.net_voltages` is an object beside `board.object_nets`: the key is the
`.N` net name the artwork states, the value is its peak voltage in volts. It is
optional. An archive written by an older build has no object and reads as an
empty map; a reader that predates it ignores the field it does not know. That is
why `VERSION` in `crates/project/src/lib.rs` stays 6: the field is additive and
absent means "no net states a voltage", not "zero volts". The full argument is
[ADR 0015](../adr/0015-per-net-voltage.md).

A present value must be a positive, finite number. Zero and a negative value are
refused with a manifest error naming the net, and the archive does not load;
ground is represented by leaving the entry out. The DFM rule treats an unmapped
side as ground when the other side is known, and falls back to the profile's
`voltage_v` only when neither side is mapped.

A package import (ODB++, IPC-2581) has no Gerber members to archive. `project
write` normalises the loaded board back to Gerber/Excellon members first, then
writes the manifest, so a package round-trips through the project format.

## Origins

`board.origins` carries `space`, `grid`, `film_box`, `panel_array` and
`stencil`, each a pair of nanometres or `null`. The three optional origins and
the stencil datum are written as `null` when they are not set. `grid`,
`film_box` and `panel_array` are derived from `space` while null; `stencil` is
independent: a null there means the stencil job still reads from `space`, and
setting it never moves `space`. A version 6 archive written before the key
existed has no `stencil`, reads as absent and needs no migration. The full
argument is [ADR 0016](../adr/0016-stencil-origin.md).
