# Excellon

Declared limits and what happens above them: [limits.md](limits.md).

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

## Write details

`excellon_text` numbers tools by diameter, emits `METRIC,TZ` and `G90`, one
`TnnC<diameter>` line per tool, then groups hits and routed slots under their
tool. It is byte-identical to the reference writer on both fixtures: 1/1 file on
the Arduino Mega and 1/1 on the board-D board.

## Altium NC Drill

Altium writes a dialect that differs from the plain form in four places, all of
which the parser handles:

- `;FILE_FORMAT=4:3` states the number: four integer digits, three decimals.
  The total width is the sum, and a shorter number is padded on the side the
  unit line names.
- `METRIC,LZ` means leading zeros are written, so the suppressed ones are
  trailing and the number is padded on the right. `TZ` is the other way round.
  Without a stated format the parser keeps its older reading (an integer is
  already in the declared decimals).
- `T1F00S00C0.300` puts feed and speed before the diameter; the code is the
  leading number and the diameter follows the first `C` after it.
- `;TYPE=PLATED` and `;TYPE=NON_PLATED` mark the tools that follow, so one file
  can mix plated and non-plated sections.

Coordinates may repeat only one axis (`X1234` or `Y5678`); the other keeps its
previous value. The fixture `board-A.TXT` has 686 hits and 174 of them
are written that way, so a parser that requires both axes loses a quarter of the
holes.

Altium's companion files — `.DRR`, `.REP`, `.EXTREP`, `.LDP`, `.RUL`, `.apr`,
`.APR_LIB` — are reports, layer maps and design rules, not artwork. Opening one
returns "no Gerber or Excellon layers were found" with a note saying what it is.

## Testing

- Parity corpus: counts, positions and byte output against committed golden files.
- `cargo-fuzz`: arbitrary input must not panic.

## Writer options

| option | default | values | what changes |
| --- | --- | --- | --- |
| units | `mm` | `mm` / `mil` | `METRIC` or `INCH`. A mil file has four decimals, so the last digit is 0.1 mil (0.0001 in); the geometry is never rounded to a whole mil. |
| format | `auto` | `auto` / `2:4` / `3:3` | The integer and decimal digits of a coordinate. `auto` is 3:3 in millimetres and 2:4 in inches, which is what the units imply; a chosen pair also sets the decimal fraction's digits. |
| zeros | `decimal` | `decimal` / `leading` / `trailing` | `decimal` writes a point. `leading` (`LZ`) and `trailing` (`TZ`) write a fixed field — 3:3 mm or 2:4 in — state it in `;FILE_FORMAT`, and suppress the end the header names. The reader pads the same end back. |
| files | separate | separate / one file | `separate` is one document per drill layer. `one file` merges the layers, groups the tools under `;TYPE=PLATED` and `;TYPE=NON_PLATED`, and names the document after its folder (`board.drl`). |
| slots | routed | routed / `G85` | `routed` is `G00` / `M15` / `G01` / `M16`. `G85` writes a straight two-point slot as one `X..Y..G85X..Y..` line; arcs, polygons and regions stay routed because G85 has no form for them. |

The defaults produce the bytes of the golden fixtures.
