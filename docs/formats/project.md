# Project format (`.etcharion`)

A project archive is a ZIP containing `project.json` plus the fabrication
sources. The manifest lists every member; geometry is re-read from those members,
exactly as the reference loader does.

Declared limits and what happens above them: [limits.md](limits.md).

## Decision for 0.0.x

**Read v6, write v6, with an optional geometry copy (ADR 0006).**

- v6 is the version the Python oracle produces and consumes.
- Compatibility is proven by the oracle opening a Rust-written archive, not by
  our own tests agreeing with themselves.
- Edited layers are stored under `board/` and listed in `board.layers`. This is
  additive: the oracle ignores the extra members and still reads the sources,
  and an archive without them is read exactly as before.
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
otherwise; the sources are still there because the oracle needs them.

The consequence of keeping both is deliberate and worth stating:

- a Rust-written archive opens in the oracle and produces the same board,
  because the oracle re-parses the members;
- a Python-written archive stores regenerated members, so reading it in Rust
  yields object counts that come from the Python writer, not from the originals;
- an archive written here reopens with the edited geometry, but that geometry
  went through our writer, so arcs are polylines and aperture codes are
  reassigned.

Both are valid v6.

The manifest carries the fields the reference reader needs: `format`, `version`,
`title`, `view`, one `layers` entry per artwork file with `path`, `name`, `kind`,
`side` and `index: null`, one `drills` entry per drill file with `nc_role`, and a
`board` section whose arrays are empty. Net, stackup, component and library
semantics are not written yet; they land with the model that holds them.

## Interop check

The acceptance for 0.0.3 is a round trip through the Python implementation at
commit `449d622`:

```bash
# Rust writes, the oracle reads
etcharion-app project write <board-dir> -o /tmp/mega.etcharion
etcharion-cli debris /tmp/mega.etcharion --json

# The oracle writes, Rust reads
python -c "from etcharion.api.board import open_board; \
           from etcharion.io.project import save_project; \
           save_project('/tmp/mega-python.etcharion', open_board('<board-dir>'))"
etcharion-app project read /tmp/mega-python.etcharion
```

Both directions were run on the Arduino Mega fixture: the oracle analysed the
Rust archive without complaint, and Rust listed the 19 members of the Python
archive with their layer kinds and sides.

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
- The interop check above, run by hand until the parity corpus is automated.

## Components

The manifest's `board.components` array carries reference, part, side,
position in nanometres, rotation, attributes and pins with their nets. This is
the reference payload shape: the Python oracle reads a project written here with
all 204 OpenAir-Max components and their pins.

A package import (ODB++, IPC-2581) has no Gerber members to archive. `project
write` normalises the loaded board back to Gerber/Excellon members first, then
writes the manifest, so a package round-trips through the project format.
