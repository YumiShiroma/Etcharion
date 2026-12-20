# Project format (`.etchio`)

A project archive is a ZIP containing `project.json` plus the fabrication
sources and the current board geometry. The manifest names the source and board
members; the board is re-read from the stored members, with the sources kept
verbatim beside it.

Declared limits and what happens above them: [limits.md](limits.md).

## Version

**Read v6, write v6, with an optional geometry copy (ADR 0006).**

- v6 is the version this project writes and reads.
- Compatibility is proven by a round trip — write, read back, compare the model —
  not by our own tests agreeing with themselves.
- Edited layers are stored under `board/` and listed in `board.layers`. This is
  additive: a reader that predates the extra members ignores them and still
  reads the sources, and an archive without them is read exactly as before.
Changing the format requires an ADR.

## What this build writes

```text
project.json
gerbers/<original source name>            # original source bytes, when present
drills/<original source name>
board/000-<layer name>.gbr|.drl           # current board geometry
etcharion/layer_types.json                # exact LayerType choices
panel/000-<layer name>.gbr|.drl           # stored built panel, when present
panel/layer_types.json
stencil/000-<layer name>.gbr|.drl         # stored stencil copy, when present
stencil/layer_types.json
```

The source members under `layers`/`drills` are the **original source bytes**,
copied verbatim. The `board/` members are the layers regenerated from the
current model, so an edit survives a save; `board.layers` names every one with
its path, layer name, kind and side. `read` uses `board/` when it is present and
the sources otherwise; the sources stay because older readers use them.

The consequence of keeping both is deliberate and worth stating:

- an archive written here reopens with the edited geometry, and the sources still
  describe the board as it was imported;
- the regenerated members went through our writer, so aperture codes are
  reassigned and an arc keeps its hint as `G02`/`G03` while its samples fit the
  circle, falling back to `G01` chords otherwise;
- an archive without `board/` is read from the sources exactly as before.

Both are valid v6.

The manifest carries `format`, `version`, `title`, `view`, the source `layers`
and `drills` entries, and a `board` object with:

- `layers` — the regenerated board members;
- `components` — placed parts with `refdes`, `part`, `side`, `position_nm`,
  `rotation_deg`, `attributes` and `pins` (number, net and position);
- `stackup` — the physical stackup rows;
- `origins` — `space`, `grid`, `film_box`, `panel_array` and `stencil`;
- `net_voltages` — the optional per-net voltage map;
- `panel_spec` — the panel specification, or null;
- `film` — the film-compensation note, or null.

`etcharion/layer_types.json` is an unreferenced side-car for the 44 reference
layer types the v6 manifest cannot distinguish; a reader that does not know it
still opens the archive. The top-level `library` array stores the project's
library items.

When a built panel or a stencil document is present, the archive also has a
`panel` or `stencil` object with its own `layers`, `origins` and `library` (and
the panel's frozen `summary` and `metrics`). Their members live under
`panel/` and `stencil/` with matching side-cars. A damaged panel or stencil
block is dropped without losing the source board.

## Interop check

The acceptance is a round trip on the Arduino Mega fixture:

```bash
etcharion-app project write <board-dir> -o /tmp/mega.etchio
etcharion-app project read /tmp/mega.etchio
```

The written archive reopens with its source members, the regenerated board
members, components and layer kinds and sides, and the model it produces
matches the loaded board. The board-D archive is the same check at production
size: 958,957 objects written and read back.

## Contents

| Member | Contents |
| --- | --- |
| `project.json` | format version, title, view, source and board layer entries, board semantics |
| `board/…` | current geometry, one Gerber or Excellon member per layer |
| `etcharion/layer_types.json` | exact layer-type side-car |
| `panel/…`, `stencil/…` | stored derived documents, when present |
| source members | original Gerber, Excellon and other source bytes |

## Versioning

Only version 6 is read and written. A foreign manifest or any other version is
rejected with a specific error; there are no in-place migrations in this build.
A broken archive is an error with a member name and a reason, never a
best-effort parse.

## Testing

- Round trip inside Rust: write, read, compare counts and geometry.
- A foreign manifest and a future version are rejected with a specific error.
- Drill members become drill layers.
- Stored panel, stencil copy and side-cars survive a round trip.
- The round-trip check above, on the Arduino Mega and board-D fixtures.

## Components

The manifest's `board.components` array carries reference, part value, side,
position in nanometres, rotation, attributes and pins with their nets. This is
the payload shape a project written here keeps for all 204 OpenAir-Max
components and their pins.

## Per-net voltage

`board.net_voltages` is an object beside the object nets: the key is the `.N`
net name the artwork states, the value is its peak voltage in volts. It is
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

## Stored panel and stencil

`board.panel_spec` keeps the specification beside the source board. The built
array itself is written under `panel/` as a board document with its own layers,
origins, library, summary and metrics, so reopening shows the panel as saved.
An archive written before stored panels still rebuilds the panel from the
specification. The full argument is [ADR 0017](../adr/0017-stored-panel.md).
The stencil copy has the same document layout under `stencil/`, including its
own origins and library.
