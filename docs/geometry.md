# Geometry, units and determinism

## Units

| Type | Unit | Where it may appear |
| --- | --- | --- |
| `Nm(i64)` | integer nanometres | everywhere |
| `Deg(f64)` | degrees, counter-clockwise | aperture rotation, tool angles |

`Nm` is the canonical length. Every coordinate, width, diameter and clearance in
the model is an `Nm`. A bare `i64` in a public signature is a defect: it erases
the unit and the compiler can no longer help.

Floating point appears at exactly two boundaries:

- **Input.** A parser reads a decimal string and calls `Nm::from_mm` (or
  `from_um`) once. The result is rounded to the nearest nanometre. Nothing
  downstream sees the decimal.
- **Output.** The UI formats an `Nm` for display through `Nm::to_mm`, and the
  renderer takes the same millimetres for a uniform or a vertex. Neither result
  is fed back into the model.

## Invariants

| Type | Invariant | Enforced by |
| --- | --- | --- |
| `BBox` | `min <= max` on both axes | `BBox::new` returns `GeometryError::InvertedBox` |
| `Region` | at least three points; outer ring counter-clockwise, holes clockwise | constructor |
| `Aperture` | parameters match the shape; outline is closed and non-degenerate | constructor |
| `Layer` | drill layers hold only hits and slots; copper layers hold only copper primitives | constructor |

A structure that can be built in an invalid state is a bug, even if every caller
currently behaves. Private fields plus a validating constructor are the default;
`pub` fields are reserved for value objects with no invariant, such as `Point`.

## Determinism

Two runs over the same input must produce byte-identical output. Geometry has
three sources of nondeterminism — iteration order, floating-point results and
vertex noise — and each has a fixed answer.

After every boolean, offset or tessellation step on a canonical result:

1. round every coordinate to the nearest nanometre;
2. drop consecutive duplicate points;
3. drop collinear vertices with a tolerance of one nanometre;
4. rotate each ring so it starts at its lexicographically smallest point;
5. orient the outer ring counter-clockwise and every hole clockwise;
6. drop slivers below the configured minimum area;
7. sort rings by their bounding box, then lexicographically.

These steps are part of the contract, not an implementation detail: the frozen
corpus compares Rust output against committed golden files byte for byte, and
rounding drift is the fastest way to lose that comparison.

## Boolean kernel

The kernel takes rings, not apertures, and returns compounds: an outer ring plus
its holes. That is the contract from [ADR 0004](adr/0004-aperture-geometry.md),
and it is why a new aperture type never touches this code.

- Input and output are integer nanometres; `i_overlay` runs on `i32`, so a
  coordinate beyond about two metres is rejected rather than truncated.
- Union, subtract and intersect all use the non-zero fill rule.
- The result is normalised: repeated points dropped, each ring rotated to its
  smallest point, outer rings counter-clockwise, holes clockwise.
- Holes survive as holes. Flattening them into one ring would lose the only
  thing that distinguishes a pad from a washer.

Measured on the board-D copper layer, release build: 6,082 rings in, 4,804
compounds out with 812 holes, 4,399 mm² of copper, 237 ms.

### Pours

`ops::pour_layer` unions every region and flash on a layer and replaces the layer
with one region per compound, holes included. It is one undo step: the old
objects are kept on the commit and the layer is emptied, so ten pours in a row
leave ten regions, not ten layers of dead records.

The CAM and DFM ribbons expose `Pour layer`; it fills the active copper layer
or the first visible copper layer when no target is chosen.
`etcharion pour <board> --layer N -o out.gbr` runs the same path headlessly.

Traces and arcs are stroked: the centreline and the width become the copper the
stroke covers, with round caps and joins. The round cap is a polyline, so a
stroked area sits slightly inside the true circle — about 0.7% on a 1 mm cap —
which is the same approximation every integer stroker makes.

`etcharion pour <board> --layer N` runs the whole path headlessly; the numbers
are in [benchmarks.md](benchmarks.md).

## What is tested

- Unit tests for every constructor and every rejected input.
- `proptest` for the invariants: any generated polygon survives
  normalise → encode → decode unchanged, unions are idempotent, and
  `union(a, a) == a`.
- The parity corpus for real geometry.
- `criterion` for the million-object path.
