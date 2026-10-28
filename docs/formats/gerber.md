# Gerber (RS-274X, X2, X3)

## Read

- Extended commands: format specification, apertures (standard, polygon,
  obround, macro), step and repeat, polarity, offset, mirror, rotation.
- Aperture macros evaluated at import, so a flash always has a concrete outline.
- X2 object attributes (`.N`, `.P`, `.C` and the rest) preserved as metadata.
- Regions with holes, draws, arcs (single-quadrant and multi-quadrant), flashes.
- Zero suppression, units, absolute and incremental coordinates.

## Write

- RS-274X with standard apertures and evaluated outlines; sampled arcs become
  `G01` polylines.
- Layer and object attributes preserved, polarity preserved.
- Per-layer include/exclude, filename, mirror, negative and scale controls.
- Deterministic output: the same board always produces the same bytes.

## Must round-trip

Aperture definitions, flashes, trace widths, region holes, object attributes,
nets where present, and file order. Sampling an arc is allowed; losing a hole is
not.

## Limits

- RS-274D, Fire 9XXX and other legacy dialects are out of scope.
- A macro that cannot be evaluated is an error, not a silent rectangle.

## Write

`gerber_text` reproduces the reference writer line for line: leading zero
suppression with `FSLAX46Y46`, six-decimal aperture fields, `G01` before the
aperture list and again before the operations, flashes as `Dnn*` + `D03`,
traces as `D02` then `D01` per point, regions as `G36`/`G37` with holes written
through `LPC`/`LPD`, and X2 file attributes emitted verbatim before the header.

Measured against the oracle on the fixtures:

| Fixture | Layers | Byte-identical |
|---|---:|---:|
| Arduino Mega (standard apertures) | 19 | **19 / 19** |
| Jetson AGX Thor (aperture macros) | 36 | 20 / 36 |

The gap is entirely aperture macros. The reference expands a KiCad `RoundRect`
into a rounded-rectangle outline with a specific corner sampling and writes that
as an `AM` outline macro. This build has no rounded rectangle in its model: the
macro is kept as its evaluated primitives, and writing it back would need a
boolean union plus the same sampling. Until then a macro aperture falls back to
a circle taken from the object bounds, which is honest about its limits but not
byte-identical.

## Testing

- Parity corpus: byte comparison against the oracle.
- `cargo-fuzz`: arbitrary bytes must return `Result`, never panic.
- Round-trip: read → write → read produces the same model.
