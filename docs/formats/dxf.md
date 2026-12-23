# DXF

Declared limits and what happens above them: [limits.md](limits.md).

The reader lives in `crates/dxf`; the writer stays in `crates/app/src/dxf.rs`.
DXF is a 2D mechanical interchange, not a fabrication format: its geometry
becomes ordinary model layers and is exported again through Gerber, ODB++,
IPC-2581 or DXF.

## Read

Implemented in `crates/dxf`.

- `LINE`, `CIRCLE`, `ARC`, `LWPOLYLINE`, the R12 2D
  `POLYLINE`/`VERTEX`/`SEQEND` sequence, `SOLID`, single-loop solid `HATCH`
  boundaries (line, polyline and circular-arc edges) and `INSERT` references
  to `BLOCK` definitions (including nested blocks, scale, rotation and
  layer-0 inheritance). Bulges are sampled as arcs, and constant or
  per-vertex polyline widths are kept as stroke widths.
- Layer name from group code `8` is mapped to a model layer type and side:
  assembly/fab names become Assembly Top/Bottom, board outline names Border,
  silkscreen/overlay/legend names Silkscreen Top/Bottom, refdes names Ref Des
  Top/Bottom, mask and paste names their side, pad/copper names copper (Top,
  Bottom or Inner), and hole/drill names NC Primary (a drill legend or origin
  marker stays Graphic). `BTM` and `BOT` count as bottom side words. When a
  copper name has no side word, the `LAYER` table colour breaks the tie against
  the colours of the drawing's named Top and Bottom copper layers.
- A metric `$MEASUREMENT=1` takes precedence
  (Altium writes a contradictory `$INSUNITS=1` on metric boards), otherwise a
  non-zero `$INSUNITS` decides the scale. Drawings without `$INSUNITS` — as
  some R12/R13/R14 exports, even when they write `$MEASUREMENT=0` — use their
  `$LIMMAX` drawing limit, or failing that their `$EXTMIN`/`$EXTMAX` extent:
  a horizontal or vertical span of at most 50 units is read as inches, a
  larger one as millimetres.
- A `CIRCLE` becomes a filled region sampled at 32 points; an `ARC` becomes a
  trace of 33 points including both ends; a closed polyline with at least three
  points becomes a region, otherwise a trace.
- Text, dimensions, 3D/polyface `POLYLINE` meshes (R12 polyface vertices and
  face records are not 2D artwork), multi-loop or arc-unsupported hatches and
  every other unsupported entity are skipped and counted in
  `DxfStats::skipped`; malformed or non-finite geometry is skipped the same
  way rather than guessed or saturated. Closed zero-width `LINE` loops on
  copper layers are joined back into filled regions.
- Non-finite (`NaN`, `±inf`) and unrepresentable coordinates and radii are
  rejected per entity: the entity is skipped and counted, never clamped.

## Write

`write_dxf_with` writes DXF R12 in millimetres (`$INSUNITS` 4) or mils (9):
selected layers only, one `LINE` per trace segment, a closed `POLYLINE` for
each flash outline, polygon and region outline, and one `POLYLINE` per region
hole. Layer names replace whitespace with `_` and truncate to 31 characters.
The reader accepts the writer's output back as model geometry (the pad outline
and traces round-trip; holes are read as separate closed regions like any other
polyline).

## Limits

| Limit | Value | Above it |
| --- | ---: | --- |
| DXF file size before reading | 256 MiB | `DxfError::TooLarge`, names the size and the cap |
| Top-level entities processed | 1 000 000 | `DxfError::TooManyEntities` |
| Stored vertices across entities | 4 000 000 | `DxfError::TooManyPoints` |
| Empty input | 0 pairs | `DxfError::Empty` |
| Odd pair stream | pair without a value | `DxfError::Unpaired` |
| Non-decimal group code | — | `DxfError::GroupCode` |
| No accepted entity | — | `DxfError::NoEntities` |

The constants `MAX_BYTES`, `MAX_ENTITIES` and `MAX_POINTS` live in
`crates/dxf/src/lib.rs`. `check_size` runs before the bytes are read; the CLI
decodes non-UTF-8 drawings lossily because geometry and layer names are ASCII
and text is skipped, the entity budget is tested before each top-level entity,
and every vertex ring is built only after `ensure_point_budget` and the
finite-number checks pass.

## Testing

- Unit tests cover the sample entities, `$INSUNITS`/`$MEASUREMENT`/`$LIMMAX`
  units, layer-name types and sides, the colour tie-breaker for nameless copper
  sides, the R12 `POLYLINE`/`VERTEX`/`SEQEND` sequence, block inserts, bulges
  and widths, copper line-cycle regions, solid `HATCH` line/arc/polyline
  boundaries, polyface-mesh skipping, non-finite/overflow coordinates,
  unpaired pairs and the caps; the app writer round-trip test and CLI folder
  loading test cover the app path, including a CP1251 DXF beside an image.
- Fuzz target `fuzz/fuzz_targets/dxf.rs` runs on every push and PR in CI with
  50 000 inputs: arbitrary bytes must return `Result`, never panic or hang.
