# Etcharion — finished wordmark

The 09 outline-stencil `ETCHARION`, finished. One cap height (320), one baseline
(360), 8-unit stencil gaps, and the 2 / 4 / 8 / 12 line set. The wordmark is
1740 × 400 and transparent; the mark is 652 × 652 and transparent. Amber `#d8a542`,
copper `#b9723c`, on `#101014`; the monochrome files are one ink, `#000000`.

## Where the origin sits

The origin is no longer a datum in the E's lower-left corner. It is a **left arc
with an axis** that runs to the E's stem and stops there: radius 190 around the
stem's centre (92, 200), the arm reaching from x = -116 to x = 92 at y = 200, the
arc running from (92, 10) to (92, 390). Nothing of the mark crosses the letter, so
the E reads at full strength and the origin reads as the point the word starts
from. The ring is weight 7 over a 12-weight copper edge; the mark file carries the
same geometry at 236 around (205, 256).

The E is the wordmark's own first glyph: `etcharion-mark.svg` is the same paths,
never redrawn.

## Files

- `etcharion-wordmark.svg` — colour wordmark, 1740 × 400, transparent.
- `etcharion-mark.svg` — colour E mark, 652 × 652, transparent.
- `etcharion-wordmark-mono.svg` — the same wordmark paths in one ink, `#000000`.
- `etcharion-mark-mono.svg` — the same mark paths in one ink, `#000000`.
- `icons/mark-16.png` … `mark-512.png` — transparent amber marks at 16, 24, 32,
  48, 64, 128, 256 and 512 px.
- `icons/etcharion.ico` — 16, 32 and 48 px entries embedded.
- `README.md` — this note.

The gallery (`index.html`) and the `preview/` renders have moved to the private
`etcharion-internal` repository; they are not part of the public tree.

## Use

Use the mark at 32 px or larger; 16 px is the favicon/minimum and was checked to
read as an `E` (the datum becomes a corner dot). Use the wordmark at 240 px width
or larger. On light or one-colour surfaces use the `-mono` pair; the colour files
are for the `#101014` app background. The mark can be placed on the app tile
without a background, or on paper with the mono file.
