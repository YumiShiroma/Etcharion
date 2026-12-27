# Stackup and materials

The stackup is data, not geometry: copper and dielectric rows, top to bottom,
with thickness, material and electrical properties. It is what makes the board a
physical object and what dielectric checks, film compensation and the stackup
preview read.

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
| --- | --- |
| `Thickness` | a row has zero or negative thickness |
| `Link` | a copper row points at a layer that is not copper, or at nothing |
| `Duplicate` | two copper rows point at the same layer |
| `DielectricLink` | a dielectric row claims a copper link |

Anything an importer half-fills still shows, with the problems listed.

Film compensation reads the copper thickness of each copper row whose
`layer_index` points at that layer. A copper layer missing from the stackup
falls back to 35 µm and is marked as an assumption in the film window; the
complete formula and geometry rules are in [film.md](film.md).

## Preview

**View → Chrome → Stackup preview** draws the stack as a 2D section: one band
per row, cut on the section line and running the board's full width. The window
is laid out as the approved mockup: the `2D — section` tab and the
natural-thickness chip on the left of the top row, the `2D | 2.5D` segment on
its right, the summary card on the left, the editable `Kind | Name | Thickness`
table in the centre and the section on the right. Each table row also carries a
role line under its name — top signal, inner, bottom, dielectric, mask or
silkscreen — so a row is readable without opening the layer it links to. The
`2.5D` segment is drawn disabled and stays that way until the owner asks for
the 2.5D path; no cutaway exists.

A hole the line
crosses is a gap at the hole's own x, so a panel is one strip with every
instance's holes in it rather than one strip per body. The ruler keeps the drawn
scale honest, and `Real heights` switches between the stored proportions and
equal bands. Dragging the strip, or scrolling over it, moves the line: one wheel
notch is 0.2 mm and `Shift` a tenth of that, so the cut can sit between two
close holes. The line is remembered across restarts and restored clamped to the
board's own Y range.

## Transitions

The summary card's transitions block reports how the drills cross the copper,
computed by the connectivity pass's own copper index
(`etcharion_netlist::spans`): every hit or slot names the copper layers it lands
in, in stack order, and its span such as `L1–L4`. A hole is `through` when top
and bottom copper are joined, `blind` when one outer copper and an inner one
are, `buried` between two inner layers, `npth` when it is not plated, and `open`
when it is plated but joins no copper. The block counts each class and names the
three most common spans with their counts. The
report is kept per board identity and revision; a stackup edit, which changes no
artwork, does not rebuild it.

It is a diagram, not a 3D renderer. The earlier orbitable 3D preview was cut
from the product at 0.0.1053 and kept outside this repository for rework, so
this page describes only the 2D section.
