# Shell

The window is a full-size canvas with chrome floating above it. Every panel is an
overlay area, not a dock that consumes space, so the board stays visible under
the interface — a deliberate choice, and the reason `F` has to decide what
"visible" means.

## Modes

Six workspaces, each with its own toolbar: `CAM`, `Panelize`, `Analysis`,
`Aperture`, `Component`, `Stencil`. 2D and 3D are a toggle, not a mode.

In Component mode a placed component's pins are selectable and the selected pin's
net can be edited or cleared from the inspector.

3D draws the board envelope as an orbitable solid: drag to rotate, scroll to
zoom. The preview uses the bounding envelope so a dense Edge_Cuts ring does not
collapse into slivers; the OBJ/STL export uses the hulled outline.

CAM keeps the Import → DFM → Etch → Panel → Output ribbon. Every other mode gets
only its own actions: build a panel, run DFM and extract nets, collect and author
apertures, author and place footprints, or generate paste and save a recipe.

Tools come before actions: Select, Pan and Measure are armed in the toolbar, then
the click on the canvas does what the tool says. The contextual actions follow
the tool group, and CAM keeps its preparation ribbon after it.

## Layout

`Layout` is data: toolbar width (full, left, centred, strip), density (labels,
icons, compact), both side widths and their vertical split, and the bottom
margin. The console geometry follows V5 with a larger type scale: a 12 px outer margin,
12 px gutters, a 44 px top bar, a 50 px toolbar, 300 px on the left and 336 px on
the right. Panels size to their content and stop at the gaps; an overflowing list
scrolls instead of covering its neighbour. It is
written to `$XDG_CONFIG_HOME/etcharion/layout.json` on exit and
read on start, so a collapsed panel stays collapsed.

`Layout::visible_rect` is the rectangle the chrome leaves free. The fit command
uses it; zooming is free to put geometry under the panels. A window resize
refits the board, because the first frame may be tiled at a different size than
the final window.

## Keys

| Key | Action |
|---|---|
| `V` | Select tool |
| `H` | Pan tool |
| `F` | fit into the free area between the panels |
| `Shift+F` | fit the whole window, under the chrome |
| `[` / `]` | collapse the left or right stack |
| `L` | toggle D-code labels |
| `M` | measurement mode |
| `Ctrl+P` / `Ctrl+K` | command palette |
| `F1` | help and this key table |
| `Esc` | close the palette, help or workspace window |
| `R`, `Shift+R`, `X`, `Y`, `Delete`, arrows, `+`/`-` | editing |

## Snapping and the grid

Snapping is set in the status panel with two independent checkboxes. Grid rounds
to the step; Object first picks the object under the cursor with pads preferred over traces,
then snaps to that object's nearest vertex within ten points; Object wins over
Grid. Zoom keeps the world point under the cursor fixed for the wheel, a touchpad
pinch (`zoom_delta`) and the status slider. A pinch also reports a drag; panning
is suppressed while zooming, and pan uses the per-frame pointer delta rather
than the cumulative drag delta.

The grid and the coordinate readout use a settable origin, stored in the layout.
`Set` takes the cursor position, `Reset` returns to world zero; the grid and X/Y
are drawn relative to it.
The snapped point carries crosshair guides. The scene grid has a fixed 1 mm
pitch in world coordinates, so zooming reveals more or fewer lines rather than
changing the pitch.

## What is still open

- DFM and netlist extraction run on worker threads. The worker receives a
  cloned board; that snapshot cost remains until columnar storage exists.
- The 3D view is an envelope solid; components, outline cut-outs and real
  material colours are not drawn.
- Layer geometry edits are not persisted in the project archive; components are.
