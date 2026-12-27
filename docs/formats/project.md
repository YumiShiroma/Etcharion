# Project format (`.etchio`)

A project file is an encrypted container. Version 7 wraps a v6 ZIP payload —
`project.json`, the fabrication sources and the current board geometry — in
XChaCha20-Poly1305 frames, so the file does not have a ZIP signature and no
title, member name, path or source byte is readable in a text editor or
archive tool. The payload's manifest names the source and board members; the
board is re-read from the stored members, with the sources kept verbatim
beside it. Plain v6 ZIP archives are still read for older projects.

Declared limits and what happens above them: [limits.md](limits.md).

## Version

**Read v6 and v7, write v7.**

- v7 is the outer encrypted container: a 104-byte header, 64 KiB AEAD frames
  and an authenticated terminal frame with the plaintext length. The header
  carries a random file key wrapped by the installation key, a random wrap
  nonce and the chunk-nonce prefix; it carries no project content.
- The payload inside a v7 container is the same v6 ZIP stream the previous
  writer produced, so the manifest layout, side-cars and stored documents below
  describe both formats. A plain v6 ZIP is read directly; there is no
  migration pass that edits a v6 file on disk.
- Compatibility is proven by a round trip — write, read back, compare the model —
  not by our own tests agreeing with themselves. The v6 payload is checked
  against the Python interop contract when read.
- Edited layers are stored under `board/` and listed in `board.layers`. This is
  additive: a reader that predates the extra members ignores them and still
  reads the sources, and an archive without them is read exactly as before.
- Details and threat model: [ADR 0018](../adr/0018-encrypted-project-container.md).

## Encryption and keys

The random 256-bit file key of each save is wrapped by one or both key slots of
container version 2 (version 1, a single device-key slot, is still read):

- **Device-key slot** wraps the file key with the per-installation key kept
  outside the project folder:
  - Windows: `%APPDATA%\etcharion\project.key`
  - Unix: `$XDG_CONFIG_HOME/etcharion/project.key`, or
    `~/.config/etcharion/project.key` when `XDG_CONFIG_HOME` is unset
  The key file is 32 random bytes and is created with owner-only permissions
  (`0600` on Unix) on the first save. It lives in the user configuration folder,
  not in the program folder, so installing a newer Etcharion version keeps the
  same key and opens every existing project. A `.etchio` file copied without
  that key cannot be decrypted; copying `project.key` to another installation
  lets it open the same projects.
- **Password slot** wraps the same file key with an Argon2id-derived key: a
  random 16-byte salt, 64 MiB of memory, three passes and one lane. The
  parameters are stored with the slot and bounded on read (8–256 MiB, 1–10
  passes, 1–4 lanes). A shared copy has only this slot, opens on any Etcharion
  installation with the password, and does not contain the password or the
  installation key. A forgotten password cannot be recovered.
- **Recovery slot** is a password slot added beside the device-key slot on
  ordinary saves when this installation has a recovery password set. The
  password is never stored: the installation keeps the Argon2id-derived
  wrapping key and its salt in `recovery.key` beside `project.key` (owner-only,
  `0600` on Unix). The password is set in `Preferences → Files → Recovery password`
  (or by `etcharion project recovery set`); setting it rewrites the open project
  and every later save keeps both slots. If this installation's `project.key` is
  lost or the file is moved to another PC, opening it with the recovery
  password works and saving re-creates a device-key slot on that PC. A
  forgotten recovery password is unrecoverable; removing it stops adding the
  slot to newly saved files, while older files keep their existing slot until
  they are saved again.

The file is authenticated end to end: a changed header, ciphertext byte, wrong
key or password, truncation or trailing data is reported as a damaged or
foreign project.

## Sharing a copy

`File → Save a copy for sharing…` opens the save card with password and
confirmation fields (at least 8 characters); the current project keeps its path
and edits, and the copy is written with the password slot only. The recipient
double-clicks the `.etchio` file, enters the password in the prompt and gets
the board, with every source, edit, panel and stencil document intact.

The share card also has `Save without password` (off by default): it writes an
**unprotected copy** as a plain v6 ZIP `.etchio` that anyone can open, inspect
or edit without a password. The copy keeps the same manifest, sources, board
edits, panel and stencil documents; only encryption is left out. Ordinary saves
and the default shared copy remain encrypted. From the CLI the same choices are
`etcharion project share <file> -o <file> --plain` and
`etcharion project write <source> -o <file> --unprotected`; `project share`
still requires `--password-file` unless `--plain` is given.

The password-protected shared copy is available from the CLI without putting the password in argv:

```bash
etcharion project share board.etchio -o shared.etchio --password-file pw.txt
etcharion project read shared.etchio --password-file pw.txt
```

The recovery password is managed headlessly with:

```bash
etcharion project share board.etchio -o plain.etchio --plain
etcharion project write board-dir -o plain.etchio --unprotected
etcharion project recovery status
etcharion project recovery set --password-file recovery.txt
etcharion project recovery clear
```

Headless readers accept `ETCHARION_PROJECT_PASSWORD_FILE` for a shared copy.
A wrong password, a missing password or a damaged file never opens a partial
project.

## What this build writes

```text
v7 header (magic, version, wrap nonce, wrapped file key, chunk prefix)
XChaCha20-Poly1305 frames of the v6 ZIP payload (64 KiB each)
terminal frame (plaintext length)
```

Inside that payload:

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
- `film` — the film-compensation note (`spec`, cumulative `applied` growth per copper layer and optional cumulative `scale_x_ppm` / `scale_y_ppm`), or null.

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

Outer v7 container:

| Part | Contents |
| --- | --- |
| Header | format magic/version, wrap method, random wrap nonce, wrapped 256-bit file key, random chunk-nonce prefix; no project names or paths |
| Data frames | authenticated ciphertext of 64 KiB plaintext chunks |
| Terminal frame | authenticated plaintext length; a missing or changed trailer is refused |

Decrypted payload:

| Member | Contents |
| --- | --- |
| `project.json` | format version, title, view, source and board layer entries, board semantics |
| `board/…` | current geometry, one Gerber or Excellon member per layer |
| `etcharion/layer_types.json` | exact layer-type side-car |
| `panel/…`, `stencil/…` | stored derived documents, when present |
| source members | original Gerber, Excellon and other source bytes |

## Versioning

The manifest of the inner payload is version 6; version 7 is the encrypted
container around it. This build writes container version 1 with wrap method 1
(installation key), reads plain v6 ZIP files and container v7 files, and rejects
a foreign manifest, another container version or unknown wrap method with a
specific error. There are no in-place migrations in this build. A broken archive
is an error with a member name and a reason, never a best-effort parse.

## Testing

- Round trip inside Rust: write, read, compare counts and geometry.
- The written file starts with the v7 container magic and contains none of the
  plaintext markers (`project.json`, the title, layer or source names, `PK`).
- Wrong device key, changed header fields, changed ciphertext, truncation and a
  trailing byte are refused by the container tests.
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
