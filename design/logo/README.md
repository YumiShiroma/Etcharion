# Etcharion — ten logo concepts

Ten hand-written SVG marks for an open-source CAM/DFM workstation, drawn on one
512 × 512 grid with a 64 px clear margin (a 384 px live area) and snapped to an
8-unit module, so every coordinate divides cleanly at 256 px and 128 px. The
stroke set is 2 / 4 / 8: 2 for scales, grids and centre lines, 4 for etch datums,
lead-ins and dimensions, 8 for routed contours, pad rings and frames; solid
masses are 16–48 thick and are read as material, not as strokes. Corners are
square-cut or bevelled at 45° like a milled edge — the only radius is 8 units on
flashed pads and solid plates — and clear space is the height of the E (one
40-unit bar), which the 64 px margin already contains on every side. Amber
`#d8a542` carries the mark, copper `#b9723c` adds a second material, teal
`#3f7c7a` is used once per mark as a datum or fiducial, and ink `#e6e6ea` is
reserved for type and hairlines; backgrounds stay transparent so the tile shows
through, there are no gradients, shadows or bitmap effects, and every mark
survives as a single-colour silhouette.

1. **Scribe** — `logo-01.svg` — A bold amber E cut once by a teal datum: the
   monogram is a scribed plate, and the line is the etch before it happens.
2. **Strata** — `logo-02.svg` — The E is built from stacked amber, copper and
   teal arms: a cross-section of the layer stack the program reasons about.
3. **Flash** — `logo-03.svg` — An A drawn in two strokes with a square aperture
   flashed into its counter, so the letter's hole is literally a pad.
4. **Route** — `logo-04.svg` — One closed 8 px toolpath outlines the E, entered
   by a copper lead-in and a teal entry pad: the contour a router would follow.
5. **Bridge** — `logo-05.svg` — The A's crossbar is a copper dog-bone tab
   carrying three mouse-bites, making panelisation part of the letter.
6. **Vernier** — `logo-06.svg` — An E whose arms are caliper jaws, with a 2 px
   scale on its spine and one teal dimension measuring the gap.
7. **Lattice** — `logo-07.svg` — A small E is held inside a 32-unit grid under a
   square tile, so the mark is snapped, counted and bounded.
8. **Register** — `logo-08.svg` — A drill-pad annulus sits on a registration
   crosshair with four teal fiducial ticks: the origin every layer registers to.
9. **Lockup** — `logo-09.svg` — The scribe E above a letter-spaced ETCHARION and
   a CAM · DFM line: the full signature when the mark needs to speak.
10. **Recess** — `logo-10.svg` — A solid amber plate with the E removed, so the
    page background draws the letter: etching as subtraction.

The wordmark in `logo-09.svg` is deliberately **live text**, not outlines: it is
set in `ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto,
"Helvetica Neue", Arial, sans-serif` at weight 500 with 9 units of letter-spacing
(and 8 on the `CAM · DFM` line), so the file stays dependency-free and needs no
webfont. Convert it to paths before any release where font metrics must be
frozen. `index.html` embeds a decorative copy of each mark for the paper preview —
ink is remapped to `#24242a` and the hues deepened there so hairlines and type
stay legible — and uses a `brightness(0)` CSS filter for the one-colour tile; the
linked SVG remains the canonical file.
