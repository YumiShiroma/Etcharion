# Shell

The window is a full-size canvas with chrome floating above it. Every panel is an
overlay area, not a dock that consumes space, so the board stays visible under
the interface — a deliberate choice, and the reason `F` has to decide what
"visible" means.

## Modes

Six workspaces, each with its own toolbar: `CAM`, `Panelize`, `Analysis`,
`Aperture`, `Component`, `Stencil`. 2D and 3D are a toggle, not a mode.

The toolbar only shows buttons that do something. A mode whose tools are not
built yet shows the shared actions and nothing else, which is honest about the
state of the port.

## Layout

`Layout` is data: toolbar width (full, left, centred, strip), density (labels,
icons, compact), both side widths and their vertical split, and the status strip
height. It is written to `$XDG_CONFIG_HOME/etcharion/layout.json` on exit and
read on start, so a collapsed panel stays collapsed.

`Layout::visible_rect` is the rectangle the chrome leaves free. The fit command
uses it; zooming is free to put geometry under the panels.

## Keys

| Key | Action |
|---|---|
| `F` | fit into the free area between the panels |
| `Shift+F` | fit the whole window, under the chrome |
| `[` / `]` | collapse the left or right stack |
| `L` | toggle D-code labels |
| `M` | measurement mode |
| `Esc` | clear selection and measurement |
| `R`, `Shift+R`, `X`, `Y`, `Delete`, arrows, `+`/`-` | editing |

## What is still a stub

- The cursor panel shows a fixed readout; it does not yet follow the pointer,
  because the scene reports positions only through the selection.
- Panels cannot be resized by dragging yet; the layout file has the fields, the
  splitter does not exist.
- `Analysis`, `Aperture`, `Component` and `Stencil` modes open the shared panels;
  their own tools land in the next stages.
