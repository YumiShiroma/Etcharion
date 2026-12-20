# 0004. Aperture geometry contract

Status: accepted
Date: 2026-10-28

## Context

Apertures arrive from four vocabularies: Gerber `ADD` shapes, evaluated aperture
macros, ODB++ pads and IPC-2581 pads. The model has to hold them, the renderer
has to draw them, picking has to hit them, the writer has to emit them, and the
boolean kernel will have to cut them.

If every consumer matches on the shape enum, each new aperture type costs five
edits and one of them will be forgotten. If every aperture can be reduced to a
ring, consumers only need two paths: native and outline.

The reference implementation already works this way:
`aperture_outline_points` returns a closed ring for any shape, sampling circles
into 64 segments and rounded corners into 8 segments each. Its byte output
depends on those constants, so they are part of the format contract, not an
implementation detail.

## Decision

**1. Every aperture can produce rings.**

```rust
fn outline(&self) -> Option<Vec<Ring>>;
```

`Ring` is `Vec<Point>` in nanometres, outer rings counter-clockwise, holes
clockwise, closing point not repeated. `None` means the shape cannot be
reduced — currently only an unevaluated macro.

A shape returns **several** rings when its geometry is disjoint, because one
ring cannot express a cross made of two rectangles or a pad with a cut-out.
Returning one ring would force a contract change on the first such type.

**2. Frozen sampling constants.**

| Shape | Rings | Points |
| --- | --- | --- |
| Circle | 1 | 64, starting at angle 0, counter-clockwise |
| Rectangle | 1 | 4, `(-hw,-hh) (hw,-hh) (hw,hh) (-hw,hh)` |
| Rounded rectangle, obround | 1 | 4 corners × 9 points, corner start angles `-90°, 0°, 90°, 180°`, step `90°/8` |
| Polygon | 1 | vertex count, starting at 0 |
| Outline | 1 | the stored points |

Every coordinate is rounded to the nearest nanometre.

**3. Two consumer paths.**

| Consumer | Native shape | Everything else |
| --- | --- | --- |
| Gerber writer | `ADD` C/R/O/P | outline macro |
| Renderer | instanced rounded box | triangulated rings |
| Picking | radius or box | point in ring, then edge distance |
| Boolean kernel | — | rings |

**4. Macros are normalised at parse time.**

A macro that reduces to a canonical shape becomes that shape: the KiCad
`RoundRect` becomes a rounded rectangle, a single-outline macro becomes an
outline. `Macro { shapes }` stays only for macros that do not reduce, and the
writer emits one outline primitive per ring.

## Consequences

- Adding a geometric aperture type is: one enum variant, one `outline` arm, one
  parser arm. The renderer, picking, DFM and the boolean kernel do not change.
- Standard apertures stay byte-compatible with the oracle. Macro pads do not:
  the reference expands a KiCad macro with its own corner sampling (about one
  degree of overlap at each corner), while this build builds a rounded
  rectangle from the frozen constants. The two rings are the same shape and
  differ by a few thousandths of a millimetre, which is enough to change the
  bytes. Matching it exactly means reproducing gerbonara's macro sampler, not
  this contract.
- The sampling constants are now a compatibility surface. Changing them changes
  the bytes of every outline macro, so they move only with a new ADR.
- A shape that cannot be reduced to rings, such as one carrying text or an
  unevaluated parametric surface, does not fit this model and needs its own
  decision.
- `Macro` remains a second representation and is the one place where a consumer
  may still see a bag of primitives. It is a parsing artefact, not a target.
