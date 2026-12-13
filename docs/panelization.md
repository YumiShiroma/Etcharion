# Panelization

A panel is a normal board. Panelization builds one canonical board out of many
instances plus the fabrication features around them, so every downstream step —
DFM, export, artwork, diff — works without a panel-specific code path.

## Panel specification

`PanelSpec` is Qt-free, serializable and stored in the project next to the
unflattened source board. The built array is stored with it, so reopening a
project shows the panel as it was saved; Build rebuilds it from the
specification and the source. A panel is a board, so it can be edited after it
was created.

It carries:

| Field | Meaning |
|---|---|
| array | columns, rows, gaps, margins, origin |
| instances | per-instance transform, identifier, side, bad-board flag |
| rails | width, tooling holes, rail templates |
| fiducials | global, local, panel and image scope; copper, mask, clearance, shape |
| venting | solid, dot, hatched and robber-bar patterns with polarity and partial coverage |
| separation | mill tabs, mouse bites, V-cut seams |
| attributes | panel-level metadata and outline copy |

## What this build does

`ops::panelize` takes a `PanelSpec` — columns, rows, gap, rail width, which
sides carry a rail, fiducial diameter, attachment — and returns an ordinary
board:

- the cell is the board outline, not the drawing: a legend or marker that
  reaches past the cut edge no longer widens every instance and the panel. A
  board with no outline keeps its drawing bounds as the cell;
- every source layer stays one layer: its objects are copied once per instance
  and translated inside it, so the panel has the board's own layer set plus the
  features it adds. An object that is not wholly inside the outline is not
  part of the board and is not copied: a line crossing the edge is dropped
  rather than left hanging over the rail. A flash is placed by its centre, so a
  castellated pad at the edge still survives;
- a `Panel_Outline` is added where a rail gives the panel an edge: a full
  rectangle when rails surround the field, a U per rail when only one axis has
  rails. A side without a rail is left to the instance outlines, which already
  say where the boards end; a straight frame there would run through air;
- fiducials are circle flashes on a `Fiducials` copper layer, 2.5 mm from the
  field's inner edge, with the distance from the field's sides set by
  `fiducial_margin_mm` (2.5 mm by default) and a `Fiducials_Mask` opening of
  3 mm. They sit between the panel edge and the V-cut line, at three corners of
  a full frame or along the two rails when the frame is on two sides, so they
  survive depanelization. `fiducials: Both | Top | Bottom` says which outer
  copper sides carry them: `Both` is the default and flashes a pad on the top
  and on the bottom at every position, with a matching opening on
  `Fiducials_Mask` and `Fiducials_Mask_Bottom`; `Top` and `Bottom` fill only
  that side and leave the other without a layer. Inner copper never carries a
  mark, and the pads have no net — they are panel copper, not a circuit;
- there is no separate tooling-hole control. The rail vents the build draws are
  flashes on a `Vents` layer of kind `Drill`, which the Excellon writer exports
  as through-holes, so they were already drilled from both sides;
- the attachment is V-cut, tabs or mixed. Mixed scores the internal seams and
  routes the array border, so the frame leaves with the tabs while the boards
  split along straight lines. V-cut puts a scribe on a `V-Cut` layer of kind
  `Other`, drawn above copper: one line down the centre of every inter-instance
  gap in each direction, plus the four field-boundary lines, all running from
  panel edge to edge. The stroke is the source profile's line width, or 0.1 mm
  when there is no profile. The inner border is only the rail's inner edge: a
  side against a rail is drawn even where the board below has a notch, because
  the rail is material there. Internal sides and sides on a no-rail panel edge
  are not drawn: over air they were extra lines, and on a no-rail edge the
  instance outlines are the edge. The scribe is kept only where the source
  outline has material on both sides of the line: a top-edge notch or an
  internal cutout leaves air, and that span is not scored, so the line is split
  at the cutout instead of crossing it. A mixed or tabs array is routed instead,
  so its seams are the route rather than a scribe. A 1 × 1 panel has no seam. A routed attachment reserves
  `rail_gap_mm` (2.0 by default) between the board field and each rail, so the
  rail stays a whole process field and the bridge crosses only the channel. Tabs
  draw the bridge body as a closed contour on a `Mouse-bite` layer of kind
  `Other`, placed above copper: a stroked polyline with no fill, so it reads as
  the edge of the remaining material rather than a patch glued over the
  channel. The array border is routed on `Panel_Route`, which leaves a gap at
  every bridge. Every rail also gets a closed rectangle on the mechanical
  `Panel_Rails` layer, because a tab joins two physical outlines and the rail's
  edge must exist even when the rail carries no copper. The rectangle's outer
  side is the panel border and its inner side is the far side of the moat, one
  `rail_gap_mm` beyond the field edge and `rail_mm` deep, so it never starts on
  the board edge; both sides are drawn because the inner one is the anchor the
  tab's far row sits on.

  One template builds every bridge, and a rail bridge is identical to a
  board-to-board one in every respect except which side is scrap. A tab is panel
  material, not copper: its near edge is the board cell's outline and its far
  edge is the rail's outline, or the neighbouring instance's outline across the
  gap. The depth is the moat between those two outlines — read from the grid,
  never a fixed template length — so a 4.2 mm `rail_gap_mm` builds a 4.2 mm
  bridge whose edges land exactly on both outlines, and a bare rail gets the
  same bridge as a copper-clad one. The width is computed from the hole count,
  not read from `tab_mm`: the drill is `d` = `mouse_bite_mm` (0.5 mm by
  default), the edge-to-edge ligament is `L` = `TAB_LIGAMENT_MM` = 0.25 mm and
  the end allowance is `E` = `TAB_EDGE_MARGIN_MM` = 0.5 mm, so
  `width = n·d + (n − 1)·L + 2·E`. Three holes build 3.0 mm and five build
  4.5 mm, and `pitch = d + L` = 0.75 mm leaves every neighbouring pair exactly
  0.25 mm apart. Each bridge owns an equal slot of the seam, one cell edge
  divided by `tabs_per_edge`, and the computed width is clamped to that slot:
  it gives up the edge margin first, then shrinks the ligament, but never below
  `TAB_MIN_LIGAMENT_MM` = 0.2 mm, and the returned layout reports the clamped
  width. `tab_mm` is a minimum/fallback only when `tab_holes` is zero; with
  holes set the computed width wins, and the panel shows it read-only beside
  the holes field. The same computation serves a rail bridge and a
  board-to-board bridge. The perforation is `tab_holes` holes, two rows, one on
  each outline edge: a board-to-board bridge perforates both boards, a
  board-to-rail bridge perforates the board and the rail alike, and only the
  rail side is scrap instead of a board. The same holes are flashed on
  `Mouse-bite_Drill` of kind `Drill`, so the Excellon writer exports them as
  hits.

  The body is not a sharp rectangle: the channel's end mill has the channel's
  radius, so it bites into each short side from the seam end and leaves a waist.
  The neck is `width - depth` when the channel is narrower than the tab,
  floored at 20 % of the width so a wide channel cannot pinch it shut. The two
  concave arcs are sampled with `CORNER_STEPS` and keep an `ArcEdge` hint — the
  circle's centre and turning direction — on the `Mouse-bite` polygon; the same
  holds for the corner fillets where the 20 % floor leaves them. The Gerber
  writer walks the closed polygon edge by edge, so a hinted edge goes out as a
  true `G02`/`G03` draw while every other edge, the closing one included, stays
  a `D01` line; a hint whose samples were moved falls back to chords rather
  than writing a wrong circle. The samples remain the canonical geometry for
  bounds and picking and lie on their circles within a nanometre.

  The viewer draws those arcs, not their facets: each arc is subdivided with
  `clamp(ceil(arc_length × scale / 2), 8, 96)` segments, where `scale` is the
  camera's pixels per millimetre, so a short fillet keeps eight segments even at
  low zoom and a waist gains detail as the operator zooms in. Where the 20 %
  floor keeps the bite shallower than half the depth, the four rectangle corners
  survive and carry the `TAB_FILLET_MM` = 0.5 mm concave fillet, clamped to a
  quarter of the shorter side. When the arcs reach the corners — the usual case,
  because a tab is as deep as its channel — the fillet collapses into the
  tangent point. The ring is closed, simple and counter-clockwise, so the
  contour is deterministic and the footprint keeps the full width and depth.

  The copper-free keepout is a strip per row, not the whole bridge: it starts on
  the row and runs into the copper of that side by half a hole plus
  `TAB_KEEPOUT_MM` = 0.3 mm, with the same margin beyond the first and last hole
  along the row. It is added with clear polarity on every copper layer, on both
  sides of the seam, so it never cuts the copper between the two rows. The
  `Mouse-bite` contour is drawn the same whether the rail carries copper or
  not: a bare rail loses its fills and fiducials, not the bridge. Both `Other`
  layers draw with `LayerColors::PANEL`, the outline palette set, and open
  visible: a built panel shows its break lines without a click. A bridge between
  two boards is material across the gap and is placed once, not once from each
  side.

### Manual bridges

A rectangular board can be held by V-cut or by automatic tabs; an irregular
outline cannot. Where the profile leaves a single strip of material across the
cut, `PanelSpec::bridges` names a run of the instance's own outline that the
router must not cut. An entry is a `Bridge` in
`crates/ops/src/panel/manual.rs`:
`cell` (every instance or one index), `at` in placed cell coordinates and
`length_mm`. The build splits the straight two-point outline trace under the
run's centre and removes the piece between the two split points; only a straight
trace is split, so an arc, a region or a corner is counted as skipped rather than
cut by a guess. The entry repeats in every cell it names, which is what the
interface writes: a run drawn once on the built panel is added as `Cell::All`.

Panel mode's `Bridge` tool is the interface. It arms after a build, grabs the
straight outline segment within 0.6 mm of the press, and anchors on the projected
point; the run is the pointer projected onto that segment, clamped to its ends
and to 20.0 mm, and a release shorter than 1.0 mm is discarded. A right click or
`Esc` leaves the tool; arcs, regions and the gaps between traces answer `Not a
cut path` in the status line instead of opening a dialog. Each release is one
`Commit::tabs` and one rebuild, like a tab edit, so `Ctrl+Z` takes the bridge
out again. With the `Delete` tool armed a click within 0.5 mm of a bridge's
centre removes it; a click that names both a tab and a bridge takes the tab.

### Manually placed tabs

A tab can also be placed by hand, independent of the automatic attachment:
`PanelSpec::placed_tabs` is a list of `Tab`, each with `at` in panel
millimetres on the channel, an `angle_deg`, a bridge `width_mm` along the cut
and `depth_mm` across it, a `holes` count at `pitch_mm` and `hole_mm`, a
`copper_free` switch and the `rows` mode (`Both`, `Low`, `High` or the legacy
`Centre`). For every entry the build draws the `width_mm × depth_mm` body as a
closed filleted contour on `Mouse-bite`, drills every row on `Mouse-bite_Drill`
(the same layer the automatic bites use, so the Excellon writer carries them),
and, when `copper_free` is set, clears the `TAB_KEEPOUT_MM` (0.3 mm) strip
outward from each row on every copper layer. A panel with no copper at all
clears nothing and its tab geometry is unchanged. All geometry is rotated by
`angle_deg`; a hand-set row that would drill outside its bridge keeps every
requested hole and its pitch becomes `waist / (holes - 1)` rather than losing a
hole. A specification with an
empty list builds exactly the layers it built before, and one saved without the
field loads it as empty.

Panel mode's `Place tab` tool is the interface to that list. It arms, names
itself in the status line, and stays armed: a left click places another tab,
a right click confirms the set and leaves the tool, and `Esc` cancels. A
placed or dragged tab snaps to the nearest channel within `CHANNEL_SNAP_MM` =
2.0 mm: a click 1.5 mm off the channel centre lands on it, the long axis is
forced along the seam (across the channel), the depth becomes the channel
width, and the two edge rows are recomputed for the channel, rail or board
alike. With `inner_rails` on there is no straight channel to snap to: the click
is projected onto the board's own outline within `OUTLINE_SNAP_MM` = 0.6 mm,
and the tab lands half a channel outside that point along the outward normal,
one channel deep, with its long axis along the edge — the shape an automatic
slot builds, so it bridges the ring the same way; a drag along the outline keeps
that depth. In the ring mode a rubber band stages nothing, because there is no
straight cut line for it to cross. The staged template comes from the
specification, not a fixed default:
`tab_holes` and `mouse_bite_mm` choose the row and `bridge_layout` gives the
width that row needs, so five 0.5 mm holes stage a 4.5 mm tab and three stage
3.0 mm. Each placed tab stores its own width, count, pitch and drill, so a
setting changed afterwards affects only the next placement; an existing tab
keeps the values it was placed with. Width, hole count, pitch, drill and the
copper-free switch survive a drag. A drag shows a dashed ghost of the snapped
target; released outside the radius, the tab goes back to where the drag
began. A click away from every channel places nothing, because a bridge that
reaches no copper is the defect this template removes. A placed tab is selected
by its own contour in panel space rather than by the board picker; the selected,
staged, dragged and ghost tab draws its real contour — the waist and the
fillets, subdivided adaptively for the zoom — plus a cross at every hole in the
overlay, drags through the grid and channel snaps, turns a quarter with `R`,
and is removed with `Delete`. The features step's `Placed tab` section edits
depth, width, hole count, pitch, drill and copper-free as label/control rows.

Each add, move, rotate, remove and field change is one `Commit::tabs`, which
stores the two `PanelSpec` values because the tabs are not board geometry.
`History::undo_tabs` and `redo_tabs` restore the spec and refuse a board step
while the derived panel is in front, so `Ctrl+Z` in Panel mode only travels tab
steps. After a step the panel board is rebuilt in place once, keeping the
camera, the open steps and the document.

An automatic bridge is derived, not placed: its stable key is `(instance,
edge, index)`, with the instance in column-major order, the edge it hangs on
and the ordinal along that edge. The same rectangle selects it as a hand-placed
tab. `Delete` records the key in `PanelSpec::suppressed_tabs` and the rebuild
leaves exactly that bridge out, so the route closes over where it stood;
`Ctrl+Z` restores the specification and the bridge comes back.

Rails can be on all four sides, on the left and right only, on the top and
bottom only, or absent; `etcharion panel --rails all|sides|ends|none` sets the
same choice, and `--tab-holes 0|3|5` chooses the perforation. Vents sit in the rails that exist, and tabs bridge to those rails
and to the neighbours across the gap.

Measured on the Arduino Mega, 2x2 with defaults: 4 instances, 3 fiducials,
6 V-cut scribe lines, 228.90 x 127.52 mm, built in 6 ms.

The rules follow the Rezonit process note: separation by scoring or by routing
with perforated tabs, at least three or four tabs around a board, fiducials of
1 mm copper at three non-symmetric corners with 5 mm clear around them, and
5 mm process fields where components sit near an edge.

## Documents and views

The board, the panel and the stencil job are three documents, not three states
of one field:

- **source** — the board as loaded and edited; CAM and DFM work on it;
- **panel** — the last build, stored in the project as the array it was, with
  the specification beside it; Panel mode shows it and Stencil can target it
  with its own Target switch, Board or Panel;
- **stencil** — a copy taken from the target when Stencil is entered; its paste,
  openings, fiducials and drawings are edited there and stored in the project,
  and CAM and DFM never see them.

Building a panel parks the source instead of replacing it: CAM still shows the
board it was built from, and DFM never sees the flattened array. The archive
stores the built array itself, so reopening a project shows exactly the panel
that was on screen, even when the source changed afterwards; the specification
is stored with it, so Build starts from the same recipe and refreshes the array.
The panel remembers the source revision and the specification it was built from;
if either changes in the session, the result step says the panel is stale and
Build refreshes it. Nothing rebuilds in the background — a parked document does
no work until it is brought in front. The panel is a full board: move, copy,
mirror, align, trim, drawing and the aperture tools edit it, the project saves
those edits, and Build is the one command that replaces the array. The stencil
copy is the same: choosing the other target starts it again from that document,
and an undo stack and a saved depth travel with each document.

Each document keeps its own camera. Only the visible document is drawn: its GPU
buffers are uploaded when it comes in front, and a parked document costs no
render work. The source scene is kept while it is parked; a panel scene is kept
only while the panel is small enough (up to 500 000 objects), and a larger panel
rebuilds its scene when it returns. The panel specification is saved in the
layout, so its numbers survive a restart; the panel itself is rebuilt from the
source on demand.

## Applying a specification

`panelize` deep-copies the canonical layers and drills, translates each instance,
rotates or flips it, rewrites tool tables, padstacks, vias, components, pins and
nets per instance, and adds fabrication features as ordinary layers.

Two properties make this safe:

- the result is a plain `Board`;
- the whole application is one undo step, and the specification is restored with
  it.

The grid is capped: `MAX_PANEL_CELLS` is 100 000 (a 316 × 316 array), and
`measure` refuses a larger `columns × rows` with `PanelError::TooManyCells`
before the first cell is built or an instance copied. `panel_spec` is a manifest
field, so a hand-written `.etchio` is checked like any other input.

## Checks

DFM is a check on the single board, run **before** panelization: it is the board
that has the copper, the drills and the spacing rules, and a report naming
`layer.c0r0` says nothing about the panel the fab receives. Building a panel
does not start a check, in the application or in `etcharion panel`; run `dfm` on
the source while it is still one board.

## Inner rails and the routed ring

By default a cell is the board's bounding box and the material between two cells
is a solid strip. A non-rectangular board then never reaches the cell rectangle,
and a tab placed on it hangs over air instead of spanning a channel.

`PanelSpec::inner_rails` (`None`, `Columns`, `Rows`, `Cross`; `None` by default)
turns on the routed topology the owner confirmed with a geometry mock:

- the cell stays the board's box, but a channel `g = gap_mm / 2` is routed
  around the real outline: the cut path is the outline offset outward by `g`,
  and the channel scrap is removed;
- the grown contour is written on `Panel_Ring`, an outline layer with its own
  profile file, and everything left outside the union of the contours is rail.
  The contour is broken over every tab body — the real waisted contour grown by
  a 0.1 mm clearance, generated or hand-placed — so the tab's far end opens into
  the rail and its far mouse-bite row is a break line rather than a cut;
- the pitch grows by `inner_rail_mm` in each direction the mode names, so a
  strip of rail stays between two rings; the width is clamped to 0..20 mm and
  `rail_gap_mm` plays no part;
- the outer rail follows the boards too: the panel edge is `g + rail_mm` outside
  the array and the rail's inner edge is the ring, so `Panel_Rails` and
  `Panel_Route` are not drawn in this mode;
- a tab crosses the channel from the board's own edge to the ring. For each cell
  side and each of `tabs_per_edge` slots the build probes inward from the cell
  side, takes the outermost crossing of the board's outline and places the tab
  there, `g / 2` outside that point along the side's normal, with depth `g`,
  angle 0 or 90 and the same hole layout as a cell-rectangle tab. A slot whose
  board edge is deeper than one gap is in a bay, and a slot whose bridge would
  not meet material along its whole width is on a lug or a curve: both are
  counted in `PanelSummary::tabs_skipped` instead of being dropped silently;
- the ring is a routed contour, so `FrameAttachment::VCut` and
  `FrameAttachment::Mixed` are refused with `PanelError::InnerRailsScored`.

`PanelSummary::rings` counts the contours written. With `inner_rails = None`
nothing above happens: the size, the layers and the tab list are exactly the
bytes of before, which the round-trip and old-JSON tests pin.

## Deliberately out of scope

Vendor-specific panel formats, bed-of-nails fixtures (0.0.10 handles test data)
and automatic panel optimization. The specification is explicit; the tool does
not guess a panel for you.
