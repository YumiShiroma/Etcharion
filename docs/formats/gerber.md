# Gerber

Declared limits and what happens above them: [limits.md](limits.md).

The rules every reader follows — units, layers, placement, pads, text, drill, mask,
pours and the report — are on [import-conventions.md](import-conventions.md). (RS-274X, X2, X3)

## Read

- Extended commands: format specification, apertures (standard, polygon,
  obround, macro), step and repeat, polarity, offset, mirror, rotation.
- Aperture macros evaluated at import, so a flash always has a concrete outline.
- X2 object attributes (`.N`, `.P`, `.C` and the rest) preserved as metadata.
- `%TO.N` becomes the object's net in `.N`; the attribute stays in force until
  `%TD*%` clears the set or `%TD.<name>*%` deletes one entry.
- `TF.FileFunction` decides the layer kind and side when it is present; the file
  name is only the fallback, so a sender that names a file `.gbr` still lands on
  the right layer. A named copper layer whose file name leaves the side open
  takes it from `G04 Layer_Physical_Order=`: lowest is top, highest bottom,
  the rest inner. The same marker types serial-named copper layers.
- Regions with holes, draws, arcs (single-quadrant and multi-quadrant), flashes.
  A `G36` contour whose cutouts are joined by doubled-back slits (KiCad writes
  pours this way) is split into an outer ring and real hole rings before it
  reaches the model, so the same copper triangulates as its Gerber peers.
- Zero suppression, units, absolute and incremental coordinates.

### Object nets

`%TO.N,<name>*%` states the CAD net of the objects that follow. The reader
attaches it to every flash, draw, arc and region created while the attribute is
in force, exactly like the other object attributes; regions are not an exception
because the specification attaches the dictionary in force at `G36` to them too.

An attribute value is a list of comma-separated fields. `.N` takes the first
field as the net name, so `%TO.N,VCC,EXTRA*%` is the net `VCC`; the remaining
fields are further net names the single-name model cannot hold and are left
unread. A comma inside a name is not a field separator: the specification writes
it as `\u002c`, and the reader keeps that text verbatim, as it keeps quotes.
`%TO.N,*%` is an empty name, which means "no net", and `%TO.C` is a component
attribute, not a net.

`%TD*%` clears the whole object dictionary; `%TD.<name>*%` removes one entry. A
`TO` command with no name or no comma is malformed: the lenient reader skips it
and counts it in `ParseStats::attribute_errors` rather than refusing the file.

## Write

- RS-274X with standard apertures and evaluated outlines. An arc that kept its
  centre and direction is written as `G02`/`G03`; an arc whose samples no longer
  fit its circle, or one built from samples alone, falls back to `G01` chords.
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

## Write details

`gerber_text` reproduces the reference writer line for line: leading zero
suppression with `FSLAX46Y46`, six-decimal aperture fields, `G01` before the
aperture list and again before the operations, flashes as `Dnn*` + `D03`,
traces as `D02` then `D01` per point, regions as `G36`/`G37` with holes written
through `LPC`/`LPD`, and X2 file attributes emitted verbatim before the header.

Measured against the committed golden files on the fixtures:

| Fixture | Gerber files | Byte-identical |
| --- | ---: | ---: |
| Arduino Mega (standard apertures) | 18 | **18 / 18** |
| board-D AGX Thor (rounded pads) | 35 | 27 / 35 |

The gap is rounded pads and two fallback apertures.

KiCad writes every rounded pad as a `RoundRect` macro, which this reader now
normalises into a rounded rectangle and writes back as an `AM` outline. The
outline is correct but not identical: the reference samples the corner arcs with
about one degree of overlap, and this build uses the frozen constants from
ADR 0004. Fitting the reference means reproducing gerbonara's sampler.

Two files (`User_Eco1`, `User_Eco2`) carry one extra aperture here: a flash whose
macro did not reduce to a shape falls back to a circle from its bounds, and the
reference had a usable outline for it.

## Testing

- Parity corpus: byte comparison against the frozen expectations.
- `cargo-fuzz`: arbitrary bytes must return `Result`, never panic.
- Round-trip: read → write → read produces the same model.

## Commands

Every command that carries geometry is read: `FS`, `MO`, `AD`/`AM` (macros are
evaluated; `RoundRect` and a single-polygon macro reduce to a shape), `LP` with
clear polarity resolved against the copper drawn before it (regions cut their
own outline; pads, traces, arcs and polygons cut by a later clear become regions
with holes, and unsupported or failed cuts are counted in `clear_over_artwork`),
`SR` step-and-repeat, `LM`/`LR`/`LS` mirroring, turning and scaling apertures
and replayed blocks around their flash point without moving the flash itself,
`AB` block apertures (nestable and inheriting outer apertures) replayed at the
flash, the image commands `IP`/`OF`/`SF`/`MI`/`AS`/`IR`/`IO`, and the legacy
`G70`/`G71` unit words and `G90`/`G91` absolute/incremental coordinates.

Two legacy words are ignored on purpose: `%IN*%` (image name) and `%PF*%`
(plotter film). Neither carries geometry. A negative image (`IPNEG`) sets the
layer's polarity; the reader does not invert the geometry, because a negative
film is a property of the film, not of the copper, and the GPU scene currently
does not composite negative-layer polarity (clear-polarity primitives are
counted in `Scene::skipped_clear`).

A macro whose primitives union into one ring without holes becomes an `Outline`
aperture, which transforms as points at any angle; a macro with two islands or a
hole stays a primitive list, because an outline is one ring.

`ParseStats::unsupported_commands` is therefore zero on every file of the
corpus, and it only moves for an aperture macro a transform cannot rebuild.

## Altium extensions

Names such as `board-A.GTL` say nothing in the stem, so the extension
carries the layer function: `GTL`/`GBL` copper top and bottom, `GTS`/`GBS`
solder mask, `GTO`/`GBO` silkscreen, `GTP`/`GBP` paste, `GKO` the board shape
(Altium keeps it on the keep-out layer) and `GM1` a mechanical drawing. A name
that states its own function — `board-Edge_Cuts.gm1` — wins over the extension.

## Counting shapes, not objects

`ParseStats` counts what the file *asked for*: `flashes` are `D03` operations,
`draws` and `arcs` are `D01` runs by interpolation, and `regions` are `G36`
blocks. `objects` counts what the model kept, and the two differ on purpose — a
reader that joins a run of `D01` into one polyline, or subtracts a clear pour and
unions the remnants, ends with fewer objects than operations.

The distinction is what makes a report comparable. On the sample export set the
four counters agree, file for file, with a fabrication tool's own report:

| file | flash | draw | arc | region |
| --- | ---: | ---: | ---: | ---: |
| GTL | 1 239 | 2 156 | 0 | 111 |
| GBL | 1 158 | 2 512 | 0 | 85 |
| GTO | 0 | 4 984 | 112 | 15 |
| GBO | 0 | 3 970 | 18 | 27 |
| GTS | 1 233 | 16 | 0 | 4 |
| GBS | 1 158 | 0 | 0 | 2 |
| GTP | 466 | 0 | 0 | 0 |
| GBP | 385 | 0 | 0 | 0 |

`draw` is the one number that is not portable: a writer that splits every
polyline into single segments reports 9 397 for `GTL` where the file has 2 156
runs. Comparing totals across readers hides that; comparing flashes, arcs and
regions does not.

## Writer options

The dialog and the CLI choose what the writer emits. The defaults are the bytes
the golden fixtures pin; every other value is a separate path.

| option | default | values | what changes |
| --- | --- | --- | --- |
| units | `mm` | `mm` / `mil` | `%MOMM` or `%MOIN`. A mil package is an inch file: the coordinates and the aperture sizes are inches, because `%ADD` carries the file's unit. `%ADD10C,0.039370*%` is a 1 mm tool in a mil file. |
| precision | `4:6` | `4:4` / `4:5` / `4:6` | Four integer digits and four, five or six fractional ones (`%FSLAX44Y44` …). Coordinates are rounded to 0.1 µm, 0.01 µm or 1 nm; in inches the last digit is 1e-4, 1e-5 or 1e-6 in. Aperture sizes stay decimal millimetres (inches in a mil file). |
| names | as the layer | as the layer / Protel / KiCad | `as the layer` writes `<layer>.gbr`; `Protel` writes the canonical extension of the kind and side (`.gtl`, `.gbl`, `.gtp`, `.gm1`, …); `KiCad` writes `<stem>-F_Cu.gbr`, `-B_Paste`, `-Edge_Cuts`, `-In1_Cu`, `-PTH.drl`, … |
| X2 attributes | on | on / off | `off` drops the layer's informational `%TF` set and keeps `FilePolarity` and `GenerationSoftware`, which the writer adds itself. |

A layer name that already ends in a Gerber function extension gives
`<stem>-<function>.gbr` as the layer file, so `sample.GTP` becomes
`sample-GTP.gbr` and no name carries a doubled `.gbr`.
