# ODB++

Declared limits and what happens above them: [limits.md](limits.md).

## Read

Implemented in `crates/odbpp`.

- Job directories, ZIP archives and gzipped tar (`.tgz`) archives, plus a
  folder that wraps exactly one such archive. An archive is unpacked to a
  temporary directory, read, and removed. The format is chosen by the magic
  bytes, not the extension: a ZIP named `.tgz` and a gzipped tar named `.zip`
  both read as what they are. Archive members are checked against path escape,
  symlinks, entry count and decompression bounds before anything is kept.
- `matrix/matrix` is authoritative for layer order, type and polarity. A layer
  directory is found by the matrix name lowercased, never by scanning.
- `steps/<step>/profile` is read as the `Profile` layer (`Outline`, side None)
  when `matrix/matrix` names no outline layer; an outline or border-named layer
  already in the matrix stays authoritative and the profile is not added beside
  it.
- Every job text file is decoded in the encoding the exporter used: UTF-8,
  UTF-16 or UTF-32 (BOM or alternating zero bytes), otherwise `chardetng`
  chooses a code page decoded by `encoding_rs` (Windows, DOS, ISO-8859, KOI8,
  GBK/GB18030, Shift_JIS, EUC, Big5), so component names, nets and `eda/data`
  never depend on a CP1251 guess. A job file with too few non-ASCII bytes for
  per-file detection (one Cyrillic net name in an otherwise ASCII `eda/data`)
  uses the code page detected from the job's component text.
- `steps/<step>/layers/<name>/features`: `P` pads, `L` lines, `A` arcs, `T`
  text and `S` surfaces (`OB`/`OS`/`OE` outer islands and `IB`/`IS`/`IE` holes);
  `F`, `@` and `&` lines are metadata. Every feature carries its clear polarity.
  An `A` record's trailing `cw` word is honoured: `Y` samples clockwise and
  `N` or an absent word counter-clockwise.
- A surface contour that joins its cutouts with doubled-back slits (KiCad writes
  pours and mask openings this way) is split at its repeated vertices into one
  outer ring and hole rings; a contour without a repeated vertex or with a
  same-turn loop is left untouched.
- Feature attribute definitions (`@<index> <name>`) are read for `.pad_usage`:
  a surface carrying that attribute and one hole-free contour becomes an
  outline flash, so KiCad's custom outline pads and their mask/paste openings
  keep the pad colour and identity instead of merging into the copper region.
  Identical outlines within 2 nm share one outline aperture and D-code. A
  marked island with holes stays a region.
- `steps/<step>/layers/comp_+_top/components` and `comp_+_bot/components`:
  `CMP` placement, `PRP` properties and `TOP` pins. Pin net indices resolve
  through the `#NET <index>` / `NET <name>` table in `steps/<step>/eda/data`
  when it is present, because the component records index that table; a job
  without `eda/data` falls back to `$<index>` lines in
  `steps/<step>/netlists/cadnet/netlist`. `$NONE$` and `unconnected-…` become
  `None` rather than fake net names.
- Symbols: `r`/`c` (round), `s` (square), `rect` with optional `xr` corner
  radius, `oval`, `e`/`el`, `h`, `donut_r`, `oct`, `th`, `tri`, `p`, and
  job-defined `uds_<name>` symbols read from `symbols/<name>/features`.
  Anything else is counted as an unknown symbol and the feature is dropped
  rather than guessed at.
- Pad `P` rotation records follow the job's exporter. Altium's record angle is
  measured from the symbol's vertical axis, so the model's counter-clockwise
  rotation is `angle - 90°`. KiCad writes the orientation negated, so a job
  whose `misc/info` names KiCad in `SAVE_APP` (or `ODB_SOURCE` when `SAVE_APP`
  is absent) uses `-angle`; other and absent sources keep the Altium rule.
- Text uses the job's `fonts/standard` when present, otherwise the model's
  stroke font; its cap height comes from the font-name suffix in millimetres.
- `attrlist` stackup metadata (dielectric, copper weight, thickness) is not
  parsed; the physical stackup stays empty.

### Nets

A feature's net comes from the job's `steps/<step>/eda/data` netlist. The file
states a name with `NET` and then lists the features that belong to it as
`FID C <layer index> <feature index>`; the feature index is the record's
position in the layer's `features` file, counted from zero over `P`, `L`, `A`,
`T` and `S` records. The reader keeps that position while it builds the layer
and stores the name in the object's `.N` attribute, which is the canonical
model's per-object net and the name DFM prints in a short. `LYR` gives the layer
order the indices refer to.

A feature listed under two different nets is a data problem: it is left
unattributed and counted once in the load summary, because either name would be
a guess. `$NONE$` and `No Net` are not names and are ignored. The per-feature
number field on the `P`/`L`/`A`/`S` records is not used: in the exports this
reader was checked against it is zero while `eda/data` carries the real map, and
the pad record's trailing numbers are orientation and rotation rather than a
net. A job with no `eda/data` has no imported names, so DFM falls back to the
geometric extractor.

Component pins use the `#NET` index table of `eda/data` when the job has one
and fall back to the `$` table of `steps/<step>/netlists/cadnet/netlist` when
it does not. Some Altium exports renumber the two tables differently, so the
indices in `comp_+_top`/`comp_+_bot` are only meaningful in the `eda/data`
table; the old reader followed the `$` table and reported wrong nets for every
pin on such a job.

### Units and symbols

A `UNITS=MM` or `UNITS=INCH` line sets the file's unit. When the directive is
absent the file is imperial: ODB++ defaults to inches. Symbol numbers are
thousandths of the file's unit (micrometres for `UNITS=MM`, mils for
`UNITS=INCH` and for an absent directive), so `r255.9055` in an inch job is a
6.5 mm round pad. Symbol values are rounded to whole micrometres after the
conversion: the sub-micrometre digits are exporter arithmetic, not a dimension.
Without the rounding a 0.5 mm pad written as `r499.999` became 499 999 nm and a
0.15 mm annular ring measured 149 999 nm against a 150 000 nm limit.

An Altium Designer inch export writes inch coordinates, mil symbols and no
`UNITS=` line anywhere in the job; reading it as millimetres made the whole
board 25.4 times too small. Components without `UNITS=` use the same imperial
default.

### Cross-check against Gerber

The Arduino fixture exists as both Gerber and ODB++ in the reference repository.
Both imports were poured and compared:

| Source | Pads | Copper area | Bounds |
| --- | ---: | ---: | --- |
| Gerber | 86 | 198.394 mm² | 79.424 x 49.960 mm |
| ODB++ | 86 | 198.394 mm² | 79.420 x 49.960 mm |

The 4 µm width difference is symbol rounding, not a parsing error.

## Scope notes

- Job directories and ZIP or `.tgz` archives; the matrix is authoritative for
  layer order and type, never the directory names.
- Every feature kind in `features` (`P`, `L`, `A`, `T`, `S`) is read, including
  user symbols and the job's own stroke font.
- `eda/data` carries per-object nets and `netlists/cadnet/netlist` carries
  component pin nets; component files carry placement, rotation, side and
  properties.
- Component outlines and stackup `attrlist` rows are not yet imported.

## Write (implemented)

`crates/odbpp::write` produces a job directory: `matrix/matrix` plus
`steps/pcb/layers/<name>/features`. Symbol sizes are written in micrometres,
matching the convention the reader assumes, so a job written here reads back
with the same geometry. Components are written to `comp_+_top`/`comp_+_bot` with
`CMP`, `PRP` and `TOP` records, and their nets to `netlists/cadnet/netlist`.

### Every shape is exported

A flash is written whatever its aperture: the shape either names a symbol this
reader parses back to the same geometry, or its rings become closed contours.

| Shape | Written as |
| --- | --- |
| circle | `r<d>` |
| square-cornered unrotated rectangle | `rect<w>x<h>` |
| unrotated rounded rectangle | `rect<w>x<h>xr<r>` |
| unrotated obround | `oval<w>x<h>` |
| unrotated eight-vertex polygon | `oct<d>x<d>` |
| unrotated square donut | `donut_r<outer>x<inner>` |
| unrotated four-spoke thermal | `th<outer>x<inner>x<gap>x<spoke>` |

Every other shape - a rotated pad, a chamfered or round-cornered rectangle, a
three- or six-vertex polygon, a D-pack, a home plate, an explicit outline, a
macro, or a donut and thermal whose parameters the symbol cannot carry - is
written as one closed surface per ring from `ApertureShape::outline()`:
`S P 1`, `OB`/`OS` per point, `OE`, `SE`, all offset by the flash position. A
multi-ring outline, such as a D-pack's pads, a donut's band, a thermal's spokes
or a macro's primitives, becomes one surface per ring; the reader turns each
into one region, which is the same copper.

A `Region` object is written as one surface: the body as an outer `OB`/`OS`/`OE`
island and each hole as an inner `IB`/`IS`/`IE` boundary in the same `S` block.
A surface with several disjoint outer islands becomes several regions; only an
inner boundary is a hole. A clear region says `S N`, the polarity the reader
turns back into a clear region, and the `F` count counts the surface once
however many contours it holds.

### Lines, arcs and polygons

A line takes its width from the symbol it names, so a trace whose aperture has
no symbol, or whose width is zero, gets a synthetic `r<d>` symbol of its own.
Without it the first was dropped and the second came back as wide as its
aperture. Every segment of a polyline is written, not only the first.

An arc whose hint still fits its samples becomes one `A` record and reads back
as an arc; a clockwise arc swaps its ends because the writer emits no `cw` word
and the reader's absent default is counter-clockwise. An arc without a usable hint is written as its stroked edges
and reopens as one trace per edge: there is no circle left to name. A closed
polygon is written as one closed surface, `S P 1` with its ring and `SE`, so it
reopens as a region with the same outline rather than a chain of traces. ODB++
has no stroked-polygon primitive, so the surface carries the ring and not the
stroke width.

`P`, `L`, `A` and `S` records carry the object's polarity, `P` or `N`, which the
reader turns back into `clear`. Pads, lines, arcs and surfaces therefore keep
their clear flag.

`ApertureShape::Unsupported` is the only shape that carries no geometry at all,
so its flash is the only object left out for its shape. Any object with no
writable geometry is counted in a `#` comment in the features file, and the `F`
count is the number of features the body actually holds, contours and holes
included in their surfaces.

Round trip on the Arduino Mega board: 19 layers written, read back, poured —
**86 compounds, 198.394 mm², 79.424 x 49.960 mm**, identical to the Gerber import
of the same board.

Round trip on sample's top copper: **3407 objects in, 3407 out**. The 1236
flashes reopen as 1093 pads and 143 region contours, the 15 regions stay
regions, and the 2156 traces stay traces. No object is dropped.

## Write notes

- Output is a job directory: `matrix/matrix` plus `steps/pcb/layers/...` and the
  component and netlist members. No ZIP or `.tgz` archive writer is included.
- Matrix layers, features, drills, nets and components are written; stackup
  `attrlist` rows are not.
- The geometry subset the reader accepts is written back, so a round trip is
  exact.

## Must round-trip

Layer order and type, nets, component placement and pins, drill layers and
geometry.

## Symbols and features

Symbols read from a features file: `r`/`c` (round), `s` (square), `rect` with an
optional `xr` corner radius, `oval`, `e`/`el` (ellipse, drawn as a stadium),
`h` (hole), `donut_r`, `oct`, `th` (thermal: the spoke width becomes an angle at
the rim), `tri` and `p` (regular polygon). A symbol this build does not know
leaves the pad out and is counted in `unknown` rather than guessed.

Features read: `P` (pad), `L` (line), `A` (arc), `T` (text, drawn with the
job's `fonts/standard` when present and the model's stroke font otherwise; the
cap height comes from the font-name suffix), and `S`/`OB`/`OS`/`OC`/`OE`/`SE`
surfaces with inner `IB`/`IS`/`IE` boundaries. `F`, `@` and `&` lines are
counts, nets and attributes: metadata, not geometry.

## The `xr` corner radius

`rect<w>x<h>xr<r>` is the one symbol family that costs a pad when it is not
understood, and it is worth a test of its own: a CAM tool of record reads it as
an unknown shape and drops the pad without a word — 139 of 1 239 on the top
copper of the Altium-exported test board. This reader draws it as a
`RoundedRectangle` and counts anything it truly cannot read in `unknown`.

On that board the features file says 1 239 pads and 2 156 lines on the top
copper; the reader reports the same, with `unknown` zero.

## Testing

- Parity corpus: model comparison and archive comparison against committed golden files.
- Round-trip: read → write → read produces the same canonical board.
- A features file with a `rect…xr…` symbol must produce one pad and no unknown.
- A synthetic job with an `eda/data` netlist must give each feature the name the
  file states, count two names once each, leave a feature named twice
  unattributed with one conflict, and name nothing when the netlist is absent.
