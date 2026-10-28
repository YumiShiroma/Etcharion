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

## Testing

- Parity corpus: byte comparison against the oracle.
- `cargo-fuzz`: arbitrary bytes must return `Result`, never panic.
- Round-trip: read → write → read produces the same model.
