# Panelization

A panel is a normal board. Panelization builds one canonical board out of many
instances plus the fabrication features around them, so every downstream step —
DFM, export, artwork, diff — works without a panel-specific code path.

## Panel specification

`PanelSpec` is Qt-free, serializable and stored in the project next to the
unflattened source board. Reopening a project re-opens the specification, not a
flattened result, so a panel can be edited after it was created.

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

- every source layer stays one layer: its objects are copied once per instance
  and translated inside it, so the panel has the board's own layer set plus the
  features it adds;
- a `Panel_Outline` rectangle is added, because the instance outlines say where
  each board is, not where the panel ends;
- fiducials are circle flashes on a `Fiducials` copper layer, 2.5 mm from the
  field's inner edge, with the distance from the field's sides set by
  `fiducial_margin_mm` (2.5 mm by default) and a `Fiducials_Mask` opening of
  3 mm. They sit between the panel edge and the V-cut line, at three corners of
  a full frame or along the two rails when the frame is on two sides, so they
  survive depanelization;
- the attachment is V-cut, tabs or mixed. Mixed scores the internal seams and
  routes the array border, so the frame leaves with the tabs while the boards
  split along straight lines. V-cut puts a scribe on a `V-Cut` layer of kind
  `Other`, drawn above copper: one line down the centre of every inter-instance
  gap in each direction, plus the four field-boundary lines, all running from
  panel edge to edge. The stroke is the source profile's line width, or 0.1 mm
  when there is no profile. A non-rectangular board is boxed
  first, so the board edge exists. Tabs draw
  bridge regions on a `Mouse-bite` layer of kind `Other`, placed above copper,
  route the array border on `Panel_Route` and leave a gap in the route at every
  bridge. One row of `tab_holes` holes (3 or 5 by default) is spread evenly
  across each tab on its centre line — the middle of the gap or the rail — at
  the `mouse_bite_mm` diameter; a tab too narrow for the count gets fewer, and
  a solid tab has none. The same holes are flashed on `Mouse-bite_Drill` of
  kind `Drill`, so the Excellon writer exports them as hits. Both `Other`
  layers draw with `LayerColors::PANEL`, the outline palette set, and open
  visible: a built panel shows its break lines without a click. A bridge between
  two boards is material across the gap and is placed once, not once from each
  side.

### Manually placed tabs

A tab can also be placed by hand, independent of the automatic attachment:
`PanelSpec::placed_tabs` is a list of `Tab`, each with `at` in panel
millimetres on the cut line, an `angle_deg`, a bridge `width_mm` along the cut
and `depth_mm` across it, a `holes` count at `pitch_mm` and `hole_mm`, and a
`copper_free` switch. For every entry the build draws the `width_mm × depth_mm`
bridge as a region on `Mouse-bite`, drills the row of `holes` on the tab's
centre line on `Mouse-bite_Drill` (the same layer the automatic bites use, so
the Excellon writer carries them), and, when `copper_free` is set, clears a
`TAB_KEEPOUT_MM` (0.25 mm) margin around the bridge on every copper layer as a
clear region. All geometry is rotated by `angle_deg`; a row that does not fit
the bridge is shortened one hole at a time rather than squeezed, so the pitch
stays as entered. A specification with an empty list builds exactly the layers
it built before, and one saved without the field loads it as empty.

Panel mode's `Place tab` tool is the interface to that list. It arms, names
itself in the status line, and stays armed: a left click places another tab,
a right click confirms the set and leaves the tool, and `Esc` cancels. The
click lands on the nearest cut line within `SEAM_SNAP_MM` = 1 mm — a vertical
seam keeps the click's y and takes the line's x — and otherwise stays where it
was clicked. The first tab is `Tab::default_at`: 2.0 mm deep and wide, four
0.5 mm holes at a 0.75 mm pitch, copper-free, angle 0. A placed tab is selected
by its own rectangle in panel space rather than by the board picker; the
selected tab draws its four corners and a cross at every hole in the overlay,
drags through the grid and seam snaps, turns a quarter with `R`, and is removed
with `Delete`. The features step's `Placed tab` section edits depth, width,
hole count, pitch, drill and copper-free as label/control rows.

Each add, move, rotate, remove and field change is one `Commit::tabs`, which
stores the two `PanelSpec` values because the tabs are not board geometry.
`History::undo_tabs` and `redo_tabs` restore the spec and refuse a board step
while the derived panel is in front, so `Ctrl+Z` in Panel mode only travels tab
steps. After a step the panel board is rebuilt in place once, keeping the
camera, the open steps and the document.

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

The board and the panel are two documents, not two states of one field:

- **source** — the board as loaded and edited; CAM, DFM and Stencil work on it;
- **panel** — the last build, derived from a revision of the source; Panel mode
  shows it and Stencil can target it with its own Target switch, Board or
  Panel.

Building a panel parks the source instead of replacing it: CAM still shows the
board it was built from, and DFM never sees the flattened array. The panel
remembers the source revision and the specification it was built from; if either
changes, the result step says the panel is stale and Build refreshes it. Nothing
rebuilds in the background — a parked document does no work until it is brought
in front.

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

## Checks

DFM is a check on the single board, run **before** panelization: it is the board
that has the copper, the drills and the spacing rules, and a report naming
`layer.c0r0` says nothing about the panel the fab receives. Building a panel
does not start a check, in the application or in `etcharion panel`; run `dfm` on
the source while it is still one board.

## Deliberately out of scope

Vendor-specific panel formats, bed-of-nails fixtures (0.0.10 handles test data)
and automatic panel optimization. The specification is explicit; the tool does
not guess a panel for you.
