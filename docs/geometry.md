# Geometry, units and determinism

## Units

| Type | Unit | Where it may appear |
|---|---|---|
| `Nm(i64)` | integer nanometres | everywhere |
| `Deg(f64)` | degrees, counter-clockwise | aperture rotation, tool angles |
| `Mm(f64)` | millimetres | UI text and renderer uniforms only |

`Nm` is the canonical length. Every coordinate, width, diameter and clearance in
the model is an `Nm`. A bare `i64` in a public signature is a defect: it erases
the unit and the compiler can no longer help.

Floating point appears at exactly two boundaries:

- **Input.** A parser reads a decimal string and calls `Nm::from_mm` (or
  `from_um`) once. The result is rounded to the nearest nanometre. Nothing
  downstream sees the decimal.
- **Output.** The UI formats an `Nm` for display. The renderer converts to `Mm`
  for a uniform or a vertex. Neither result is fed back into the model.

## Invariants

| Type | Invariant | Enforced by |
|---|---|---|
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

These steps are part of the contract, not an implementation detail: the parity
corpus compares Rust output against a Python oracle byte for byte, and rounding
drift is the fastest way to lose that comparison.

## Boolean kernel

The kernel works on integers. `i_overlay` is the current choice; see
[ADR 0002](adr/0002-boolean-kernel.md). Offsets are computed on a fixed-point
grid and rounded back, which is why the offset tolerance is expressed in
nanometres and never as a percentage.

## What is tested

- Unit tests for every constructor and every rejected input.
- `proptest` for the invariants: any generated polygon survives
  normalise → encode → decode unchanged, unions are idempotent, and
  `union(a, a) == a`.
- The parity corpus for real geometry.
- `criterion` for the million-object path.
