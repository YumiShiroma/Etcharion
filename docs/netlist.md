# Connectivity extraction

Copper becomes nets by geometric contact, not by trusting the imported net
names. That is the point: the imported names are what a fabricator wants
checked, so the extractor rebuilds connectivity from the artwork and lets a
comparison say whether the two agree.

## Rules

1. Two copper objects on the same layer join when their outlines touch or when
   one lies inside the other.
2. A drill joins every copper object it lands in, across layers. That is how a
   via connects the top and bottom of a board without any metadata.
3. Everything else stays apart.

The result carries `source`: `extract` always answers `NetSource::Extracted`. A
reader that takes nets from a file — IPC-2581, ODB++, a project with net
attributes — sets `NetSource::Imported` before handing the map to a consumer.
The DFM header prints the count and the word, and only an imported net can prove
a short; see [dfm.md](dfm.md#what-an-extracted-net-can-and-cannot-prove).

The first rule runs through an R-tree over object boxes, so only nearby pairs
are compared. The second runs through an index of copper boxes, because a scan
over every object per hole is quadratic.

## The midpoint shortcut

A trace that ends inside a pour is the common case, and it costs one
point-in-polygon test rather than a segment sweep. Without it the board-A board
took 137 seconds; with it, the same board extracts in a fraction of that and
finds more connections, because a trace fully inside a pour has no boundary
contact at all and the sweep alone would have missed it.

## Measured

Release build, `etcharion netlist`:

| Fixture | Nets | Objects connected | Wall time |
|---|---:|---:|---:|
| board-C Universal | 66 | 775 | 24 ms |
| board-A | 310 | 4,648 | 343 ms |
| board-D AGX Thor | 1,904 | 56,566 | 8,385 ms |

## When the pass runs

The automatic pass feeds the selection filter's net gate, the net names on the
canvas and the data dock's Nets tab. It is asked for from four places:

- the frame, every pass, through `refresh_nets`;
- a finished load, before the document is shown;
- a document switch, so the panels drawn in the same frame name the new board;
- a panel build, through the same call.

The request is cheap because it stops early in three cases:

- **not needed** — Stencil and Panel read no connectivity, so they ask for
  nothing unless net names, the net gate or the Nets tab is switched on. Their
  edits do not start a board-wide pass on a panel-sized copy.
- **cached** — the answers name the board's identity and revision. A redraw, a
  camera move, a colour or a layer-visibility change leaves the revision alone
  and starts nothing. Any artwork edit moves it, and the next frame asks once.
- **already running** — a worker busy with the same board is left alone, and a
  newer board cancels it at the next stage instead of queueing.

`Extract nets` in DFM is a separate job: it runs the same connectivity for the
report's count and object total and does not feed the hover cache. A DFM run
also extracts inside its own job for the report's rules; that answer is not
reused by the automatic cache, so entering DFM starts both passes. A document
switch back to a board whose answers are still cached asks for nothing.

## IPC-D-356

`crates/netlist/src/ipc356.rs` reads `317` test-point records for
`netlist-compare`, taking the net name, reference designator, pin and
coordinates from their fixed columns and scaling them by the units the caller
passes.

The comparison does not try to match names. Extracted nets are numbered, so the
check is structural: every record that claims the same net must land on the same
extracted net, and records claiming different nets must not collapse into one.
`etcharion netlist-compare <board> <file>` prints how many groups agreed and how
many records landed on no copper at all.

The DFM's importer is a fuller reader in `crates/dfm/src/d356.rs`: `317` and
`327` records, `N/C`, the access layer, µinch and micrometre units, Latin-1
names and a record cap. It matches each point to a copper pad and writes the
name into the object's `.N`, so the DFM can call the result `imported`; see
[formats/ipc-d-356.md](formats/ipc-d-356.md). Both readers are covered by
synthetic text written inside the tests.

## Limits

- Regions participate, which is why extraction on a board with large pours is
  the slowest case. A segment index per layer would fix it; the pairwise sweep
  is exact but does not scale to pours with thousands of vertices.
- Curved copper is compared as its sampled polyline, which is what the model
  stores.
- `netlist-compare` is still structural. The DFM import is what turns the names
  into clearance and short checks; an extracted net alone cannot prove a short.
