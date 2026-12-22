# Declared limits

A file is untrusted input. This page lists the maximum each reader enforces, the
error it returns above it, and the code path that decides. A limit above is an
error, never a silently truncated file, unless the entry says the reader is
lenient about that field and names what it skips.

Two limits are shared by every format:

| Limit | Value | Above it |
| --- | ---: | --- |
| Document size for a JSON file | 1 MiB | `JsonError::TooLarge` |
| Nesting depth for a JSON file | 64 | `JsonError::TooDeep` |

`crates/model/src/json.rs` (`MAX_BYTES`, `MAX_DEPTH`, `check_bytes`,
`check_depth`) enforces both before `serde_json` sees the bytes. The check is
iterative, so the guard itself cannot overflow the stack. This covers
`layout.json`, the aperture library, the recipe, the DFM profile and its
waivers, settings written by hand, and the project manifest.

## Gerber

Implemented in `crates/gerber`.

| Limit | Value | Above it |
| --- | ---: | --- |
| Empty input | 0 bytes | `GerberError::Empty` |
| Polygon aperture vertices (`P`) | 4 096 | `GerberError::Limit`, `what = "polygon vertices"` |
| Macro polygon vertices | 4 096 | `GerberError::Limit`, `what = "macro polygon vertices"` |
| Macro expression nesting | 32 | `GerberError::Limit`, `what = "macro expression depth"` |
| Macro expression operator nodes | 256 | `GerberError::Limit`, `what = "macro expression nodes"` |
| Step-and-repeat per axis | 1 000 | `GerberError::Limit`, `what = "step-and-repeat copies"` |
| Step-and-repeat total copies | 1 000 000 | `GerberError::Limit`, `what = "step-and-repeat copies"` |
| Objects after `SR`/`AB` amplification | 2 000 000 | `GerberError::Limit`, `what = "objects"`, names the projected count and the cap |
| Image scale (`%SF`, `%LS`) | positive, finite | `GerberError::InvalidValue` |

A malformed object attribute is not a limit: a `TO` command with no name or no
comma is skipped and counted in `ParseStats::attribute_errors`, which is the
reader's usual lenient path for a command it cannot use, rather than an error
that refuses the file.

The constants are `MAX_POLYGON_VERTICES`, `MAX_EXPR_DEPTH`, `MAX_EXPR_NODES`,
`MAX_REPEAT_AXIS`, `MAX_REPEAT_COPIES` and `MAX_OBJECTS` in
`crates/gerber/src/lib.rs`. The aperture count is checked by
`parser/apertures.rs::polygon_aperture`, the macro count and expression budget
by `macro.rs` (`macro_count`, `ExprParser::refuse`, `evaluate_checked`) and the
repeat by `parser/objects.rs::step_and_repeat`. `Parser::close_repeat` and
`block::replay_block` test the projected object count with
`Parser::within_object_budget` before copying, so a file that asks for 2e9
objects is refused with the count and the cap instead of allocating them. A
1 000 × 1 000 array of one flash is 1 000 000 objects and stays within both the
copy cap and the object budget. `parse` collects the first breach in
`Parser::refuse` and returns the error after the lenient pass, so the file is
named with its count and cap.

A coordinate is an `i64` nanometre. `commands.rs::parse_coord` uses checked
`i128` arithmetic and yields no coordinate when the number cannot be represented,
which drops that command; it never wraps. Arithmetic on representable extremes
(an arc centre, an incremental step, an image offset, a block replay, a repeat
shift) saturates at the `i64` bounds. The model's own `Nm` operators (`+`, `-`,
`+=`, `-=` and unary `-` in `crates/model/src/units.rs`) saturate too, so
translating a clear aperture whose flash sits at `i64::MIN` cannot panic in
debug or wrap in release; `gerber/src/polarity.rs` uses the same saturating
arithmetic in its even-odd test. A header that never closes is read leniently,
as `parser.rs::extended_command` documents. `%SF` and `%LS` are refused unless
both factors are positive and finite (`GerberError::InvalidValue`); an `%OF` or
`%IO` decimal offset whose product with the file scale leaves `i64` is dropped
instead of being saturated to a bound. Objects and points grow linearly
with the input bytes until `SR` or `AB` amplifies them, which is what the object
budget bounds.

## Excellon

Implemented in `crates/excellon`.

| Limit | Value | Above it |
| --- | ---: | --- |
| Empty input | 0 bytes | `ExcellonError::Empty` |
| Coordinate before any unit line | — | `ExcellonError::NoUnits` |
| `;FILE_FORMAT=` digits per side | 9 | `ExcellonError::Format` |
| Hits from one `R#` repeat | 1 024 | `ExcellonError::Limit` |

`reader.rs::header_comment` checks the format field against
`MAX_FORMAT_DIGITS`; `lib.rs::repeat_line` checks the repeat against
`MAX_REPEAT_HITS`. A tool code is a `u32`; a hit is one object. Coordinates use
`checked_pow` and `checked_mul`, so a 39-digit field is dropped rather than
wrapped, and a routed arc's centre saturates. Tools, hits, slots and points have
no separate cap; they grow linearly with the file, and every line adds at most a
few objects.

## ODB++

Implemented in `crates/odbpp`.

| Limit | Value | Above it |
| --- | ---: | --- |
| Archive entries | 4 096 | `OdbError::Archive`, names the count |
| Uncompressed bytes per entry | 256 MiB | `OdbError::Archive`, names the entry and size |
| Uncompressed bytes in total | 1 GiB | `OdbError::Archive` |
| Decompression ratio per entry | 200:1 | `OdbError::Archive` |
| Entry name absolute, `..`, drive colon, NUL or empty | — | `OdbError::Archive`, names the entry |
| Symlink or hard-link entry | — | `OdbError::Archive`, names the entry |
| Archive without `matrix/matrix` | — | `OdbError::NoMatrix` |
| Layer named by the matrix without a features file | — | `OdbError::NoFeatures`, names the layer |
| Matrix `STEP`/`LAYER` name with a separator, drive colon, NUL, `.`, `..` or empty | — | `OdbError::Escape`, names the member |
| Matrix-derived path that resolves outside the job root | — | `OdbError::Escape`, names the member |
| Symbol index plus the reader's base | `u32::MAX` | the feature is skipped and counted in `OdbStats::skipped_features` |
| Polygon symbol sides | 3 … 4 096 | the symbol is unknown and counted in `OdbStats::unknown_symbols` |
| Symbol dimension finite and ≥ 0 | — | the symbol is unknown and counted |

The archive limits are `MAX_ENTRIES`, `MAX_ENTRY_BYTES`, `MAX_TOTAL_BYTES` and
`MAX_RATIO` in `crates/odbpp/src/archive.rs`, enforced by `check_size`,
`too_many`, `relative_path`, `extract_zip` and `extract_tar_gz`. The symbol
checks are in `crates/odbpp/src/symbols.rs` (`dimension`, `polygon` against
`MAX_APERTURE_VERTICES`), and the D-code addition in
`crates/odbpp/src/features.rs` (`pad`, `line_feature`, `arc_feature`). A skipped
feature is visible in the parse statistics, which is the reader's stated
contract for a construct it cannot model. Layers come from the matrix and are
bounded by the archive's entry count; objects and points grow linearly with each
features file.

The matrix is file data, so `crates/odbpp/src/paths.rs` checks it at the
boundary:
`matrix_component` refuses a `STEP` or `LAYER` name that is not one path
component (a slash, backslash, drive colon, NUL, `.` or `..`), and `under_root`
canonicalises every resolved member and refuses one that leaves the canonical
job root. Both report `OdbError::Escape` with the matrix member, so a symlink
planted in a job cannot turn a layer lookup into a read elsewhere.

## IPC-D-356

Implemented in `crates/dfm/src/d356.rs`.

| Limit | Value | Above it |
| --- | ---: | --- |
| Empty input | 0 bytes | `Error::Empty` |
| A file without a line naming `IPC-D-356` in its first 4 KiB (first 64 lines) | — | `Error::Header` |
| File size | 256 MiB | `Error::TooLarge`, names the size and the cap |
| `317`/`327` records | 1 000 000 | `Error::TooMany`, names the count and the cap |

`MAX_BYTES` and `MAX_RECORDS` are checked by `d356::parse` before the record is
kept, so a file that asks for more is refused rather than truncated. A line that
is too short or whose `X`/`Y` is not a signed integer is not a limit: it is
dropped and counted in `Stats::skipped`, the reader's usual lenient path for a
record it cannot use. The parser never recurses and decodes a field at a time,
so a long line costs linear work and cannot overflow the stack.

## DXF

Implemented in `crates/dxf`.

| Limit | Value | Above it |
| --- | ---: | --- |
| File size before reading | 256 MiB | `DxfError::TooLarge`, names the size and the cap |
| Top-level entities processed | 1 000 000 | `DxfError::TooManyEntities` |
| Stored vertices across entities | 4 000 000 | `DxfError::TooManyPoints` |
| Empty input | 0 pairs | `DxfError::Empty` |
| Unpaired group code | — | `DxfError::Unpaired`, names the code |
| Non-decimal group code | — | `DxfError::GroupCode`, names the line |
| No accepted entity | — | `DxfError::NoEntities` |

`MAX_BYTES`, `MAX_ENTITIES` and `MAX_POINTS` live in
`crates/dxf/src/lib.rs`; `check_size` runs on the file metadata before the
bytes are read (non-UTF-8 text is decoded lossily by the CLI), `ensure_entity_budget`
before each top-level entity and `ensure_point_budget` before a ring or entity
is stored. A coordinate or radius that is `NaN`, infinite or outside the `Nm`
range skips only its entity and is counted in `DxfStats::skipped`, never
saturated.

## IPC-2581

Implemented in `crates/ipc2581`.

| Limit | Value | Above it |
| --- | ---: | --- |
| Malformed XML | — | `IpcError::Xml` |
| Declared count limit | none | — |

`parser.rs::parse` drives `quick_xml` one event at a time and never recurses, so
a deep document costs stack-neutral work. Each event adds at most a few objects,
so objects, points, layers, pins and components grow linearly with the document;
there is no amplification to cap. `lib.rs::point_named` rounds a file coordinate
to `i64` nanometres and saturates at the bounds. Malformed XML is the only
refusal the reader makes today.

## Project archive (`.etchio`)

Implemented in `crates/project`.

| Limit | Value | Above it |
| --- | ---: | --- |
| Archive entries | 4 096 | `ProjectError::Archive`, names the count |
| Uncompressed bytes per entry | 256 MiB | `ProjectError::Archive`, names the entry and size |
| Uncompressed bytes in total | 1 GiB | `ProjectError::Archive` |
| Decompression ratio per entry | 200:1 | `ProjectError::Archive` |
| Entry name absolute, `..`, drive colon, NUL or empty | — | `ProjectError::Archive`, names the entry |
| Symlink entry | — | `ProjectError::Archive`, names the entry |
| Manifest size | 1 MiB | `ProjectError::Manifest` |
| Manifest nesting | 64 | `ProjectError::Manifest` |
| Format version other than 6 (inner manifest) | — | `ProjectError::Version`, names the version |
| Container version other than 1 or 2, or unknown key slot kind | — | `ProjectError::Archive` |
| Key slots in a v2 header | 4 | `ProjectError::Archive` |
| Password KDF memory | 8–256 MiB | `ProjectError::Archive` |
| Password KDF passes / lanes | 1–10 passes; 1–4 lanes | `ProjectError::Archive` |
| Changed header, ciphertext byte, truncation, trailing bytes or wrong key | — | `ProjectError::Archive` |
| Missing password or wrong password on a shared or recovery-protected copy | — | `ProjectError::PasswordRequired` / `WrongPassword` |
| Recovery sidecar (`recovery.key`) shorter, longer or foreign | 70 bytes with magic and version | `ProjectError::Archive` on save; password slot in an old file still opens it |
| Recovery password shorter than 8 characters | 8 characters | refused by the setter |
| A manifest member that is absent | — | `ProjectError::MissingMember`, names it |
| Layer name used as an output file name | one component: letters, digits, `.`, `-`, `_`; no leading dot | never refused: the name is sanitised, and two names that sanitise alike gain `-2`, `-3`… |
| Panel grid (`panel_spec` columns × rows) | 100 000 cells | `PanelError::TooManyCells`, names the count and the cap |
| Empty, truncated or non-ZIP file | — | `ProjectError::Archive` |
| Member shorter than its declared size | declared bytes | `ProjectError::Archive`, names both counts |

`crates/project/src/guard.rs` holds `MAX_ENTRIES`, `MAX_ENTRY_BYTES`,
`MAX_TOTAL_BYTES` and `MAX_RATIO`; `Guard::new` checks names and symlinks and
`Guard::read` reads at most the declared size plus one byte and enforces the
byte and ratio budgets, refusing both a member that inflates past its declared
size and one that yields fewer bytes than its central-directory size: a
truncated zip is an error, not a short file. The manifest is read through
`etcharion_model::json::from_slice`, so the shared JSON caps above apply and a
breach becomes `ProjectError::Manifest`. The last entry of a duplicated name
wins, by the guard's table. The number of sources is bounded by the manifest and
the entry count, not by a separate formula.

A layer name comes from the file (`%LN` in Gerber, a `name` in the manifest), so
it never chooses a directory. `crates/project/src/naming.rs` (`sanitize`,
`unique`) turns it into one path component for the export, a recipe `export`
step and the archive's own board members: separators, a drive colon and a
leading dot cannot survive, and a collision is numbered instead of overwriting.
An output name is therefore always inside the directory the user chose.

`panel_spec` is a manifest field, so it is capped like the manifest itself:
`crates/ops/src/panel.rs` holds `MAX_PANEL_CELLS` (100 000) and `measure`, which
both `panelize` and `panel_cells` call, refuses a grid above it with
`PanelError::TooManyCells { cells, max }` before the first `BBox` is built or an
instance copied. A real panel holds a few hundred boards; a 65 536 × 65 536
field is 4 294 967 296 cells and used to allocate and loop until the process
died.

## Aperture library JSON

An aperture item carries a polygon vertex count like a Gerber `P` aperture.
`ApertureShape::validate` refuses more than `MAX_APERTURE_VERTICES` (4 096) with
`ApertureError::Vertices`, and the library import calls it in
`crates/ops/src/library/store.rs`. A negative length is `ApertureError::Negative`;
nothing is clamped.
