# Stackup and materials

The stackup is data, not geometry: copper and dielectric rows, top to bottom,
with thickness, material and electrical properties. It is what makes the board a
physical object and what impedance and 3D rules will read.

## Model

`StackupLayer` carries a name, a kind, an optional copper `layer_index`,
thickness in nanometres, a material name, copper weight, dielectric constant and
loss tangent. `Board::stackup` holds the rows.

## Auto-build

`Stackup::auto_build` orders the copper layers physically — top side, inner by
name, bottom side — and inserts an FR-4 prepreg row between every pair. Copper
rows are 35 µm, prepreg 200 µm: a plausible starting point, not a claim about a
real stackup.

## Validation

`Stackup::validate` reports, rather than rejects:

| Issue | Meaning |
|---|---|
| `Thickness` | a row has zero or negative thickness |
| `Link` | a copper row points at a layer that is not copper, or at nothing |
| `Duplicate` | two copper rows point at the same layer |
| `DielectricLink` | a dielectric row claims a copper link |

Anything an importer half-fills still shows, with the problems listed.

## Preview

**Tools > Stackup preview** draws the stack as isometric slabs: the board outline
projected once, each row as a parallelogram at its own height, the side wall
shaded. The vertical scale is exaggerated so a 1.6 mm board on a 200 mm panel is
not a line.

In the 2.5D view the wheel or a touchpad pinch zooms about the pointer between
`1×` and `8×`, a primary or middle drag moves the view, and `Fit` — beside the
toggles, where the current zoom is printed as `1.6×` — or a double click returns
to the fitted view. The zoom is a paint-time transform: the plates are built in
board millimetres, so a notch rebuilds no geometry. The pan is clamped so a
quarter of the body stays in the pane. The 2D section has its own drag, the
section line, and ignores the transform.

It is a diagram, not a renderer. A real 3D view needs normals, lighting and the
copper artwork projected onto each face, which is a separate GPU path and is
recorded as open work.

## Measured

board-D AGX Thor, 10 copper layers: 19 rows, 10 copper, 1.565 mm total, validation
clean.
