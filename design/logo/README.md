# Etcharion — ten stencil wordmarks

The whole name is the logo. Ten letterings for `ETCHARION` are drawn as paths on
a 1600 × 400 field, and each has a matching `E` cut from the wordmark’s own first
glyph. There is no live text, no font, no gradient and no shadow; every SVG is
flat stroke and fill.

## Letterform system

- **Canvas.** Wordmarks: 1600 × 400 with a 40-unit clear margin, so the live field
  is 1520 × 320. Cap height is 296 (y = 52…348); Outline stencil uses 288 and
  Tape/scribe 320. Everything is snapped to an 8-unit grid.
- **Weights.** Line work uses 2 / 4 / 8 / 12: 2 for baselines, hairline reveals
  and datum ticks; 4 for the copper channel floor and datum cross; 8 for the
  Etched hairline; 12 for the main monoline. The Cut-counter bars are 24-unit
  **fills**, the Outline band is a 10-unit **masked contour**, and the Negative
  plate is a **fill**; these are plate treatments, not extra line weights.
- **Gaps.** Every stencil gap is 8 units, measured edge to edge, and the same
  measure is kept throughout one variant. Only counters break: `O` opens at top
  and bottom, `A` through the right end of its crossbar, `R` through the bottom
  of its bowl. `E`, `T`, `H`, `I`, `N` and `C` have no enclosed counter and stay
  whole, which is how a real stencil is cut. Segmented and 45° variants break
  further, but always by 8 units.
- **Terminals and corners.** Terminals are square-cut, never rounded. The `C`
  and `O` corners are 45° chamfers; the `A` apex is bevelled flat so it reads as
  a milled cut, not a spike. The only radius in the set is the circular counter
  of `O` in Cut counter. Terminal shape per variant is listed below.
- **Palette.** Background `#101014`, amber `#d8a542`, copper `#b9723c`, ink
  `#e6e6ea`. Amber carries the letter, copper is a secondary cut or datum, ink is
  reserved for engraved hairlines. Each mark also reads as one flat colour.

## The E rule

`e01.svg` … `e10.svg` are 512 × 512. The `E` is the *same path geometry* as the
first glyph of its wordmark, at 1:1 — no redraw, no optical correction, no
different weight. It is centred on the square (optically, by its ink bounds) at a cap height of
296 (288 for Outline, 320 for Tape): 56–63% of the tile, counting the Outline’s
contour. Variant treatment comes with it: e02 keeps
the 4-unit copper floor, e04 the 24-unit plate bars, e06 the slab blocks, e07
the 45° arm cuts, e09 the outer contour and copper hairline, and e10 is the
negative plate with the same `E` as a hole. The tile is otherwise transparent
and the gallery supplies the `#101014` square; e10 is the exception, the amber
plate itself. The positive outline of the negative `E` is the mask path, so the
plate and the glyph can never drift apart.

## Variants

| # | Variant | Terminal shape | Break / gap |
|---|---|---|---|
| 1 | Stencil grotesque | square butt | 8 at O top/bottom, A crossbar right, R bowl bottom |
| 2 | Milled groove | square channel stop | as 1; 12 amber channel with a 4-unit copper floor |
| 3 | Etched hairline | square hairline | as 1; 8 stroke, 60 tracking, 2 cap and baseline rules |
| 4 | Cut counter | square plate cut | O is a circular ring with 8 gaps; A and R open through single rectangular slots |
| 5 | Tape/scribe | square, condensed | as 1; 12 stroke at 40 tracking, 320 cap |
| 6 | Datum slab | 8 × 32 slab block | as 1; copper datum cross on A, 2-unit copper baseline |
| 7 | Monoline stencil | 45° cut on E arm ends and C terminals | 8-wide 45° bands at O top/bottom, A crossbar middle, R bowl middle |
| 8 | Segmented | square milled stop | 8 at every run joint: E middle arm, T stem, C waist, H crossbar, A apex and crossbar, R leg, I stem, N diagonal, O top/bottom |
| 9 | Outline stencil | square contour end | as 1 in both contours; 10-unit amber band, 8 gap, 2-unit copper hairline |
| 10 | Negative plate | square hole end | as 1, but the gaps stay amber and become the bridges that hold the counters |

1. **Stencil grotesque** — geometric caps; `O`, `A` and `R` open where a stencil
   must break, while `E`, `T` and `H` stay whole.
2. **Milled groove** — every 12-unit stroke is a routed channel with a 4-unit
   copper floor, stopping square where the cutter lifts.
3. **Etched hairline** — 8-unit hairlines, 60 units of air and a measured cap and
   baseline: a drawing before it is a display face.
4. **Cut counter** — 24-unit plate bars with the `O` counter cut as a circle and
   the `A` and `R` counters opened by single rectangular slots.
5. **Tape/scribe** — condensed 12-unit caps at 40 units of tracking, a plotter
   label for a tall rack.
6. **Datum slab** — slab terminals, a copper datum cross on the `A` crossbar and
   a copper baseline; the edges read as chiselled.
7. **Monoline stencil** — one 12-unit monoline, square ends, with every break and
   the `E` arm ends cut on a 45° axis.
8. **Segmented** — two or three milled runs per letter, each starting and
   stopping with an 8-unit gap, the way a router leaves a joint.
9. **Outline stencil** — only the contour: a 10-unit amber edge with a 2-unit
   copper hairline inside it.
10. **Negative plate** — amber plate, letters removed; the counters survive
    because 8-unit bridges hold them.

## Files

`w01.svg` … `w10.svg` are the wordmarks; `e01.svg` … `e10.svg` are their `E`
tiles. `index.html` is the gallery: wordmark on the app background, `E` tile,
32 px check and a one-colour silhouette for each variant. Single-colour previews
use a `brightness(0)` CSS filter on the same files; the SVGs themselves are
already flat stroke and fill, so they invert or print as one colour without a
second asset.
