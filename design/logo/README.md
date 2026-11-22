# Etcharion — ten stencil wordmarks

The whole name is the logo. Ten letterings for `ETCHARION` are drawn as paths on
a 1600 × 400 field, and each has a matching `E` cut from the wordmark’s own first
glyph. There is no live text, no font, no gradient and no shadow; every SVG is
flat stroke and fill.

## Letterform system

- **Canvas.** Wordmarks: 1600 × 400 with a 40-unit clear margin, so the live field
  is 1520 × 320. Cap height is 296 (y = 52…348) for the monoline variants; Outline
  stencil’s contour is 320 (skeleton 288) and Tape/scribe is 320. Everything is
  snapped to an 8-unit grid.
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
296 (Outline’s contour is 320, Tape 320): 56–63% of the tile. Variant treatment
comes with it: e02 keeps
the 4-unit copper floor, e04 the 24-unit plate bars, e06 the slab blocks, e07
the 45° arm cuts, e09 the outer contour and copper hairline, and e10 is the
negative plate with the same `E` as a hole. The tile is otherwise transparent
and the gallery supplies the `#101014` square; e10 is the exception, the amber
plate itself. The positive outline of the negative `E` is the mask path, so the
plate and the glyph can never drift apart. e09a/b/c add the 06 datum in the
`E`’s lower-left break; the rest of the glyph is identical.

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
| 9 | Outline stencil | square contour end; uniform 320 cap | as 1 in both contours; 10-unit amber band, 8 gap, 2-unit copper hairline; 09a/b/c and b2–b5 seat the datum in the E break/corner |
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

## 09 — refinements

The 09 family is redrawn on one cap line and one baseline: E, T, C, H, A, R, I,
O and N each measure y = 40…360, a 320-unit cap with the baseline at 360. The
outline keeps 09’s letterforms — no 06 slab shapes — and uses cap-aware skeleton
ends: square where a stem or arm must close, butt inside a joint. The A apex,
feet, R leg and N joins are set to that same line; there are no per-letter
vertical offsets and no small-cap or ascender variation.

The E keeps a deliberate lower-left stencil break, a square opening centred on
the stem/arm junction. It is 24 units in the base and 09a, 38 in 09b, and 44 in
09c. The 06 datum — circle radius r, cross 2.5r, strokes 2/4 — is seated on that
centre. 09a uses r8, 09b r14, 09c r16; 09c offsets the mark 1.5 units along the
45° diagonal. The opening always clears the circle and cross (2, 1.5 and 0.5
units respectively), and c’s cross tips stay 0.5 inside the E’s original outer
edge. The mark never adds width: the E’s bounding box is unchanged from the base
(70…216 in the wordmark, 183…329 in the 512 tile), because the mark replaces the
break rather than sitting beside it. It is the datum, not a dot: the same origin
the board, the drill file and every layer register to.

The corner rule: the datum replaces the E’s lower-left corner, not the bowl,
and the corner is cut back by the mark’s clearance; b2 keeps 2 units to both cut
ends and the original bounds 70–216 / 40–360. b3 moves the same r14 mark 7 units
out along the 45° diagonal, so the cross tips pass the old bounds by 4.45 and
the wordmark is shifted +2.23 to keep the composition centred and the E–T gap at
16.

The origin rule: the datum now *is* the E’s lower-left vertex (70,360), its
4-unit cross collinear with the vertical outer edge x=70 and the horizontal outer
edge y=360, and the amber corner stops 2 units from the r14 circle, so the outer
lines read as drawn from the mark. b4 clips the datum to the E footprint
(70–216 / 40–360, circle inside); b5 runs the full mark, arms half 18.5 (4.5 past
the circle, 18.5 past the edges) and a 2-unit 45° inner hairline to the inner
contour, so the mark grows to 51.5–1530 / 40–378.5 while the letters stay centred
at 800.

The original pair is kept for comparison as `w09-original.svg` and
`e09-original.svg`; `w09.svg` / `e09.svg` are the uniform base without the mark.
The fourteen review renders are in `preview/`.

## Files

`w01.svg` … `w10.svg` are the wordmarks; `e01.svg` … `e10.svg` are their `E`
tiles. The 09 refinements add `w09a/b/c.svg`, `e09a/b/c.svg`, `w09b2/b3.svg`,
`e09b2/b3.svg`, `w09b4/b5.svg` and `e09b4/b5.svg`; the pre-refinement pair is `w09-original.svg` /
`e09-original.svg`. `index.html` is
the gallery: the 09 refinements at the top, then the ten base variants with the
wordmark on the app background, `E` tile, 32 px check and a one-colour silhouette.
`preview/` holds the fourteen 1600 × 400 and 512 × 512 PNGs for review. Single-colour
previews use a `brightness(0)` CSS filter on the same files; the SVGs themselves
are already flat stroke and fill, so they invert or print as one colour without a
second asset.
