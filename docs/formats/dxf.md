# DXF

Declared limits and what happens above them: [limits.md](limits.md).

The reader lives in `crates/dxf`; the writer stays in `crates/app/src/dxf.rs`.
DXF is a 2D mechanical interchange, not a fabrication format: its geometry
becomes ordinary model layers and is exported again through Gerber, ODB++,
IPC-2581 or DXF.

## Read

Implemented in `crates/dxf`.

- `LINE`, `CIRCLE`, `ARC`, `LWPOLYLINE`, the R12 `POLYLINE`/`VERTEX`/`SEQEND`
  sequence and `SOLID`.
- Layer name from group code `8`; the scale comes from `$INSUNITS` (inches,
  feet, millimetres, centimetres, metres, kilometres), defaulting to
  millimetres when the header omits it.
- A `CIRCLE` becomes a filled region sampled at 32 points; an `ARC` becomes a
  trace of 33 points including both ends; a closed polyline with at least three
  points becomes a region, otherwise a trace.
- Text, dimensions, inserts and every other unsupported entity are skipped and
  counted in `DxfStats::skipped`; malformed or non-finite geometry is skipped
  the same way rather than guessed or saturated.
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
| DXF file size before reading | 64 MiB | `DxfError::TooLarge`, names the size and the cap |
| Top-level entities processed | 1 000 000 | `DxfError::TooManyEntities` |
| Stored vertices across entities | 4 000 000 | `DxfError::TooManyPoints` |
| Empty input | 0 pairs | `DxfError::Empty` |
| Odd pair stream | pair without a value | `DxfError::Unpaired` |
| Non-decimal group code | — | `DxfError::GroupCode` |
| No accepted entity | — | `DxfError::NoEntities` |

The constants `MAX_BYTES`, `MAX_ENTITIES` and `MAX_POINTS` live in
`crates/dxf/src/lib.rs`. `check_size` runs before `read_to_string`, the entity
budget is tested before each top-level entity, and every vertex ring is built
only after `ensure_point_budget` and the finite-number checks pass.

## Testing

- Unit tests cover the sample entities, `$INSUNITS` inches scaling, the R12
  `POLYLINE`/`VERTEX`/`SEQEND` sequence, skipped `TEXT`, non-finite/overflow
  coordinates, unpaired pairs and the caps; the app writer round-trip test
  reads `write_dxf` output back through `etcharion_dxf::read_dxf`.
- Fuzz target `fuzz/fuzz_targets/dxf.rs` runs on every push and PR in CI with
  50 000 inputs: arbitrary bytes must return `Result`, never panic or hang.
