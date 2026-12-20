# 0011. Keep the arc, but as a hint on sampled geometry

Status: accepted
Date: 2026-11-10

## Context

The canonical model stores geometry as **sampled points**: a curve is a polyline
of points in nanometres, and every consumer — booleans, hit-testing, clearance
distance, the renderer, the DFM rules — works on that polyline. This was a
deliberate choice: one representation, one set of invariants, no second code
path that can disagree with the first.

The cost is visible on export. `Arc` objects are written as chords, because the
file needs a centre and a direction and the model does not keep one. A board
house then cuts a polygon through what the designer drew as a curve: the error is
one chord's sagitta, which on a 1 mm radius arc is tens of micrometres. The
reference implementation does the same, and the parity corpus records it.

## Options

| Option | Cost |
| --- | --- |
| Replace sampled points with true arcs everywhere | Exact geometry and exact export, but every consumer grows an arc path: boolean operations on arcs, distance to an arc, arc clipping. Months of work and two representations to keep in agreement |
| Add an optional arc descriptor to the object, leaving the samples canonical | Export becomes exact, nothing else changes; the descriptor can go stale when an edit moves points |
| Keep chords and document the limit | Cheapest, and wrong in the shipped artwork |

## Decision

Add `ArcSpec { centre, clockwise }` to `GraphicObject` as an **optional hint**,
and keep the sampled points canonical:

- `GraphicObject.arc` is `Option<ArcSpec>`; start and end come from the object's
  first and last point, so the hint stores only what the samples cannot express.
- Every consumer keeps reading the samples. Nothing in `ops`, `geom`, `dfm`,
  `render` or `netlist` knows the field exists.
- The Gerber reader records the hint when it samples a `G02`/`G03` stroke, so an
  imported arc can be written back as an arc.
- The Gerber writer emits `G02`/`G03` **only when the hint agrees with the
  samples**: every sampled point must lie on the circle within a micrometre, and
  the endpoints must be the ones the hint describes. A hint left behind by an
  edit that moved the points therefore degrades to chords instead of exporting a
  shape the rest of the program does not believe in.
- An object whose kind is not `Arc`, or whose points number fewer than two, is
  written as it is; the hint is ignored rather than trusted.

The project archive needs no version bump: it stores layers as Gerber text, so
an arc survives a save because the writer writes it and the reader reads it back.
Version 6 stays current, and an archive written before this change opens
unchanged — its arcs simply arrive without a hint and are written as chords.

## Consequences

- Exported artwork matches the designer's intent for arcs, at the price of
  byte-identity with the reference writer on files that contain them. ADR 0007
  already ranks the reference as a regression, not a contract; the parity gate
  therefore compares **geometry** for those files and bytes for the rest.
- The hint can be wrong in a way the samples are not. The writer's agreement
  check is the only place that decides, and it fails towards chords, never
  towards an arc that is not there.
- A region contour with mixed lines and arcs keeps its samples: a region is not a
  stroke, and per-span hints would be a second structure for a rarer case. The
  limitation is written in `docs/formats/gerber.md`.
- Real `G75` multi-quadrant mode is what the writer emits, so an arc longer than
  180° is written as its own record with the correct direction rather than split.
