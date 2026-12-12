# Shell

The window is a full-size canvas with chrome floating above it. Every panel is an
overlay area, not a dock that consumes space, so the board stays visible under
the interface — a deliberate choice, and the reason `F` has to decide what
"visible" means.

## Modes

Four workspaces, each with its own toolbar, in the order a job goes:
`CAM`, `DFM`, `Panel`, `Stencil`. Apertures and components are not modes: the
aperture library and the parts window open from `Tools`, and placing a library
item writes an aperture or a footprint depending on what the item is. The theme
is chosen in `Preferences` only.

In the Parts window a placed component's pins are selectable and the selected
pin's net can be edited or cleared from the inspector.

DFM is a report over the board revision it ran on, not a live view: an edit, an
undo, a part change or a stackup change made after the check marks the findings
stale, and the window says so until the check runs again. A result that arrives
after the board moved is kept stale instead of being shown as current.

The grid is drawn through the board, not under a painted fill: a substrate
rectangle read as a black box covering the grid. Layers composite by kind, not
by file order: bottom-side documentation and mask, bottom copper, inner copper,
the drill pass, top copper, top mask, paste and silkscreen, then the outline.
Geometry never drops with zoom; only the D-code labels appear when a flash is
large enough to hold one.

`View → Annotations` switches the annotations the reference lists: D-codes
(`L`), pin numbers, net names, part references, part centroids and the pad
stack. Pin numbers and net names
come from the component table and are drawn as egui text over the board — a
constant size in points, on a plate, one frame behind while panning — and only
when a millimetre is at least 28 points wide. The pad stack paints, for every
drill hit in view, the hole and the outline of the pad it sits in. Part
centroids are a box with a centre cross; they were always on and the switch now
hides them, with `Top parts`/`Bottom parts` filtering by side.

components and mask/silkscreen are not drawn. The OBJ/STL export is still a
geometry-only solid.

CAM opens with New, Save, Open and Import; undo and redo; Move, Copy, Rotate,
Mirror and Delete; Origins, Measure, Trim, Align, Oversize and Quick part; then
Report, Stackup and Pour. Every other mode gets
only its own actions: build a panel, run DFM and extract nets, collect and author
apertures, author and place footprints, or generate paste and save a recipe.

Tools come before actions: `Measure` is the tool the ribbon arms, while Select
(`V`) and Pan (`P`) are keys, and the draw tools arm from their rows and the
Tools menu. `H` moves the cursor to the middle of the outline - the panel when one is
built - so an armed origin can be dropped there with one click. The view is
left alone while that point is on screen and recentres only when it is not. Once a tool is armed, the click on the canvas does what it says. The
contextual actions follow the tool group.

### The ribbon

Each mode keeps its own ordered list, so a command added to CAM does not appear in
DFM. The list is the row: a divider is an ordinary `separator` entry the owner
placed, stored in `layout.json` beside the command names, not a gap the drawing
infers from a group change.

The band is sized by the row, not by the window. The row is measured in a sizing
pass by adding its buttons to an empty left-to-right child — never with
`ui.horizontal`, which starts at the width it is offered and reports that back;
that measurement made the band span the window with the buttons huddled at the
left. The band is the measured row plus the panel frame's 8-point padding on
each side, clamped to the window less its 12-point margin; `Centred` and
`Strip` put its left edge at `screen centre − width / 2` and only `Left` caps
the band at 980 points. A short ribbon is therefore compact and centred; a long
one still hugs its row and does not scroll while it fits. `Full` spans the
window but keeps the row packed at the standard pitch and gives the spare width
to the two equal margins, so widening the window never opens a gap between
groups. A row that cannot fit scrolls horizontally, and DFM folds the tail into
**More** when its full row cannot fit. A mode with no entries draws no band at
all.

### The ribbon editor

Preferences → Tools shows the build's catalogue on the left and the active mode's
list on the right, with the mode tabs above. Double-clicking a catalogue command
or its ✓ arrow adds it, the grip and the arrows reorder it, and the ✕ removes
it; the right pane is the row, top to bottom. The catalogue's first row is
`— separator —`: its plus (or a double click) inserts a divider before the last
command, because a divider at either end is not a divider. In the right pane a
separator is its own row, `— separator —`, with the same grip, arrows and ✕ as a
command, so it can be dragged, moved and removed like one.

The stored list is normalised after every read and every edit: a leading or
trailing separator is dropped, two in a row collapse into one, and removing a
command takes along a separator that would be left dangling. A removed command is
remembered in the mode's hidden set, so it can be added back; a removed separator
is simply gone. Both live in `layout.json`, per mode, and survive a restart.

A mode's `Reset <mode>` button asks first: the row names the mode, says that the
default order and hidden set return, and offers `Reset` and `Cancel`. After a
reset the editor offers `Undo` for that mode, and Undo restores the exact stored
entry, including a mode that had none. The ribbon's own menu offers the same
question for all four modes. No reset runs on one click.

### Layers per mode

CAM, DFM and Panel list the whole stack in board order, with the two part rows
placed by the stack order: the parts are a view of the components, not file
layers, so they carry their own visibility dot, colours and count and never
reach an export. Stencil lists the two outer copper sides, every paste mask
that sits beside them and the board outline — the cut edge is what the stencil
is aligned to — with the same dot, type, name, colour swatches and count a CAM
row has; a board without paste layers shows its copper rows and the cut edge. Paste rows draw at the position the board order
gives them, and the mode does not reorder the stack.

A stack row is dragged by its grip, its name or its body: all three answer the
same gesture. A press starts the lift, the row under the pointer takes the drop
line, and a release over another row moves it — one `move_layer` undo step for a
board layer, a layout write for a part row. A press-and-release on the same row
is a click: it selects the layer (or leaves a part row alone) and moves nothing,
and a double click still isolates the layer. The board outline — the `Border`
layer, `LayerKind::Outline` — is a row like any other with its own visibility,
type, colours and count, and it keeps that row while a name filter narrows the
stack. The minus button asks before it deletes: the row names the active layer
and its object count and offers `Delete` / `Cancel`, and the status line says
what was removed.

Stencil draws no parts at all: no frame, no courtyard, no references, no parts
row and no parts switch, and a part cannot be put into the selection there. The
overlay's own switches (centroids, `Top parts`, `Bottom parts`, `Part
references`) are offered again as soon as another mode is in front, with that
mode's saved state.

### The Preferences footer

Every edit still writes through `Layout` and is saved at the end of the frame,
but the footer carries the explicit **Apply** the owner asked for. It writes
`layout.json` at that moment, updates the applied copy, and shows `Saved ·
14:32` in the window and on the status line. **Apply & close** is a close action
that saves only when there is something to save: on a clean layout it closes
without touching the file, on a dirty one it writes first and closes only when
that write worked, and a failure leaves the window open with its error and the
change in memory. Plain **Apply** is enabled only while the layout differs from
the copy confirmed by the last Apply (or by startup), so an automatic save does
not take the button away. A failed write leaves the old file intact and the
error in the window; the change stays in memory and Apply stays enabled. `Esc`
and the title-bar cross close without saving, as before.

The row is one line: `Reset all settings…` at the left, the Apply buttons at
the right, and the `Saved · 14:32` sentence between them next to a separator,
elided to the space that is left. The sentence leaves after six seconds and the
buttons keep their positions, because the row never grew for it. A row too
narrow for any honest slot leaves the sentence to the status line alone, which
already carries the same text.

`Reset all settings…` replaces the old one-click `Reset layout`. It asks first,
names what returns to its default (theme, units, panel widths, ribbon
arrangements, shortcuts, recent files and window positions), and offers `Reset`
and `Cancel`; `View → Chrome → Reset all settings…` opens the same question. A settings
file that cannot be parsed is renamed to `layout.json.broken-<unix-seconds>`
before the defaults are written, and the footer and status line say where it
went; a file from an older layout version is kept the same way. If it cannot be
moved aside it is left untouched and the defaults are not written over it.

### The tool-options strip

A setting is not a command, so the Tools menu lists only what can be started:
`Add polygon` is one row with no width field and no basic/contour submenu, and
`Draw trace`, `Add circle`, `Add ellipse` and `Add arc` are rows like the rest.
While a draw or measure tool is armed, a strip under the ribbon carries what
that tool owns.

- **Aperture** picks one of the codes the layer already has, with its shape
  glyph and size; choosing one copies its width and shape, and a trace keeps
  that D-code, so a line can reuse a pad's aperture.
- **Width** is a field in the current unit (mm or mils) with a step, the shape
  the line will take, and the two most recent widths as one-click presets.
- **Polygon** has its basic/contour flow and the segment count of the ring;
  **arc** names its three-point gesture.
- **Add flash** picks the pad's aperture from the same list, and its row also
  builds one: circle, rectangle, obround or polygon, one or two size fields in
  the current unit, and `Add to layer` allocates the code and selects it, so a
  pad can be made without opening the aperture editor. A code the layer no
  longer owns falls back to "new aperture" and the status line says why.

The strip is not a hint: the tool's name sits on it, while the click order and
the right-button confirmation stay in the status line. No tool armed means no
strip and no band: `Layout::strip_band` adds the strip's height to the stage the
same way the ribbon's is added, so the board is fitted to one rectangle and
arming a tool does not move the canvas. The widths, the chosen aperture per
tool, the flash code and the new-aperture draft, the polygon flow and the presets
are kept in `layout.json`, so the next session opens with the same strip.

### Tool, then objects, then the right button

One order holds for every command and every tool: the command is chosen first,
the objects are picked second, the right button confirms. No Tools entry asks for
a selection before it exists, and an entry with objects already picked does not
run at once either: choosing it drops that selection, arms the command, and
waits for the objects the operator picks next. Net and Via are commands like the
rest — they collect what they need from clicks instead of reading whatever was
highlighted before them. `Trim` is one tool with one click gesture. A click on a trace, arc or region
removes the clicked piece between its two nearest crossings with other visible
line objects, in one undo step, and the ends stay on the crossings; a piece
without a crossing on both sides is refused with a status line, and a span whose
crossings are the object's own ends removes the whole object. A click on empty
space starts a cut line instead: the second click ends it, the crossings are
marked while the pointer moves, and the right button cuts every visible trace,
arc and region the segment crosses in one undo step. The right button leaves
the tool when no line started; the typed `Cut trace` and the region's two-click
`Cut region` forms stay in the command list. DFM starts
in `Object`, CAM, Panel and Stencil in `Line`; switching modes drops the clicks
and the picked object, and `Esc` leaves either gesture without changing the
board.

`Delete` follows the same order as every other command: the key, the
`Edit → Delete` item and the ribbon arm the tool for the document in front, and
its marks are collected by clicks or a box, confirmed with the right button.
The built panel collects placed tabs, because a tab is not a board object; the
source board collects board objects. Before the first Build the document is
still the source, so `Delete` arms the board tool there and `R` stays a
panel-only key.

Parts follow the same order. `Delete part` in a Parts row's menu, and `Delete`
while a part is the only thing selected, arm `DeletePart` over an empty set: the
parts to remove are the ones clicked in the Parts table or on a pad that names
them, a second click takes one back out, and the right button removes the set as
one undo step and says how many went.

A confirmation reports its count: a tab Rotate or Delete says how many tabs
changed, generated bridges included in the delete, and a board Delete says how
many objects it removed.

Clicking a panel tab selects the tab and leaves the board's own picks alone; a
tab belongs to the panel, so only an armed tab tool collects tabs.

`New stencil aperture` in Stencil follows the same order: it collects copper
flashes on the top or bottom layer, a second click takes a pad back out and a box
adds every eligible pad inside it, while a silkscreen mark, a pour, an inner layer
or a paste opening is refused at the click with the command's wording. The right
button builds the window from the collected pads alone and drops the arm; `Esc`
drops the tool and the pads with it. The window keeps its own copy of that set:
`paste_source` reads it and never the selection slots, so the opening cannot be
seeded by whatever was selected before the command or after it.

While a tool waits for objects:

- a left click **adds** an object to the set, a second click on it takes it back
  out, and picks may sit in unrelated places on different layers;
- a left drag adds a whole area to the same set;
- the status line names the armed command, counts the picks, and says that the
  right button confirms and `Esc` cancels;
- the right button runs the command on everything picked so far — and that is
  why there is no context menu on it: a menu would have to fire a command before
  the set is complete, which is exactly what this rule prevents;
- on a touchpad a two-finger tap is the same confirmation;
- `Esc` leaves the tool, keeps the picks, and a second `Esc` clears them.

The confirmation is read from the button **press**, not from a click. A touchpad
tap moves the cursor a point or two, and egui drops a release that travelled
further than the click radius; listening for the press makes the gesture survive
that drift, and a right-button mouse press confirms the same way. The release
that follows a confirming press is swallowed so it does not pick the object
under it.

Hints follow the same rule: every entry that can wait for objects carries
"pick one or more objects anywhere on the board, then confirm with the right
button", and a dialog that needs objects first offers **Pick objects** instead of
**Apply**. A command that fires on the first click — the old behaviour — is a
bug, because it makes a set of several objects impossible.

## Layout

`Layout` is data: toolbar width (full, left, centred, strip), density (labels,
icons, compact), both side widths and whether each is collapsed, and the bottom
margin. Density is geometry, not a look: `Labels` draws a 40-point cell as wide
as the widest caption of the mode being shown plus 4 points either side, one
width for the whole row, narrowed to the room the band can hold so a long row
wraps its captions (two rows, then an ellipsis) instead of scrolling; the icon
stays at the top and the caption block is centred in the two rows under it, so a
one-line name sits in the middle of the same space a two-line name fills, in a
56 px band. `Full` measures the cell against the widest caption of the mode;
`Left` and `Centred` measure the widest whole word instead, so their cells wrap
at spaces and never inside one, and never go below 44 points. The two draw the
same row and differ only in its left edge — the margin or the middle — and
their band stays exactly as wide as that row, with no cap. `Strip` follows the
full-window caption measurement and hugs the row. `Icons` keeps the 30 × 28 cell
and a 50 px band with the name in the tooltip, and `Compact` shrinks both to
24 × 22 in a 40 px band. The band that is drawn, the stage top and
`Layout::visible_rect` all read the same height, so the canvas starts under
whichever row the user chose. `Full` spans the window but keeps the row packed
at the standard pitch and gives the spare width to the two equal margins, so
widening the window never opens a gap between groups. A row that cannot fit
scrolls horizontally, and DFM folds the tail into **More** when its full row
cannot fit. A mode with no entries draws no band at all.

The console geometry follows V5 with a larger type scale: a 12 px outer margin,
12 px gutters, a 44 px top bar, a 50 px toolbar, 430 px on the left and 400 px on
the right. Panels size to their content and stop at the gaps; an overflowing list
scrolls instead of covering its neighbour. The left column has one anchor: the
hint line owns the bottom of the stage and Coords sits directly on it, so a
project with three layers does not lift Coords into the middle and leave a strip
of board between it and the hint. It is
written to `$XDG_CONFIG_HOME/etcharion/layout.json` on exit and
read on start, so a collapsed panel stays collapsed. Windows uses
`%APPDATA%\etcharion\layout.json` instead.

The window asks for 1600 × 900 and leaves placement to the compositor. It does
not request a maximized state: under a tiling compositor `set_maximized` means
"to the edges", not the maximized column a tiling user gets from the maximize
key, and a client that resizes itself fights the layout it is placed in. A user
who wants the column maximized says so in the compositor's window rules.

`Layout::visible_rect` is the rectangle the chrome leaves free. The fit command
uses it; zooming is free to put geometry under the panels. A window resize
refits the board, because the first frame may be tiled at a different size than
the final window.

## Keys

| Key | Action |
|---|---|
| `V` | Select tool |
| `P` | Pan tool |
| `H` | move the cursor to the middle of the board |
| `F` | fit into the free area between the panels |
| `Shift+F` | fit the whole window, under the chrome |
| `[` / `]` | collapse the left or right stack |
| `L` | toggle D-code labels |
| `M` | move tool |
| `Shift+M` | measurement mode |
| `Ctrl+P` / `Ctrl+K` | command palette |
| `Ctrl+O` | open dialog |
| `Ctrl+S` | save the project to its current path |
| `F1` | help and this key table |
| `Esc` | close the palette, help or workspace window |
| `Ctrl+Z` / `Ctrl+U` | undo / redo |
| `R` | rotate the selected panel tab (Panel mode) |
| `Ctrl+R` / `Shift+Ctrl+R` | rotate the selection clockwise / anticlockwise |
| `Ctrl+T` / `Shift+Ctrl+T` | mirror the selection in X / Y |
| `Delete` | arm the Delete tool for the document in front (the built panel's tabs, the source board's objects); right-click confirms |
| arrows, `+`/`-` | nudge or widen the whole collected set by 0.1 mm (1 mm with `Shift`); an empty set says so |

## Help

`F1` opens one window with the whole first-run guide, not a paragraph per topic.The left column lists sixteen topics under the `Basics`, `Modes` and `System`
captions in the 170-point column every topic window shares; the right column is
the chosen page. The window keeps the shared 860 × 700 default, the 520 × 360
minimum and the 1000 × 900 maximum, and no page can resize it.

A page is a list of named sections. Each has a heading, one or two body
paragraphs, numbered steps, an optional `How to know it worked` line and the
terms that section introduces; the windows the page mentions follow at the end.
Sections come from the chapters of `docs/help-guide.md`: selection and measuring
share one topic, editing, drawing and parts share another, DFM and reports are
separate topics, `The window at a glance`, `Files`, `Origins` and `Limits` are
the shell's own pages, and troubleshooting has its own. The whole page and its
clips live in one vertical
`ScrollArea` bounded by the pane height, so a long chapter scrolls instead of
growing the window.

Every page is set in one scale, in `windows/help_type.rs`: the title is 17 pt on
a 24-point line, a section heading 12.5 on 18, the body and a numbered step 11.5
on 17, the `How to know it worked` caption 9.5 on 14 and its line 10.5 on 16, a
term and its meaning 10.5 on 15, and a clip caption 9.5 on 14. An inline label
uses the body size less half a point in monospace. One 6-point gap follows every
block and 14 points open a section; a step's number sits in a 22-point column,
so its text starts at the same indent everywhere. The column stops at 600
points, so a wide window does not make one page read wider than its neighbour,
and a long word wraps instead of leaving the pane.

The `EN`/`RU` chips in the header choose the guide's reading language, not the
program's. The interface, the ribbon, the panels and the window title keep the
language from Preferences; only the prose, the steps, the captions and the topic
list follow the chips, and the choice is kept for the session, so closing and
reopening Help returns to the same page in the same language. A label the guide
quotes in backticks — a command, a menu path, a field name — is a label the
operator sees in the program, so it is resolved through the interface localiser
even when the prose around it is in the other language; a key name or a file
name has no translation and stays as written.

Where the guide has an animated clip, it sits at the end of the section it
demonstrates: zoom under moving and zooming, layers under the layer table,
selection and measure in their own sections, move, trace, trim and the quick part
under the edit chapter, then apertures, panel, DFM and export. The pause button
under any clip stops every clip in the window (`HelpUi::clips_paused`), freezes
the phase at the frame on screen and stops the repaint request.

The search field filters the topic list by any word on a page: title, keywords,
intro, every section body, step, check line, term and the windows list, in the
interface language. There is no separate index to keep in step.

`Help → About` opens the compact About window: the wordmark, the version and the
build identity, the author, and the repository and sponsorship links. Each link
row has its own copy button, which puts that URL on the clipboard and says so for
a second. The window is 400 × 340 by default, may be dragged between 360 × 320
and 480 × 420, and clips the adapter line with an ellipsis rather than growing.

## Idle means idle

The frame loop does not ask for a frame because the window is open. egui repaints
on input, and everything that outlives an event asks for its own frames: a
running help clip every 16 ms, a load or write card and its spinner every 100 ms,
a scene or net worker every 50 ms, the About copy confirmation after its one
second, a pointer warp until its landing is checked (the two quiet frames), and
the GPU watchdog only when the last frame still owed one. `--frames N` is the
one measurement path that asks for each of its N frames and closes on the last.
An idle window therefore draws nothing until the pointer, the keyboard, the
compositor or a job produces an event, and the frame counter in the pointer log
stays flat instead of ticking at 60.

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

The Origins menu sets Space, grid, film box, panel array and, in Stencil, the
stencil origin. Grid follows Space until it is set and follows it again when
cleared. The grid is the working datum: film box, panel array and the stencil
datum follow it until each is set itself, and follow it again when cleared, so
moving the grid carries them and an explicit origin overrides it. In Stencil
mode the datum command (`Правка → Начало координат → Опорная точка…`), the Coords
readout, the Info card and the stencil export read from the stencil origin when
one is set and from the grid otherwise — and from Space when the grid is unset;
every other mode keeps reading Space. Clearing the stencil origin returns the
readout to the grid without erasing Space.

## Coordinate entry and the pointer

The X/Y figures in the status card are an entry as well as a readout. A typed
figure or a drag is remembered, not applied: the camera and the pointer move
once, when the edit commits — Enter, the release of the drag, or focus loss —
so a digit typed on the way does not pan the board, and nothing moves while a
button is down. The camera then centres on the coordinate and the pointer joins
it at the middle of the canvas. A helper lands within a pixel, so the camera is
nudged by the residual after the move and the figure sits exactly under the
pointer; the first click there commits the figure itself, not the vertex or
grid point snapping finds beside it. A figure the readout wrote from the pointer is
not a command: the card writes it before drawing the field and does not treat
that write as an edit, so moving the pointer over the board cannot ask for a
warp.

A Wayland compositor forbids a client moving the pointer. Preferences → Input →
«Move the pointer when a coordinate edit ends by itself» is off by default, and
governs a release or a focus loss: with it off the camera and the crosshair
still go to the coordinate and only the pointer stays put. Enter is a direct
command to the cursor and moves it even with the setting off, as `H` does. When it is on, the program runs `wlrctl` (or `ydotool`) for the move, waits
two frames for the position to settle and checks where the pointer landed; after
two moves in a row that did not land, the helper is switched off for the session
and the status line says so once. Every warp decision — target, pointer
position, whether the helper ran, its answer and whether the pointer arrived — is
written to the startup log.

Two environment variables exist for diagnosis. `ETCHARION_POINTER_LOG=1` writes
one pointer line per frame to the startup log: frame number, position, delta,
whether the pointer is over the canvas, the layer or panel under it, the button
state, the gate's armed/edit/pending/disabled state and the action it took; every
`CursorPosition` command this process sends is logged with the decision that
asked for it. `ETCHARION_NO_POINTER_WARP=1` switches every warp path off — the
gate, the portable command and the `wlrctl`/`ydotool` helper — so a run with it
proves whether a moving pointer survives the program being out of the picture.
With both unset the interface behaves exactly as before.

## Files

`Ctrl+O` and File → Open… raise one dialog: a path field and the recent list.
The interface has no native file picker, so the path is typed or picked from the
recent list; a directory, a `.etcharion` archive, an ODB++ or an IPC-2581 file
all land in the same field, because the parsers live in `etcharion-app` and the
interface only receives an `OpenHook` — a function that turns a path into a
board, a name and its sources.

The browser's places list is the way out of a tree that has no useful parent:
`Home`, `/` and every mounted volume, each with the drive glyph and the device
and filesystem on hover. On Windows the same list carries the probed drive
letters. The list puts the root first, then removable media under
`/run/media/<user>` or `/media`, then the rest by label; a long label is clipped
so the dialog keeps its width. Up from a volume root returns to this list
instead of stopping, and a click enters the volume. The open, import, save and
export dialogs all use the same browser and therefore the same places.

A dropped file opens the same way: the first dropped path of the frame goes
through `open_board`, which rebuilds the scene, the pick index and the layer
rows, resets the camera to fit and drops the history. Opening a board is not an
undoable edit; `Ctrl+Z` after opening does nothing rather than restoring the
previous board.

Saving has one rule: a project is always a `.etcharion` file. Only a board that
was opened from a project file has a save target, and `Ctrl+S` overwrites it. A
board built from a Gerber directory, an ODB++ or IPC-2581 file has no file of its
own — `Ctrl+S` opens Save as… instead of inventing a name in the working
directory, and the dialog proposes one beside the source — `gerbers/` suggests
`gerbers.etcharion` next to the directory, not inside it. The dialog forces the
extension: `out` and `out.zip` both become `out.etcharion`, because a project
wearing a source format's extension is a trap for the next tool that reads it.
Inputs stay read-only: no save ever writes over the Gerber files or the archive
it was opened from.

The recent list holds ten paths, newest first, without duplicates, and lives in
`layout.json` beside the panel geometry, so it survives a restart. The board the
command line opened is recorded too.

`--no-recent` on a bare launch or on `view` keeps this session out of those
lists: no opened or saved path is recorded, while the entries already in
`layout.json` stay as they were. `ETCHARION_PRIVATE_ROOTS` names folders whose
contents must not appear at all: a path equal to or under one is dropped from
the recent lists, the browser history, the startup log and every layout write,
and an entry left by an earlier run disappears as the layout is read. The
variable is colon-separated on Unix and semicolon-separated on Windows, with
both separators accepted on Unix. Comparison is by path component, so a
sibling that merely shares a prefix is untouched. This is a courtesy for keeping
customer work out of the interface, not a security boundary; whether a folder
may be read is decided by the file system's permissions.

## Active layer

Clicking a layer name in the Layers panel makes it the target for new objects;
the row is drawn selected. Until something is clicked the target is the first
visible copper layer, falling back to the first copper layer. Visibility is a
separate control — the colour dot — so hiding a layer does not move the target.
In Stencil a paste row can be clicked like a copper row, so the paste it names
becomes the drawing layer; a hidden paste layer stays out of picks and box
selections until its dot brings it back.

## What is still open

- Export (Gerber, Excellon, ODB++, IPC-2581, release) is available from the
  command line; File → Export opens the same writers as a dialog with a format
  card for each, per-layer selection and a destination browser. The release
  package stays command-line only.
- Stencil and symbol authoring have operations but no dialogs; the aperture
  library has its own window (`Tools → Aperture library…`, whose `Manage
  library…` row opens it whole), and the parts library is browsed in the Parts
  window.

Worker threads share an `Arc<Board>`; a rebuild snapshots it once. Edited layer
geometry is stored in the project archive (ADR 0006).
