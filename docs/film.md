# Film compensation

Film compensation prepares artwork for the two dimensional errors the
fabrication process introduces before copper is etched:

1. **Etch growth** corrects the lateral undercut of the copper etch. It touches
   copper layers only.
2. **Film scale** corrects the photoplotter and laminate stretch. It scales the
   geometry of every layer, drills included, so the layers stay registered.

The pass applies etch growth first and the film scale second. If a target
dimension is `D`, undercut per side is `u` and the film multiplier is `s`, the
compensated dimension is `s · (D + 2u)` for a dark feature and `s · (D − 2u)`
for a clear one. Both corrections are geometry edits: they rewrite the board,
join the undo history and are recorded in the project as a note.

## Etch growth

Copper is undercut sideways while it is etched down. The etch factor `EF` is
the vertical etch depth divided by the lateral undercut per side, so the
undercut of a layer is:

```text
u = (copper thickness + outer plating) / EF
```

- `copper thickness` comes from the stackup row whose `layer_index` names the
  copper layer. A layer the stackup does not mention uses 35 µm and the window
  marks that fallback.
- `outer plating` is added only to outer copper layers (`Top`, `Bottom`); inner
  layers use their copper thickness alone. It is the plating added before the
  etch, not a correction of the finished thickness.
- A manual per-side value replaces the formula for every copper layer when
  `Use copper thickness from the stackup` is unchecked.
- The starting values are `EF = 3.0` and plating `8 µm`; `EF` is accepted from
  1.5 to 6.0 in the window.

Dark copper must be **larger** on the artwork by `u` per side, because that much
is eaten away. A clear opening must be **smaller** on the artwork by `u` per
side, because the etchant undercuts into the opening and widens it back to its
target size.

### What moves

| Object | Dark | Clear |
| --- | --- | --- |
| Trace, arc, stroked polygon | stroke width `+ 2u` | stroke width `− 2u`; removed when `<= 0` |
| Region | outer ring grown by `u`; holes shrunk by `u` | outer ring shrunk by `u`; holes grown by `u`; removed when the opening closes |
| Flash aperture | aperture table entry grown by `u` per side | a shrunk D-code of its own is allocated, so a shared dark aperture keeps its size; removed when the opening closes |

Region offsets use the integer geometry kernel: corners round by `u`, a region
that splits keeps its largest island, and a kernel refusal leaves the region
as drawn and is counted in the report. A clear region with holes erodes with
the kernel and subtracts the grown holes, so the dark islands inside the
opening are preserved rather than lost.

### Aperture shapes

The offset is exact in the shape's own parameters where the model can express
it:

| Shape | Offset by `u` outward |
| --- | --- |
| Circle | diameter `+ 2u` |
| Rectangle, square corners | width and height `+ 2u` |
| Rectangle, round corners | width and height `+ 2u`, corner radius `+ u` |
| Rectangle, chamfer | width and height `+ 2u`, cut `+ u · (2 − √2)` (the normal offset projected back onto the sides) |
| Obround | width and height `+ 2u` (the cap radius follows the shorter side, so it grows by `u`) |
| Rounded rectangle | width and height `+ 2u`, radius `+ u` |
| Polygon | circumscribed diameter `+ 2u / cos(π / n)`, so every edge moves out by `u` |
| D-pack | pad width and height `+ 2u`, gaps `− 2u`, corner `+ u`; refused when a gap closes |
| Outline | `geom::grow` for inward/outward offset (`shrink` when clear) |

A negative offset is the same arithmetic with the opposite sign: that is how a
clear feature is shrunk. Shapes whose geometry cannot be expressed by this
offset — home plate, donut, thermal, macro and unsupported apertures — are left
as drawn and counted by shape name in the report instead of being
approximated. A clear flash with an unsupported shape stays as drawn and is
counted as `clear features left as drawn`.

## Film scale

Photoplotter optics and laminate movement scale a film in parts per million.
The window takes separate X and Y values in ppm and a datum:

```text
sx = 1 + scale_x_ppm / 1 000 000
sy = 1 + scale_y_ppm / 1 000 000
x' = x0 + (x − x0) · sx
y' = y0 + (y − y0) · sy
```

The pivot `(x0, y0)` is the artwork origin `(0, 0)` or the centre of the board
bounds measured before the pass. The preview shows the board size multiplied
by `sx` and `sy`.

The scale changes **all geometry**, not only object origins:

- points and region holes move by the formulas above;
- stroke widths (traces, arcs and polygons) scale by `√(sx · sy)` — exact for a
  uniform scale, the equivalent-area width when the axes differ, because the
  model stores one scalar stroke width;
- aperture shapes scale about each flash origin:
  - with `sx = sy` every family scales exactly (widths, heights, radii, corner
    sizes, gaps, thicknesses, polygon/macro points and circles);
  - with `sx ≠ sy`, axis-aligned and 90°-rotated rectangles, obrounds, rounded
    rectangles, home plates, D-packs and donuts use the exact local axis
    factor; outline points and macro polygon points scale exactly coordinate by
    coordinate; circles, radii, corner radii and arbitrary rotations use the
    geometric mean `√(sx · sy)`, because the model has no ellipse aperture;
- arc hints move their centre and survive a uniform scale. An anisotropic
  scale turns a sampled circle into an ellipse, so arc hints and region arc
  hints are dropped instead of being left stale against the new points (the
  geometry remains the sampled points).

All layers scale, including drill holes and slots, because the scale is applied
to the whole board model so the films and drill data remain registered. Etch
growth still touches copper layers only.

## Window

`Tools → Film compensation` opens a scrollable window with two sections:

- **Etch growth (copper layers only)** — `Etch factor`, `Plating, outer`,
  `Use copper thickness from the stackup` or a manual `Growth per side`, and a
  live line per copper layer showing `(copper + plating) / factor = µm per
  side`. A layer missing from the stackup shows its 35 µm fallback warning.
- **Film scale (every layer)** — `Scale X`, `Scale Y`, `Datum`, the live
  multiplier and the board size before and after the scale.

`Compensate` runs the pass on the board geometry, `Defaults` restores the
starting values (3.0 etch factor, 8 µm outer plating, no scale, artwork
origin). The report under the buttons shows object and aperture writes, growth
per copper layer, board bounds before and after, and every warning for work
the pass could not do.

The window shows `Already compensated` with the largest cumulative growth and
the cumulative scale when the document note is present. Another pass stacks
on top of what is already there: growth is grown again and the scale factors
compose. Undo restores the geometry and the note together; redo restores both.

## CLI and release

`etcharion film <path>` runs the same pass with `--etch-factor`, `--plating`,
`--per-side` (millimetres per side), `--scale-x`, `--scale-y` (ppm), `--scale`
(a factor) and `--datum origin|board`. `etcharion release --film ...` accepts
the same numbers with a `--film-` prefix, runs the pass before the DFM gate and
writes the spec, per-layer growth and what the pass skipped into the manifest's
`film` block.
