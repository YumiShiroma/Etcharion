# Etcharion — finished wordmark

The 09 outline-stencil `ETCHARION`, finished. One cap height (320), one baseline
(360), 8-unit stencil gaps, and the 2 / 4 / 8 / 12 line set. The wordmark is
1800 × 520 and transparent; the mark is 512 × 512 and transparent. Amber `#d8a542`,
copper `#b9723c`, on `#101014`; the monochrome files are one ink, `#000000`.

## Where the origin sits

The origin is a **ring behind the E**: centre (143, 200), outer radius 195, inner
153, with a horizontal and a vertical axis running 16 units past the ring. The ring
is drawn behind the letters and cut by the letter's own box, so nothing of the mark
shows inside the E. The mark file is the same construction around the single E in a
512 tile; the icons are rasterised from it.

## Files

- `etcharion-wordmark.svg` — colour wordmark, 1800 × 520, transparent.
- `etcharion-mark.svg` — colour E mark, 512 × 512, transparent.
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
