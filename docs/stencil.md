# Stencil frames

## The document

Stencil is a document, not a mode over the board. Choosing the mode copies the
board it is set to — the source, or the built panel when the target says so —
and every paste edit, opening, fiducial and drawing lands in that copy. CAM and
DFM keep editing the source; entering Stencil refreshes the copy when the
target changed since the last copy, so a CAM paste edit reaches Stencil while
stencil-only layers and the stencil datum stay. A target layer deleted in CAM is
removed from the copy too: only layers the stencil document added itself
(fiducials, paste masks) survive a refresh. Re-entering with no target edit
keeps the copy's own edits. `Source` / `Panel` in the mode row is the base of
the copy: choosing the other one starts it again and drops its edits. The
Stencil layer list's header carries the same add, delete, rename, visibility and
column actions as the CAM list; adding there creates a top paste layer, and a
stencil-only layer can be deleted from the copy directly.

The copy is stored in the project beside the board, so it survives a restart.
Saving writes both documents, and an unsaved stencil edit keeps the project
dirty exactly like a board edit. Undo in Stencil steps through the stencil
copy's own edits; a CAM step is never replayed on it.

A stencil frame is tooling, not decoration. Its outline, corners, cutouts and
registration marks are what the stencil sheet is cut around, and they belong in
the stencil export beside the paste. The frame is not board data: it is never
part of a layer stack, a selection or an undo step.

## Storage

Frames live in `~/.config/etcharion/stencil-frames.json`, written atomically
through the same temporary-and-rename path as every other book. One entry is:

```json
{
  "id": "frame-1",
  "name": "Frame",
  "kind": {
    "kind": "gerber",
    "path": "/abs/path/to/frame.gbr",
    "width_mm": 546.81,
    "height_mm": 690.78,
    "segments": 212,
    "arcs": 11
  }
}
```

A Gerber frame is stored **by reference**: the absolute path of its own file and
the extents measured when it was imported. The file is read where it lies and is
never copied. The path is the only name the book keeps; the file's header, which
may name a customer job, is never stored, printed or committed. `read_frame`
renames the parsed layer to `Frame` and drops its X2 attributes before the
geometry leaves the reader.

A rectangle frame is created from four numbers and needs no file:

```json
{ "kind": "rectangle", "width_mm": 737.0, "height_mm": 737.0,
  "corner_mm": 4.0, "line_mm": 4.0 }
```

A referenced file that has vanished stays listed. Its entry reads
`cannot read: the file is missing` and offers `Remove`; it is not silently
dropped, because a missing file must be visible before an order is cut.

## Origin

The frame's origin is always its centre. `read_frame` translates the drawing so
the centre of its visible extents is `(0, 0)`, and every placement centres that
point on the stencil datum — the stencil origin when the operator set one, Space
otherwise. The paste aligns to the frame, not the frame to the paste. Nothing in
the book stores a position or an angle, and no command translates or rotates a
frame. An imported stencil set has no outline layer and its files carry the
frame around `(0, 0)`, so the import keeps that zero as the Space origin
instead of shifting the drawing to its lower-left corner.

## The panel

The Stencil panel carries the frame card above `Layers`: a thumbnail of the
contour with a centre cross, the frame's name, its size (`737.00 × 737.00 mm ·
corner 1.00 mm`), and `origin centre · in the export on`, with `Library…` and
`Import…`. The `Don't use` button puts the frame aside: the canvas and the export
stop using it, the `Frame` row leaves the list, and the entry stays in the
library. The card says
that the eye on the `Frame` row hides the frame from the canvas and the export
without forgetting the choice.

The layer list gains one `Frame` row with the same dot, grip, name cell and two
colour swatches as every other row. The dot takes the frame off the canvas and
out of the stencil export together, and the row leaves the list while no frame
is chosen. The `Stencil frames` window lists every entry with a 40 × 40
thumbnail of its own contour, scaled from the same
`FrameArtwork` the card draws and marked with the centre cross: a rectangle and
a referenced Gerber look like the frame, and a broken reference keeps a dashed
placeholder with its reason. The chosen entry carries an accent dot and an
accent border. `New rectangle…` unfolds a card inside the window with labelled
`Width`, `Height`, `Corner` and `Line` fields in millimetres, starting at
737 × 737 × 1 × 1, and `Add` / `Cancel`; a broken reference cannot be chosen.
The footer's `Don't use a frame` clears the choice and says in the status line
that the entry stays in the library; `Remove` still deletes it.

## Fiducials

The stencil is registered by pad-shaped marks on a layer of its own. `Collect
fiducials` brings that layer (`Fiducials`) to the stencil document, selects it
and arms the collection: click pads or drag a box, then confirm with the right
button, and the confirm writes the layer with them. The layer is ordinary data
of that document, so the project saves it with the stencil copy, and it is the
layer the stencil export writes beside the paste. It is written only when the
set has something to copy, so a set every pick was refused for leaves the
document unchanged and reports the count; collecting again adds to the same
layer. Each picked pad is copied with its own aperture shape and point, and
identical pads share one target D-code, so two pads of one aperture produce one
target aperture and two objects. `Esc` drops the tool and the set. A pick that
is not a flash, or a pad whose aperture is missing, is skipped and counted in
the report.

## The export

When the frame's dot is on, the stencil export writes a `Frame.gbr` beside the
paste layers. The frame is placed on the same datum the paste is written from,
so the file's coordinates are the frame's own numbers around the datum, and the
status line names that datum.

The fiducial layer is written as `Fiducials.gbr` from the same datum, beside the
selected layers and `Frame.gbr`, even when only the paste rows are ticked. The
footer and the progress card count it only when the layer exists, its row is
visible and it has objects; without it nothing extra is written. A layer that is
ticked as well is not written twice.

## Paste generation

`Generate paste` grows every outer-copper flash into an opening on the matching
paste layer. An explicit outline aperture takes the same kernel offset as the
plain shapes: a positive expansion grows it, zero keeps the pad as drawn, and a
negative expansion erodes it (an opening that closes leaves no paste pad). The
release metrics use the opening's smaller side over stencil thickness for the
aspect ratio and its area over the aperture walls for the area ratio, over every
shape family the paste builder grows. The Stencil panel under `Recipes…` reports
the pad count, minimum area ratio and the below-area / below-aspect counts,
recomputed from the paste layers when the document is reopened, refreshed or
entered so it survives a restart without a new generation; the Info panel stays
about the selected object. Fresh paste layers — generated or created by the
stencil aperture window — take the layout's Paste slot colours (the selected
layer theme or its override), not the model's built-in defaults.

## Openings

`New stencil aperture` is the Stencil command that builds an opening: it arms
the collection, copper flashes on the top or bottom layer join by a click or a
box, the right button confirms and `Esc` drops the tool and the set. The
status line calls it `Stencil aperture`. `New aperture` is the standard aperture
editor command: it opens `Aperture editor` from every mode. A stored
`new_aperture` key from an older layout still loads the editor it names.

## Tests

`crates/project/src/frame.rs` reads a synthetic Gerber written to a `TempDir`,
pins the centre, the measured extents, the segment and arc counts, and the three
refusals (unreadable, empty, not Gerber). `crates/ui/src/frame_book.rs` pins the
book round trip, an import that keeps only the path and numbers, a missing
reference, a rectangle with no path and a refused write. The application's
writer test pins `Frame.gbr` being written from the paste datum.
`crates/ui/src/windows/frames_art.rs` paints a rectangle and a referenced Gerber
into the same 40-point square, and `frames_view.rs` pins the chosen dot, the
idempotent `Use`, `Don't use` keeping the entry, `Remove` clearing the choice,
the 737 × 737 × 1 × 1 form and the broken row that cannot be chosen.
`crates/ops/src/fiducial.rs` pins the collected aperture sharing, the flash-only
refusal, the panel mapping and the refused point outside every instance, and the
application's writer test pins `Fiducials.gbr` from the stencil datum.
