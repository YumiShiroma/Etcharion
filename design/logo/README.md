# Etcharion — finished wordmark

The 09 outline-stencil `ETCHARION`, finished. One cap height (320), one baseline
(360), 8-unit stencil gaps, and the 2 / 4 / 8 / 12 line set. The wordmark is
1600 × 400 and transparent; the mark is 512 and transparent. Amber `#d8a542`,
copper `#b9723c`, on `#101014`; the monochrome files are one ink, `#000000`.

## Why the datum is the corner

The origin mark is not a dot inside the E. Its centre is the E’s lower-left vertex
(70,360); the 4-unit cross is collinear with the letter’s vertical outer edge
x = 70 and horizontal outer edge y = 360, so the plus and the corner are one
shape and the outer lines read as drawn from the origin. The corner strokes stop
2 units from the r14 circle; nothing crosses it. The circle is weight 2, the cross
weight 4, and the arms are 18.5 (4.5 past the circle, 18.5 past the outer edges).
The 45° hairline that once ran from the origin to the inner contour is removed.

The E is the wordmark’s own first glyph: `etcharion-mark.svg` is the same paths,
at 1:1, with the same datum; never redrawn. It sits at 62.5% of the 512 tile,
centred as the glyph; the datum extends into the lower-left corner. The wordmark
letters occupy 70–1530 × 40–360 (centre 800); the mark’s ink reaches
51.5–1530 × 40–378.5 and the mark file reaches 164.5–329 × 96–434.5.

## Files

- `etcharion-wordmark.svg` — colour wordmark, 1600 × 400, transparent.
- `etcharion-mark.svg` — colour E mark, 512 × 512, transparent.
- `etcharion-wordmark-mono.svg` — the same wordmark paths in one ink, `#000000`.
- `etcharion-mark-mono.svg` — the same mark paths in one ink, `#000000`.
- `icons/mark-16.png` … `mark-512.png` — transparent amber marks at 16, 24, 32,
  48, 64, 128, 256 and 512 px.
- `icons/etcharion.ico` — 16, 32 and 48 px entries embedded.
- `preview/wordmark.png` — 1600 × 400 on `#101014`.
- `preview/mark.png` — 512 × 512 on `#101014`.
- `preview/mark-32.png` — 32 × 32 on `#101014`.
- `preview/mono.png` — the mono pair on `#eceae3`.
- `index.html` — the finished gallery; all links resolve.
- `README.md` — this note.

## Use

Use the mark at 32 px or larger; 16 px is the favicon/minimum and was checked to
read as an `E` (the datum becomes a corner dot). Use the wordmark at 240 px width
or larger. On light or one-colour surfaces use the `-mono` pair; the colour files
are for the `#101014` app background. The mark can be placed on the app tile
without a background, or on paper with the mono file.
