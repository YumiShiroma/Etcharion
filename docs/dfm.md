# DFM

The design rule engine answers one question for a shop: *can this board, or this
panel, be built by this process?* It is not a schematic rule checker and it does
not edit geometry without being asked.

## Shape of the engine

```text
profile (fabrication limits, from a fabricator table or hand edit)
   +
stream  (which rules run, with per-rule enable / severity / limit overrides)
   +
board or panel (canonical model)
        |
        v
immutable findings: rule, severity, layer, measured value, limit, position
        |
        +--> DFM and Reports windows
        +--> JSON report
        +--> Markdown report
        +--> CLI exit code for CI
```

## Implemented rules

| Rule | What it measures | Severity |
|---|---|---|
| `board.size` | board bounds against the profile's min and max | error |
| `copper.trace_width` | stroke width of every copper trace and arc | error |
| `drill.diameter` | every drill and slot diameter | error |
| `copper.copper_to_edge` | bounding-box inset from the outline | error |
| `copper.spacing` | distance between copper in two different groups; a same-group pair is a connection and an extracted net id can only silence a pair | error |
| `drill.annular_ring` | copper web between a drill and its pad, matched by position | error |
| `drill.no_pad` | a drill with no copper pad at its centre on any layer | error |
| `via.aspect_ratio` | board thickness divided by drill diameter | error |
| `mask.expansion` | mask opening smaller or larger than the copper pad it exposes, with a 2 µm rounding allowance; a negative value can be an intentional mask-defined pad | warning |
| `silkscreen.min_width` | silkscreen stroke width | warning |
| `silkscreen.pad_clearance` | silkscreen touching or inside a mask opening | warning |
| `mask.web` | web between two solder-mask openings over different copper groups | warning |
| `drill.hole_to_hole` | copper web between two drilled holes | error |
| `via.diameter` | drill of a hole the drill file marks as a via against the profile's via range | error |
| `copper.pth_clearance` | copper on an inner layer against a plated hole | error |
| `copper.npth_clearance` | copper on any layer against a non-plated hole | error |
| `copper.scored_edge` | copper inset from the edge when a `V-Cut` layer marks a scored job | error |
| `assembly.reference` | duplicate reference designators | error |
| `assembly.missing` | component with no value or footprint | warning |
| `assembly.component_outside` | component origin outside the board outline | warning |
| `via.microvia_drill` | a hole in the laser range on a multilayer board | info |
| `mask.copper` | copper in another group close to a mask opening it does not expose | warning |
| `paste.stencil_wall` | paste opening area divided by its perimeter | warning |
| `paste.area_ratio` | opening area against its wall area at the stencil thickness | warning / info |
| `via.microvia_aspect` | a microvia whose derived aspect exceeds the profile limit (error), or one with no span or no stackup (info) | error / info |
| `via.microvia_land` | capture and target land and drill of a derived microvia against the optional fabricator guideline fields | error / info |
| `stackup.dielectric` | the thinnest dielectric row between adjacent copper rows against the profile minimum; no dielectric thickness at all is one info row | error / info |
| `outline.missing` | no outline layer at all | warning |
| `copper.short` | one connected piece of copper that carries more than one **imported** net | error |
| `copper.junctions` | how many junctions the extractor numbered inconsistently, with a pointer to connect a netlist | info |
| `netlist.conflict` | pads the IPC-D-356 netlist and the artwork name differently, once; the artwork keeps its name | warning |
| `copper.pour_spacing` | positive clearance between a pour boundary and copper of another net; a touch is either a connection or the group short above | error |

Panel handling rules run on the array rather than on the artwork, through
`dfm::panel::check`, which takes the panel outline, one box per image and the
numbers the specification carries. They are separate from `Board` rules because
an array is not a board: the same source may be panelized a dozen ways.

| Rule | What it measures | Severity |
|---|---|---|
| `panel.edge_clearance` | material between an image and the panel edge | error |
| `panel.rail_clearance` | rail width, or the absence of rails when a profile requires them | error |
| `panel.board_to_board` | narrowest gap between neighbouring images | error |
| `panel.tab_width` | width of a bridging tab | error |
| `panel.fiducial_count` | fiducials against the assembly minimum | error |
| `panel.vscore` | V-score seam width | error |
| `panel.mouse_bite` | perforation drill against the fabrication minimum and maximum | error |
| `panel.bad_board` | images deliberately marked bad, recorded for the fabricator | info |

An array with no rails is not asked to carry fiducials: there is nowhere to put
one, and a finding for a mark nobody requested is noise.

`copper.copper_to_edge` uses bounding boxes, which is conservative: a rotated object
whose box touches the edge is reported even if its copper does not.

`copper.spacing` narrows pads and traces with an R-tree, then runs the exact
distance between outlines. A flash is expanded through its aperture outline
first, because comparing two centres would overstate the gap by the pad size —
the opposite of what the rule is for.

### Geometry: edges, not boxes

A clearance is the shortest gap between two pieces of copper. Two shortcuts are
tempting and both are wrong: the distance between centres ignores the pad size,
and the distance between bounding boxes is *shorter* than the truth for anything
that is not an axis-aligned rectangle — a trace at 45°, an oval pad, a rotated
part. Because a box is never larger than the shape it encloses, a box rule can
only invent violations, never hide one: it is conservative in the wrong
direction, and on OpenAir-Max it reported three times as many mask-to-copper
pairs as the exact model.

`crates/dfm/src/shape.rs` builds the shape the reference engine builds: a trace
is its centreline stroked with a round pen of half its width (a Minkowski sum), a
flash is its aperture outline, a region is its ring with its holes. The distance
is the smallest segment-to-segment distance between the rings, less the two pen
radii, and zero when one shape lies inside the other. A flash or a region is a
closed ring: the edge from its last point back to its first is copper like the
rest, and leaving it out made a trace landing on a rotated pad's corner measure
to the far side of the pad instead of to the edge it crosses. Only a closed shape
can contain anything: the points of a bent trace form a polygon if they are taken
as one, and a pad would otherwise test "inside" a trace it merely passes near.

### A measurement at the minimum

A Gerber coordinate keeps four decimals, a 100 nm grid, and a clearance is the
difference of two rounded points. A conductor drawn exactly to the profile's
minimum can therefore measure a fraction of a micrometre short, and comparing
the integer nanometres exactly reports a site whose measured and limit columns
both print `0.1000 mm`. Every board rule that compares a measurement with a
minimum uses `CLEARANCE_TOLERANCE_NM` (1 µm): a value within that allowance of
the limit meets it, and only a value below the allowance is a finding. Maximum
checks do not use it, because exceeding a maximum is not made harmless by
rounding.

One micrometre is ten times the 100 nm grid and still below the smallest step a
fabricator controls, which is measured in tens of micrometres. It is also small
enough to leave real errors visible: on the customer IPC-2581 document the
rounding cluster ended at 879 nm short and the next gap was 2 258 nm short, so
the 1 µm allowance removes the first and keeps the second. `mask.expansion`
keeps its separate 2 µm allowance because a mask opening is matched to a pad
outline rather than measured as a copper-to-copper distance.

### Connectivity before clearance

Clearance and a short are two questions, not one measurement. KiCad's DRC skips
same-net pairs and lets its connectivity engine decide what belongs together;
Altium's clearance rule defaults to "Different Nets Only". A short is its own
violation. The engine follows that split.

`crates/dfm/src/connectivity.rs` groups copper per layer with a union-find over
the same stroked shapes: two outlines join when they touch or lie within **2 µm**
of each other. The allowance is the same one the mask rules use, and for the same
reason: Gerber keeps four decimals, so a trace drawn to a pad edge can land a
fraction of a micrometre short once aperture and coordinates become integer
nanometres. A group carries the set of nets its members were given:

- one net, or none, is a conductor; `copper.spacing` is measured only between
  two groups whose single known nets differ;
- more than one **imported** net is one short, reported once per group as
  `copper.short` with both net names (the artwork's `.N` name when it exists,
  otherwise the imported id) and one representative point — not once per
  touching pair;
- more than one **extracted** net is a junction, not a short. The extractor
  joins centre lines, so a pad and the trace it sits on, or a pour and the
  fragments inside it, can carry several numbers while being one conductor. All
  such groups become one `copper.junctions` info row carrying the count and the
  sentence «N junctions where the extracted net numbers disagree; extraction is
  approximate, connect a netlist for short checking». No `copper.short` row is
  emitted for extracted nets at all;
- a group with no net at all cannot prove a short either; it contributes at most
  one `copper.unattributed` info line with its object count, so incomplete
  extraction is visible without becoming hundreds of errors. When the source is
  `imported`, every unnamed conductor is reported, including a lone pad, so a
  file that names only part of its copper says how much stayed unattributed.

A pour's outer ring surrounds every pad it isolates. When the ring contains an
object, the group pass also checks the pour's holes; a pad inside a clearance
hole is not inside the copper. The same split applies to solder mask: an opening
whose exposed pad is in the neighbour's group is the point of the opening and
stays silent, a mask web between openings over different groups is `mask.web`,
and copper in another group that the opening does not expose is `mask.copper`.
A tightening within 2 µm is forgiven when either side has no net, because the
extraction cannot prove two nets; a known different net is still reported.

Boxes still appear, as the R-tree key. They decide who is worth measuring, never
the answer. Two properties make that safe and fast: a box distance is a lower
bound on the true distance, so `box >= limit` may skip a pair; and the segments
of each ring are boxed and sorted once per object, so a pour with thousands of
segments costs a binary search rather than a full sweep.

Pours are separate. A pour's box covers the layer, so a box query cannot narrow
anything; the rule indexes the pour's boundary segments instead, including hole
rings. A trace inside a pour hole is therefore measured against the hole, which
is exactly where a clearance violation lives. The rule now measures only a
positive gap: a touch is the group pass's `copper.short` when two nets are
involved, or a connection otherwise. When a measured shape is a stroked trace,
the finding points at the stroke edge, not at the centreline.

`mask.web` and `drill.hole_to_hole` are pairwise rules over openings and holes. The
hole rule is a plain sweep: drill counts are small enough that an R-tree would
cost more than it saves.

Assembly checks need no profile: a duplicate reference, an empty value or a part
placed outside the outline is wrong for every fabricator.

`silkscreen.pad_clearance` compares ink with **pads**, not with mask openings:
ink over a trace is ordinary artwork, ink over a pad is a defect. The gap is
measured from the ink's edge, with its stroke width taken into account, and the
row counts the objects that actually touch a pad.

`mask.expansion` is two-sided, as the profile is: an opening below the minimum
leaves resist on the pad, one above the maximum bleeds solder. The opening is
matched to the copper whose outline contains it, or sits inside it — the pad,
not a trace that merely crosses the box — then by the smallest per-side
difference and place. A flash is preferred when both a pad and a trace are
contained, so a short trace segment inside a large opening does not report its
own width. Expansion is measured per side from the two bounding boxes, ignoring
an axis where the copper is more than twice the opening: that is a trace running
through, not a pad. An opening with no copper beneath it is intentional and
skipped; a **clear** object is a hole in the film, not an opening, and the
reader drops it before this rule sees the layer. Both comparisons carry a
**2 µm** rounding allowance: the template's 0.025 mm is written as four decimals
in Gerber, so a nominal opening arrives as 0.0249 or 0.0251 mm once the aperture
is converted to nanometres; 2 µm covers that and is far below the published
25 µm mask step, so a measurement within 2 µm of a limit is treated as at the
limit. An opening smaller than its pad (a **negative expansion**) is reported
even when the profile quotes no minimum. That is not automatically a defect: a
**mask-defined pad** deliberately uses a smaller solderable area, common on an
RF filter's ground paddle or a large tab, and the fabricator accepts it. It stays
a warning because the profile's minimum is the usual rule and the same shape can
mean resist on a pad; the message names the intentional case, and the finding
can be waived with a reason. One template value is a **minimum**; the maximum
stays unset and is not checked until the user writes one. A stage-1 profile that
copied 0.025 mm into both fields keeps that value on disk, but the rule
recognises the template-sourced mirror, treats the maximum as unset, and so the
old profile is not silently re-read as a range. `silkscreen.pad_clearance` indexes mask
openings by box, then uses outline distance or containment, so a stroke inside an
opening is caught even when it never touches the outline.

`via.aspect_ratio` reports a drill against the smallest diameter the profile's
aspect limit allows, so the finding points at a hole that can be changed rather
than at a ratio.

`drill.annular_ring` compares the pad radius with the drill radius. Pads and drills
share a centre in every format this build reads, so the rule is a positional
lookup. Polygons, outlines and macros have no single radius and are skipped
rather than guessed at. The limit is chosen per copper layer: a top or bottom
layer uses `annular_nm`, an inner layer uses `annular_multilayer_nm` when set
and `annular_nm` otherwise. Each ring is compared with the limit for its own
layer and the finding names the layer with the worst violation (`ring − limit`),
not the narrowest ring. An outer 0.030 mm ring therefore fails a 0.050 mm
external limit even while an inner 0.030 mm ring passes a 0.025 mm internal one.

Connectivity is passed to `run_with_nets` as `Nets { map, source }`, where the
map runs from `(layer, object)` to a net id. The DFM crate does not depend on
the netlist crate: the caller that has connectivity supplies it, which keeps the
graph unchanged. `NetSource` says whether those ids came from a file or from the
extractor, and the report header prints the count with that word — `Nets: 368
extracted` or `Nets: 368 imported`, `Nets: not checked` without connectivity.

### Where the map comes from

A reader that carries names writes the file's name into each copper object's
`.N` attribute. `etcharion_dfm::imported_nets(board)` turns those names into the
map, one id per distinct name across every copper layer, and marks it
`Imported`; the CLI's `dfm` and the UI's DFM job try it first and fall back to
the extractor only when no copper object names a net. The header therefore says
what the run had: an ODB++ job whose `eda/data` netlist names its features, an
IPC-2581 document whose `Set net` scopes name theirs, and a Gerber file whose
`%TO.N` object attributes name its copper are all `imported`, while a Gerber
file without `%TO.N` prints `extracted` and no connectivity prints
`not checked`. A Gerber object that carries no name is not guessed: it stays out
of the imported map, and a mixed file reports each unnamed conductor as
`copper.unattributed` with its object count. The Gerber specification allows an
object to name several nets; the model holds one name per object, so the reader
keeps the first field and leaves the rest unread.

A Gerber set has no names at all. `etcharion dfm <folder> --netlist <file>`
reads an [IPC-D-356A test netlist](formats/ipc-d-356.md), matches each record's
point to the pad that contains it within 5 µm, and gives that pad the net name.
A through-hole record names the pad on every copper layer, because the barrel is
one conductor; a negative plane is skipped, because its flash is a clearance
opening rather than copper. Without the flag, a folder that holds exactly one
file whose head names IPC-D-356 is used automatically.

The DFM panel attaches the same file without the command line. The dock has
two states. Before a run it is one summary line, `DFM · Custom 1 · not run`
(or `DFM · no profile · not run`), one primary **Run DFM**, and a closed
**Setup** row; when an earlier report exists for the same board, a quiet
`Last run · 2 min ago` sits under the line. After a run the age is the kicker,
the line becomes `Custom 1 · 18 limits · 634 imported (netlist, propagated) ·
38063 objects`, the three headline counts take the theme's severity colours
with a green zero error count, and the waived scope reads `12 waived · 3 rules
· 2 layers`. The three rules with the most findings follow, ordered by count and
each opening the checklist's search on that rule, then **Open checklist** as the
primary action with **Run DFM** and **Waive…** beside it. The counts filter by
severity. **Setup** stays collapsed in both states and remembers whether it was
opened for the session: its summary names the limit sources and the netlist
(`17 template · 1 IPC · 0 manual · 11 not checked · 634 imported (netlist,
propagated)`), and opening it shows the profile with its origin chips (template,
level, foil, IPC class), **Edit…** and **New profile**, the limits table, and the
netlist file with its matched and propagated counts. With no profile the Setup
row offers **New profile** without being opened.
**Limits** lists the editor's 29 rows with a source column (`template`, the
standard such as `IPC-6012F`, `manual`, `not checked`) and a trailing count line
that opens the profile window; clicking any row does the same. At the dock's
normal 430 points the source is a third column; below 340 each row takes two
lines, with the value on the first and `● template` or `● IPC-6012F` under it,
the summary line wraps, and the result actions stack one per row, so no row
asks the dock to grow. **Netlist** is one line with the count and the source the
report recorded — `634 imported (netlist, propagated)` or `368 extracted` — and
one action: **Attach IPC-D-356…** when no file is attached, **Replace…** when
one is, with **Remove** in a small menu. The picker lists `.ipc`, `.d356`, `.net`
and `.txt` files, and a file whose head does not name the format is refused with
the reader's message. Attaching while a report is open runs DFM again; with no
report it arms **Run DFM**. Opening a Gerber folder with exactly one netlist
attaches it and says so in the status line, while more than one is left alone
and listed in the picker. The attachment is parsed beside the board, not written
into it: the next run applies the names to a copy for the report, so **Remove**
returns the next run to extracted connectivity. No archive field is added; a
saved project keeps only the board and the user re-attaches the file after
reopening it. The footer is outside the scroll body and reads `38063 objects ·
11 layers`, with the stale note beside it once the board moves. The old
always-visible limits table, netlist block and findings placeholder are gone:
the pre-run emptiness is answered by the Setup summary instead.

The names then travel through the connectivity groups the clearance and short
rules already build: a group with exactly one name gives it to every pad, trace,
arc and region in that conductor, so a trace touching a named pad is no longer
anonymous. The header says `Nets: 634 imported (netlist, propagated)`, and the
report counts `netlist: N pads did not match the artwork`. A group with several
netlist names is still one `copper.short` naming all of them. A group whose one
artwork name meets a netlist name is a data problem, not a short: the artwork's
name reaches every member and one `netlist.conflict` says which names met. A
group no name reaches stays `copper.unattributed`; the netlist block reports how
many and of what kind, which is the genuinely isolated copper — a mounting-hole
ring, a logo, a test coupon, or an unused pad the probe report never named. On a
customer Gerber folder the propagated names bring the unattributed objects from
23 695 to 7 788, the same count as the ODB++ job; the remaining spacing
difference is the inner signal layers, whose copper connects to a test point
through the drill stack the Gerber folder does not carry.

Imported names also change clearance: a pad inside a pour's clearance hole is
not the pour, so the gap is measured and reported between two names; with the
extractor the same pad and pour often carry one id and the gap was silent. The
two customer files show `copper.spacing` rising from 236 to 5 041 sites (ODB++)
and from 244 to 5 452 (IPC-2581) for that reason, with no new short. A feature
the file names twice is a data problem: the readers leave it unattributed and
count it once in the load summary rather than pick a name.

### What an extracted net can and cannot prove

An extracted net is a geometric guess about one conductor, not a statement from
the designer:

- **can** put touching copper in one group, silence a clearance pair it
  attributes to the same net, and report how many junctions it saw;
- **cannot** name a net (the label is `#64` unless the artwork carries `.N`),
  prove a short, or tell a real bridge from its own centre-line split. A ground
  pour that touches six fragments is one conductor with seven numbers, not a
  six-net short;
- therefore an extracted run emits **no** `copper.short` at all. All disagreeing
  junctions collapse into one `copper.junctions` info row with their count, so
  the user knows the check did not run and what to supply. Clearance keeps
  working on the only truth extraction has: between distinct connectivity
  groups, including the 176 genuine sites on the owner's panel.

With imported nets the names are the designer's, so two of them in one group is
a real error and stays `copper.short` with both names. The same name touching is
silent, and a group whose copper carries no name is `copper.unattributed` info,
never a short.

`via.microvia_drill` exists because a 0.1 mm hole on an HDI board is a laser via, not
a broken mechanical drill. The reference validates microvias against the surface
finish; this build only knows the diameter, so it reports information instead of
an error.

### Waivers

A waiver accepts a finding without changing its measurement. The file is a JSON
list, or an object with a `waivers` key:

```json
[
  { "rule": "silkscreen.min_width", "layer": "B.SILKSCREEN", "reason": "accepted by the fab" },
  { "rule": "copper.spacing", "layer": "F.CU", "position_mm": [12.5, 8.0], "reason": "known" }
]
```

`rule` is required; `layer` and `position_mm` narrow the match; a position is
matched within 0.01 mm. The report records the waived finding by index, so two
findings at the same position are both waived only when both match independently.
`dfm --waivers <file>` and `accept --waivers <file>` apply them; counts and the
release gate ignore waived findings.

## Severity policy

| Severity | Meaning | Release gate |
|---|---|---|
| error | outside the profile's capability: the board cannot be built by this process | blocks |
| warning | inside the process, outside the preferred range: buildable, but a shop will ask | blocks by default, waivable |
| info | a fact about the board, not a verdict: an inner-layer projection, a laser-range hole | never blocks |

`--fail-on` chooses the threshold (`never`, `info`, `warning`, `error`), and the
release package defaults to warnings. A waiver records a decision without
changing the measurement, so a waived board re-runs to the same numbers.

## How to read a finding

A finding carries the rule, its severity, the layer it belongs to, the measured
value and the limit, one position, and the sites it stands for. A clearance rule
aggregates several places into one row, so the card's walk (`‹ 3/17 ›`) moves
between the `sites`; `a_nm` and `b_nm` are the two ends of the measured pair when
the rule compared two objects, and both are absent when the rule points at one.

Selecting a finding row does not just move the camera. Its layer is isolated (the
outline stays for reference), the compared copper is tinted and outlined at the
site, and the card lists those objects under the measured and limit lines: the
kind (pad, trace, arc, region, polygon), the D-code of a pad or the stroke width
of a trace, the centre in absolute board millimetres, and the `.N` net when the
artwork carries one. The list stops at five rows and ends with «…и ещё N»; the
mark itself stops at 64 objects.

The search radius is the finding's own limit, capped at 1 mm, around the site and
around both ends of the pair. A 0.02 mm miss therefore looks at a 0.02 mm
neighbourhood, not at the whole board, and a trace ending just short of a pad is
highlighted as the trace and pad it actually compared. The query runs when the
board is painted: it reads the pick index, writes nothing, and a report made
before the last edit simply finds no objects rather than drawing stale geometry.

The same tint and rim mark an ordinary selection. The Select tool used to draw
only a hairline box around the object's bounds, with no fill, so a trace selected
over a pour of the same colour looked unchanged; the selected copper now carries
the mark itself, with a rim at least 1.5 pt wide at every zoom.

`Esc` ends the focus and restores the layers. If the finding's layer has been
hidden since, the camera still goes to the site and the card says the layer is
hidden instead of leaving an empty view; `Show all layers` does the same without
the Esc step. A board-level finding has no layer and no objects to list.

## Profiles and templates

No profile ships with the program. A fresh install has an empty store, and
`dfm`, `accept` and `release` require `--profile <id|name|file>`: the value is
first looked up in the app's profile store, the same
`dfm-profiles.json` the window writes, and only then read as a JSON file. A
missing identifier is refused with the store path and both sources named.

A **template** is data: a fabricator's published capability table, one row per
parameter, with a value for each service level and, where the sheet splits it,
for each copper foil thickness. Five example tables are compiled into the
build, and `Examples…` in the profile window writes them into the store on
request; nothing lands there until it is pressed. A template is a JSON
file the user imports; the files live beside the profile store in
`~/.config/etcharion/dfm-templates/<name>.json`, and the profile window lists
them by name with one Delete action each and an import row. A file that does not
validate is not hidden: it stays in the list as
`rezonit-flex.json — cannot read: <reason>` with its own Delete action, and the
row cannot be chosen until the file is fixed. A folder that cannot be read is
reported once instead of appearing as an empty store. Import reports what it
did — `Imported rezonit-rigid (18 rows)` — or the reader's exact refusal with
the field or row that failed, in the window and on the status line, and the
message stays until the next action. Deleting a template removes the file only:
a profile is separate data and is never edited by it.
The repository carries the same five examples, one per fabricator and board
type:
[`rezonit-rigid.json`](templates/rezonit-rigid.json) and
[`rezonit-flex.json`](templates/rezonit-flex.json), and
[`jlcpcb-rigid.json`](templates/jlcpcb-rigid.json),
[`jlcpcb-flex.json`](templates/jlcpcb-flex.json) and
[`jlcpcb-hdi.json`](templates/jlcpcb-hdi.json). Importing one copies that file
into the store. [`docs/templates/README.md`](templates/README.md) lists every
file with its board type, source, date and what it leaves unset. A template is
not a profile: nothing is selected or checked until a user creates a profile
from it, and that profile is theirs to edit.

### Template format

A template document is the table, not a profile:

```json
{
  "id": "rezonit",
  "name": "Резонит · технологические возможности производства",
  "source": "https://www.rezonit.ru/…",
  "retrieved": "2026-11-26",
  "note": "what the table is and is not",
  "level_note": "what each service level means",
  "board_type": "rigid",
  "notes": "caveats a row cannot carry, such as a bend radius",
  "rows": [
    {
      "parameter": "trace_width",
      "label": "Проводник",
      "unit": "mm",
      "note": "optional qualification",
      "values": [
        { "foil_um": 35, "levels": [0.200, 0.150, 0.150] }
      ]
    }
  ]
}
```

`id`, `name` and `source` are required; a template without a `source` is
refused, because where the numbers came from is the point. `rows` may be absent
or empty. `board_type` is optional (`rigid`, `flex`, `rigid-flex` or `hdi`) and
`notes` is optional free text; a file written before they existed still loads,
and the window simply shows no board-type chip. A row has a `parameter`, a
`label`, a `unit` (`mm`, `µm` or `ratio`) and one or more `values`; `foil_um` is
optional and, when present, must be a positive thickness that appears once per
row. `levels` is exactly three entries in Basic / Advanced / Extreme order, each
a number or `null`. The window offers only the levels that carry at least one
value, so a fabricator that sells no tiers shows one chip instead of three
empty ones. Unknown keys are ignored, so a newer sheet can carry an extra
column; a missing row simply leaves that parameter unset. An import error names
the JSON line or the field (`rows[2].values[0].foil_um`).

A profile created from a template records the template `id`, level and foil in
its source map, and the template file is never read again. Deleting a template
therefore leaves its profiles intact: the window shows the recorded id and says
the template is **no longer installed** instead of losing the origin.

An existing profile can be refilled from a template without losing a hand edit:
in the editor the same template, level and foil chips choose a fill source, and
**Fill from template…** writes only limits that are unset or were filled from a
template before (including NCAB's guideline rows). A value typed by the user and
a value filled from an IPC standard stay as they are. The profile's id, name and
IPC class do not change, every written limit records the new template, level and
foil, and the window reports `Filled 12 of 29 limits; 5 manual kept`. The fill is
one store write: the profile book has no edit history, so there is nothing to
undo separately from the saved file.

The profile window is two columns at 780 × 620, with a minimum of 560 × 620
and a maximum of 1040 × 900; the target rectangle is remembered in
`layout.json`, `max_size` is set every frame and the target is forced for the
first two frames. The left column says what the profile is: its name and id,
the installed templates plus «Empty profile», a template row and one delete per
template, then the service level, copper foil and IPC class as one-line rows.
A template is chosen, not typed: **Choose…** opens the same file browser the
board and netlist pickers use, kept to `.json`, the row then shows the file
name (a file under a private root is named by no path), and **Import** validates
and copies it. A path can still be pasted behind a small «or paste a path»
toggle, and a `.json` dropped on the window fills the row. With no templates
the window says so and keeps `docs/templates/rezonit-rigid.json` as plain text.
The level chips are the levels the table publishes, so a fabricator with no
tiers shows one chip; when the table names a board type it appears as a chip
beside them. They sit on one row, wrapping rather than widening, with the
chosen level's template note as one line under them; the foil chips do the
same. The right column says what it will check, grouped by where each value
comes from. Every scroll area draws its content at
`scroll_content_width`, so a right-aligned value or count never ends under the
floating scroll bar. Below 720 points of content the columns stack in one scroll
area (identity above the effect) instead of making the frame wider. `Esc`
cancels; `Enter` saves when no text field has focus. The footer's **Delete**
asks once before it removes the profile; the board and its waivers stay.

The creation window asks for a name, a template or an empty profile, a service
level (Базовый / Продвинутый / Предельный) and, when the template varies by
foil, a copper thickness (18 / 35 / 70 / 105 µm, default 35). Creating resolves
every value the template publishes into the flat fields the rules read:

| Engine limit | Template row |
|---|---|
| trace width, single and multilayer | Проводник |
| spacing, single and multilayer | Зазор между проводниками |
| copper to edge (routed) | Отступ от фрезеруемых контуров (0.250) |
| copper to edge (scored) | Отступ от края при скрайбировании (0.400) |
| drill min | Металлизированное отверстие |
| drill max | Полуотверстие maximum (5.0) |
| via min and max | Диаметр переходного отверстия, минимум / максимум |
| copper to a plated hole, inner layers | Отступ топологии от PTH на внутренних слоях (0.250) |
| copper to a non-plated hole | Отступ топологии от NPTH (0.200) |
| annular ring, single and multilayer | Поясок монтажной площадки (PAD) |
| aspect | Отношение сторон (7.0 / 10.0 / 15.0) |
| mask expansion minimum | Припуск паяльной маски (0.025) |
| mask web | Масочный мостик (0.100 green, blue, red; 0.150 black, white, film) |
| mask-to-trace clearance | Отступ металла от вскрытия маски |
| silkscreen width | Маркировка: линия (0.150) |
| silkscreen clearance | Вскрытие текста в маске по текстолиту (0.150) |
| hole spacing | Расстояние между краями двух отверстий (0.200) |

The mask row publishes one allowance, so it fills only
`mask_expansion_min_nm`; `mask_expansion_max_nm` stays unset (zero) and the
upper side is not checked until a profile JSON sets it.

A parameter the template does not publish stays empty: board minimum and
maximum, the microvia range, and the four text parameters. The profile window
marks every empty field «не задано — DFM не проверяет», and the matching rule
stays quiet. Zero means unset, not an impossible limit.

The stencil is filled from IPC-7525B as a **ratio**, not as a wall: the
standard gives an area ratio of 0.66 and an aspect ratio of 1.5 for every
product class, and `paste_area_ratio_min` carries the area-ratio floor. The
canonical model has no text metrics, and `paste_wall_nm` stays empty with the
note that the standard states a ratio while the field is a wall width. The
ratio needs the stencil thickness; the UI takes it from the stencil settings and
the DFM job copies it into `stencil_thickness_nm`. When the caller does not
supply it (a CLI run with no stencil setting), the rule reports «stencil
thickness is unknown — area ratio not measured» instead of assuming 0.12 mm.

The microvia aspect ratio comes from IPC-2226A: dielectric depth over diameter
0.75:1. The drill file states a point and a diameter, not a layer span, so the
span is derived: every copper flash whose centre is within 5 µm of the hit is a
pad on that layer, and the first and last such copper layer in stackup order are
the span. A hit with copper on one layer has no span and the rule says so
instead of inventing a depth. The depth is the sum of the stackup rows strictly
between those two layers, dielectric and copper alike; a span whose layers are
missing from the stored stackup, or whose rows have no thickness, reports
`unknown depth (no stackup)`. A hole is recognised as a microvia only when the
profile carries the laser range, and that range is **not** filled from IPC: the
published summaries give land sizes (approximately 325 µm capture for class 2,
350 µm for class 3), but those are one fabricator's guideline, not a standard
table.

`via.microvia_land` reads the same span: the capture land is the pad on the
outermost copper layer and the target land the pad on the innermost one. Each
of `microvia_capture_min_nm`, `microvia_target_min_nm`,
`microvia_diameter_min_nm` and `microvia_diameter_max_nm` is optional, zero
means "not checked", and only a set field fires. The values in the example
template are NCAB's HDI guideline — capture 0.325 mm (class 2) / 0.350 mm
(class 3), target 0.300 / 0.325 mm, drill 0.080–0.100 mm — and the profile
records them as `NCAB, class N`, never as IPC. A template that carries the rows
fills them; a hand edit records `manual`. A land drawn as a rectangle or an
oblong has no single diameter and is skipped, and a span that is `no span` or
`unknown` becomes one counted info row, not one row per hole.

The press-out dielectric floor is IPC-6012F (September/October 2023), a
**secondary** source here: 0.065 mm (2.56 mil) for class 2 and 3, replacing
0.090 mm (3.54 mil) for drawings first released after 2024-01-01. A profile
whose JSON omits `dielectric_min_nm` gets 0.065 mm for class 2 and 3 and zero
for class 1; an explicit zero disables the check. The older 0.090 mm is not
derived, because the drawing's date is not in the model: a pre-2024 job keeps it
by raising the field, and the profile page says so. `stackup.dielectric` reads
the dielectric rows between adjacent copper rows and reports the thinnest one
with its copper pair and the limit. A stackup with no dielectric thickness at
all — missing, with fewer than two copper rows, or with a zero-thickness
dielectric row — is one info row, `stackup has no dielectric thicknesses`,
never silence.

Silkscreen text height (1.000), text stroke (0.150), mask text on laminate
(0.150) and mask text on copper (0.250) are published by the template but cannot
become rules: the canonical model stores strokes, not text, so it has no text
height or stroke to measure. The fields exist and are reported as «не
проверяется», never silently passed. A hatched pour is not distinguishable from
a filled region either, so the mesh line/gap rows have no fields at all.
Board minimum and maximum are a fabricator's capability, not an IPC class
value, and the window says «задаёт фабрика».

The Rezonit template writes its PAD ring into both `annular_nm` and
`annular_multilayer_nm`; with the per-layer rule the external and internal sides
each read their own field, and the template's value is larger than the IPC-6012
floor on both and therefore wins. When the template is silent and the class is
3, `apply_ipc` adds the secondary floor: 0.050 mm external and 0.025 mm
internal, in the two different fields. Class 2 permits a 90-degree breakout and its
floor depends on the line width, a rule-time number, so the profile leaves it
unset instead of guessing.

Every IPC number is a **secondary source**: this build has no copy of the
standards, so the edition is recorded and the provenance string says
`(secondary)`. IPC-7525B and IPC-2226A are named by the owner; the IPC-6012
edition was not supplied and is printed without one until the owner confirms
it.

### Conductor spacing by voltage

IPC-2221B Table 6-1 is applied as a **profile-level, conservative** limit. A
profile carries `voltage_v`, the highest peak voltage between conductors on the
board, where 0 means "not considered", and `conductor_condition`, one of `B1`,
`B2` or `B4`. The columns mean: **B1** internal copper, **B2** external copper
with no coating, **B4** external copper under permanent coating such as solder
mask. The default is `B4`, because a board is normally covered by mask. The
values live in `crates/dfm/src/ipc.rs` as nanometre constants cited
`IPC-2221B Table 6-1 (secondary)`; they were retrieved 2026-11-28 from a
consistent secondary source and must be checked against the current edition.
No standard text or table is kept in the repository beyond those constants.

A pair is measured against `max(profile.spacing_nm, ipc_limit(voltage, column))`.
Inner copper is always `B1`, whatever the condition field says. Outer copper
under mask is `B4`; an outer pair where either conductor intersects a mask
opening is `B2`. When the model cannot tell whether a specific gap is covered —
the web between two mask openings may still be covered by mask if it is wide
enough, but the web width and the registration are not in the model — the
conservative `B2` column is used, because it is never smaller than `B4`. A side
with no solder-mask layer at all is bare copper and is also `B2`. The finding
names the column, the voltage and the value that applied, and the Markdown
header prints `Spacing: profile 0.150 · IPC-2221B 2.50 (B2, 325 V)` when the IPC
limit governs. `copper.pour_spacing` applies the same pair limit, so a pour
boundary is treated as a conductor too.

The board also carries a per-net peak voltage: `Board::net_voltages` maps the
`.N` name an artwork states to volts, and the Info card edits it with three
decimals. For a pair of nets A and B the voltage is `|V_A − V_B|` when both
nets state one. When only one states it, that magnitude is used against zero,
because the other side is assumed ground. When neither does, the profile-wide
`voltage_v` is the fallback; that fallback is what a board without net names
gets, and it can only over-report, never miss a pair. A value of zero is not
stored — ground is an absent entry, not `0 V` — so the archive refuses a
non-positive voltage on read. The finding names the pair as
`VCC–GND, 240.000 V` or `VCC against ground, 240.000 V` beside the column.
`docs/formats/project.md` records the optional archive field and
[ADR 0015](adr/0015-per-net-voltage.md) why it did not move the format version.

IPC-2221 is a **design reference** for conductor spacing, not a safety standard
and not a qualification of the finished assembly. It does not replace the
fabricator's process capability or the safety standard the product is tested
against.

A scored job needs 0.400 mm of copper-to-edge rather than the routed 0.250.
The canonical board does not store a V-cut specification, so the engine uses the
`V-Cut` layer the panelizer writes as the signal; without that layer the routed
limit applies. The decision is named in the finding, which reports the measured
inset, the limit and the source in one message.

The right column of the profile window is the summary of the limits that will
apply, grouped by source: one group for the template (naming its template, level
and foil, or saying the template is no longer installed), one for the IPC
values (naming the edition and the class, marked secondary), one for manual
edits, and one for everything no rule can read. Each group carries its count,
and the footer repeats the checked, not-checked and total rows. Above the groups
sit the two IPC-2221B fields: «Highest voltage on the board» (0 = ignore; used
only for pairs where neither net states a voltage) and «Conductor condition»,
with the B1/B2/B4 meanings on one line. The groups include the fields added for
the voltage spacing, the dielectric minimum and the microvia capture land, target
land and drill range.
An unset row reads «не проверяется» and its hover text says
«не задано — DFM не проверяет»; the board size says «задаёт фабрика» and the
text parameters say «модель не несёт размер текста». The row is listed, never
omitted. While creating, the summary is derived from the chosen template, level,
foil and class without writing the draft; editing keeps the drag fields, and a
changed value turns manual and moves to that group on the next frame. Changing
the IPC class re-fills only the `IPC-…`-sourced rows and leaves template and
manual values alone; the report header prints the template name, the level and
the class beside the profile.

Every value a created profile carries records where it came from: the template
id, the service level and the foil, or «задано вручную» after the user edits it.
A row that varies by foil is read at the selected foil; when the table has no
entry for that foil, a row without a foil is the fallback, and a value missing at
the selected level leaves the field unset rather than borrowing another column.

### IPC class

A profile records an IPC performance class: 1 for general electronic products, 2
for industrial and professional products with increased reliability, 3 for high
reliability under harsh conditions. The creation wizard starts it from the
level (Базовый and Продвинутый → 2, Предельный → 3) and the user changes it
freely. The class is stored with the profile, shown beside the template line in
the profile window, and printed in the DFM report header together with the
template name and level, so a finding's threshold can be traced to the class it
was made for.

The class fills only the parameters the template leaves out and this build can
cite: the IPC-7525B paste area ratio, the IPC-2226A microvia aspect limit, and
the IPC-6012 class-3 annular floor when the template is silent. Changing the
class later rewrites only values whose source is `IPC-…`, identified by the
`ValueSource::Ipc` variant in the profile's source map; a template value and a
manual edit are left alone, and a floor that the new class no longer cites is
cleared rather than left behind.

### IPC sources and what is missing

Every number below is a **secondary source**: this build has no copy of the
standard, so the value and the edition are recorded, the text is never
reproduced, and the provenance string ends in `(secondary)`. The constants and
their citations live beside each other in `crates/dfm/src/ipc.rs`.

| Standard and edition | What is used | Where |
|---|---|---|
| IPC-7525B | area ratio 0.66 and aspect ratio 1.5 for stencil apertures; the standard states ratios, not a wall width, and does not split the limit by class | `paste_area_ratio_min`, checked by `paste.area_ratio`. The aspect ratio is not a DFM rule yet; the Stencil mode computes it. |
| IPC-2226A | microvia aspect ratio 0.75:1, dielectric depth over diameter | `microvia_aspect_max`; the span is derived from pads within 5 µm and the depth from the stackup rows between them. |
| IPC-6012 | class 3 annular floor 0.050 mm external and 0.025 mm internal | class 3 only, and only when the template is silent. The edition was not supplied, so the provenance prints `IPC-6012` without one. |
| IPC-6012F | press-out dielectric floor 0.065 mm (2.56 mil) for class 2 and 3; 0.090 mm before the 2024 cut-off | `dielectric_min_nm`, checked by `stackup.dielectric`. A missing field is filled from the class; a pre-2024 drawing needs the user to raise it to 0.090 mm. The provenance prints `IPC-6012F … (secondary)`. |
| IPC-2221B, Table 6-1 | conductor spacing by peak voltage, with B1 inner, B2 external uncoated and B4 external coated columns | `voltage_v`, `Board::net_voltages` and `conductor_condition`, applied by `copper.spacing` and `copper.pour_spacing`; a pair uses the two nets' difference when both are known, one against ground when one is, and the profile value otherwise. |

Waiting for the owner:

- the IPC-6012F clause text, so the citation can name the clause and not only
  the edition;
- the IPC-2226A diameter and land table: the profile now carries NCAB's
  guideline (about 325 µm capture at class 2, 350 µm at class 3, 300/325 µm
  target), but it is one fabricator's number and not a standard table;
- a drill span carried by the format itself, so the derived span is not needed:
  the current rule reads pad centres within 5 µm and the stackup, and a reader
  that can state the span would be more exact.

Process limits a fabricator quotes per layer count are stored twice —
`trace_width_nm` and `trace_width_multilayer_nm`, the same for spacing, and the
smallest drill. `Profile::resolve` picks one from the board: more than two copper
layers means multilayer. The choice is made from geometry, not from a flag, so a
board cannot be checked against limits that do not apply to it. The annular ring
is deliberately not resolved this way: it is a property of each copper layer, so
`drill.annular_ring` reads `annular_nm` for external copper and
`annular_multilayer_nm` for inner copper, and `resolve` leaves both untouched.

## Rules

Findings are immutable records. A waiver marks a finding as accepted without
changing its measurement, so re-running a waived board produces the same numbers
with a different verdict.

A clearance rule reports once per layer with a count and the worst measurement,
because a board with four hundred near-miss pads has one problem rather than
four hundred rows; a rule that points at one object keeps one row per object.
`Finding::count` carries the number, and the DFM checklist shows it as `×N`.

Rule families: copper width and spacing, copper to edge, annular ring, drill and
slot size, hole spacing, mask expansion and bridging, paste expansion and area
ratio, silkscreen width and pad clearance, outline presence, board size and
thickness, stackup consistency, via drill and aspect ratio, assembly courtyard
overlap, inter-layer clearance, and the panel-specific edge, rail, tab, fiducial,
V-cut and mouse-bite checks.

## Waivers

A waiver accepts a finding without changing its measurement. The file is a JSON
list, or an object with a `waivers` key:

```json
[
  { "rule": "silkscreen.min_width", "layer": "B.SILKSCREEN", "reason": "accepted by the fab" },
  { "rule": "copper.spacing", "layer": "F.CU", "position_mm": [12.5, 8.0], "reason": "known" }
]
```

`rule` is required; `layer` and `position_mm` narrow the match; a position is
matched within 0.01 mm. The report records the waived finding by index, so two
findings at the same position are both waived only when both match independently.
`dfm --waivers <file>` and `accept --waivers <file>` apply them; counts and the
release gate ignore waived findings.

## Severity policy

| Severity | Meaning | Release gate |
|---|---|---|
| error | outside the profile's capability: the board cannot be built by this process | blocks |
| warning | inside the process, outside the preferred range: buildable, but a shop will ask | blocks by default, waivable |
| info | a fact about the board, not a verdict: an inner-layer projection, a laser-range hole | never blocks |

`--fail-on` chooses the threshold (`never`, `info`, `warning`, `error`), and the
release package defaults to warnings. A waiver records a decision without
changing the measurement, so a waived board re-runs to the same numbers.

## Determinism

Findings are sorted by `(rule, layer, position, measured value)` before any
report is produced. Two runs on the same board produce byte-identical JSON.
This is what makes the parity corpus possible.

## What the engine is not

- Not a netlist-driven electrical rule check.
- Not an auto-fixer. The DFM window offers repairs for single-object rules
  and nothing else.
- Not a substitute for the shop's own process qualification. A clean report means
  "no rule in this profile was violated", nothing more.
