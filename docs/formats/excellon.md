# Excellon

## Read

- Header with units, format, zero suppression and tool definitions.
- Drill hits, slots and routed mill paths.
- Plated and non-plated files, kept as separate drill layers.

## Write

- Decimal Excellon with an explicit tool table.
- Hits and slots in file order, canonicalised per tool diameter.
- Mill tabs for panel separation.

Tools are canonicalised per file by diameter: the tool number is local metadata
and never leaks into the canonical model, where a drill hit carries its diameter
directly.

## Must round-trip

Tool diameters, hit positions, slot endpoints and width, plating, and the
distinction between a drill layer and a mill layer.

## Write

`excellon_text` numbers tools by diameter, emits `METRIC,TZ` and `G90`, one
`TnnC<diameter>` line per tool, then groups hits and routed slots under their
tool. It is byte-identical to the reference writer on both fixtures: 1/1 file on
the Arduino Mega and 1/1 on the Jetson board.

## Testing

- Parity corpus: counts, positions and byte output against the oracle.
- `cargo-fuzz`: arbitrary input must not panic.
