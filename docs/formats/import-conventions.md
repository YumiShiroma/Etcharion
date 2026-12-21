# Import conventions

Every reader in `crates/{gerber,excellon,odbpp,ipc2581}` turns a foreign file into
one model. They were written one after another, each solving the same problems again, and
the same mistakes came back:

- an ASCII plot written in mils collapsed to a 0.6 mm square because `100mil`
  parsed as nothing;
- an IPC-2581 pour swallowed every trace because the clear areas were skipped;
- a plane covered the board because the pour outline was drawn as copper next to the
  fill that had the clearance;
- a flipped part drew its silkscreen on the top layers, so the silk came out mixed;
- an IPC-2581 pad from a pad stack sat where the file did not put it, because the merged
  objects kept index ranges from their own layer.

This page is the checklist that a new reader follows, and the record of the shared code
that makes it cheap to follow.

## Shared code

| What | Where |
| --- | --- |
| A number with a unit: `30mil`, `1.5mm`, `-0.00001` + `mm` | `etcharion_model::import::{split, unit, millimetres}` |
| A placement: origin, turn, flip; point and angle | `etcharion_model::import::Placement` |
| A stroke font for text a format does not draw itself | `etcharion_model::stroke_font` |
| An arc sampled into points | `etcharion_model::arc_geometry` |
| Booleans, offsets, union | `etcharion_geom` |

A reader must not re-implement any of these. If a format needs a variation, the variation
belongs in the shared type, not in the reader.

## Checklist

### 1. Units

Read the unit the file declares — `%MOMM*%`, `(fileUnits mil)`, `UNITS=MM`, `units="MM"` —
and hand it to the shared measure parser. A measure may state its unit twice: glued to the
number (`30mil`) and as a separate word (`-0.00001 mm`). A bare number is in the file's
unit, and a count is never a measure: `(padNum 12)` must stay twelve.

*Test:* one sample in each unit, and a value with the unit as its own word.

### 2. Layers and sides

Map each layer the file names to a `LayerType` and a `LayerSide`. Keep the file's own
layer numbers or names in a table, and derive the type from the name only when the file
says nothing. A part on the other side draws on the *matching* layer of that side: silk to
silk, mask to mask, copper to copper.

*Test:* a part placed on the bottom whose silk, mask and copper land on the bottom.

### 3. Placement

A part has an origin, a turn and a flip. Every shape of its footprint — pad, line, region,
caption — moves by the same rule: mirror along the local X when flipped, then turn, then
translate. Use `Placement`; do not write the trigonometry again.

Angles are the trap. A pad's own turn adds to the placement's (`Placement::angle`); a text
angle is stated against the board and does not add — a varistor turned 90 with its
designator at 270 reads up the board, not across it. The placement still moves the anchor,
because the attribute's point is stored in the part's frame; it does not turn the string.
Check which one the format means before drawing, and check it on a board that exists: a
turned string looks plausible on its own and only the export or the made board says which
way it goes.

*Test:* a part turned 90° and one flipped, both with an off-centre pad.

### 4. Pads

Resolve the aperture from (style, layer) with three rules:

- a zero-size shape means "no pad on this layer" — a surface-mount part says so this way,
  and drawing it anyway puts pads on both sides;
- a rounded rectangle the file does not radius takes a quarter of its short side;
- a polygon or an unmodelled shape falls back to a rectangle from its bounds, and the
  fallback is counted, not silent.

*Test:* one style with a zero-size shape on one layer, one rounded pad, one fallback.

### 5. Text

Text comes from three places: a footprint's own records, the design's captions, and a
part's reference designator kept as an attribute. All three are drawn with one call that
takes anchor, angle, cap height, stroke, mirror and justification.

Justification says which corner of the text box the point names — a record anchored at
`UpperRight` hangs its run down and to the left. Mirroring is a flag of its own; it is not
derived from the part being flipped.

*Test:* the same string at `LowerLeft`, `Center` and `UpperRight`, and one mirrored.

### 6. Drill

A drill layer is not artwork: a format may state holes as diameters on pad and via styles
and leave the geometry to the tool. The reader builds the drill layer itself, one circle
per hole, so the renderer can cut the copper above it.

*Test:* a pad and a via with a drill, counted on the drill layer.

### 7. Mask and paste

Most formats carry the mask and paste openings as a design rule, not as geometry. When the
reader has to derive them, the rule is: a mask opening per pad and per via on its side, a
paste opening only for a pad whose style draws on one copper side. The expansion is zero
unless the file states one.

*Test:* a through-hole pad gives two mask openings and no paste; a surface-mount pad gives
one of each.

### 8. Pours and polarity

Two different mechanisms, often confused:

- a **negative image** (`%LPC*%`, a clear object) erases copper drawn before it — resolve
  it in the reader by subtracting from the geometry, because the renderer groups objects by
  kind and cannot paint an erase at the right moment. Gerber clears are subtracted from
  regions, flashes, traces, arcs and polygons drawn before them; a cut pad or track becomes
  a region with holes, while an unsupported aperture or a failed boolean stays unchanged
  and `clear_over_artwork` counts it so a non-zero count names the remaining approximation;
- a **pour** is an outline plus a spacing rule, and the fill is computed by the tool:
  subtract every trace and pad grown by the spacing. A pour outline is *not* copper.

*Test:* a pour with one trace inside it; the trace must sit in a clearance channel.

### 9. Report

Every reader returns counters: skipped features by kind, unknown symbols, unsupported
commands. A feature the reader cannot model is a number in the report and a line in the
format page, never silence.

### 10. Determinism

Round the same way everywhere: nanometres, half away from zero. Sort what the file leaves
unordered by a stable key. A picture of the same board must not depend on hash order.

## Status

| Reader | Units | Layers | Placement | Pads | Text | Drill | Mask/paste | Pours | Report |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Gerber | `%MO` | `%LN`, extension | flashes | apertures, macros | — (strokes) | — | — | clear polarity | `ParseStats` |
| Excellon | `METRIC`/`INCH` | one drill layer | — | tools | — | native | — | — | `DrillStats` |
| ODB++ | `UNITS=` (absent = inch) | matrix | components | symbols + `uds_` | `T` + `fonts/` | native | native | surfaces + arcs | `FeatureStats` |
| IPC-2581 | `units` | `<Layer>` | components | `<LayerPad>` | — (strokes) | `<Hole>` | `<LayerPad>` | `<Contour>` + cutouts | `IpcStats` |
| DXF | `$MEASUREMENT`, `$INSUNITS`, `$LIMMAX` | `8` | — | `CIRCLE`, `SOLID`, `HATCH`, blocks | — | — | — | `LINE` loops | `DxfStats` |

A dash is a gap worth naming in the format's own page.
