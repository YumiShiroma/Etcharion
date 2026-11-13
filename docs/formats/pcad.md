# P-CAD ASCII

P-CAD 2006 writes `ACCEL_ASCII`: a parenthesised tree, with the units and the
`mils`/`mm` suffix on nearly every number, so `etcharion_model::import` does the
reading (see `import-conventions.md` §1).

## Two files, one design

A project often carries the design twice, and they are not interchangeable:

| | `src/sample.pcb` | `…/Project Outputs/pcad acii/sample.PCB` |
|---|---|---|
| what | the original, P-CAD 2006 PCB 19.02.9589 | Altium's re-export after importing it |
| texts | 57 | 38 |
| `(extent w h)` | on every text | none |
| `justify` | `Center` on the captions | dropped |
| caption style | `T:H120W12 [1]` | `T:H75W12` |
| pad styles | 1 978 | 40 |
| refdes texts | 312 | 311 — `XP2` is gone |

Altium keeps the design (components 312, vias 528, nets 248, drills 762 all
survive, and the Gerber/ODB++/IPC-2581 exports are made from its own copy) but
its P-CAD *exporter* is lossy. A reader judged on the re-export inherits every
one of those losses and cannot tell them from its own bugs, so the original is
the file to read and the file to test against.

## Text records

```lisp
(text (pt 251.252 184.125) "sample" (textStyleRef "T:H120W12 [1]")
      (rotation 90.0) (justify Center) (extent 16.1163 4.1148) )
```

- the style name carries a ` [n]` variant suffix; the definition holds the real
  `fontHeight` and `strokeWidth`, which need not match the name (`T:H75W12` is a
  100 mil face);
- `rotation` is a clockwise angle stated against the board and does not add to a
  part's turn — the placement moves the anchor only (`import-conventions.md` §3);
- a placement names the graphics variant it uses, and its
  `patternGraphicsRef` then repeats *every* variant's attributes. Read only the
  named one: a `CPD5_HOR_1` part lists `HorL`, `HorR` and `Primary`, and taking
  the last put `C6`'s designator where `Primary` would have had it - on the pad
  instead of beside it;
- a designator's `(pt)` is already turned. A pattern definition states its
  designator at `(7.25, 0.375)`; the same pattern placed at 90° states
  `(-0.375, 7.25)` — the definition's offset turned a quarter. Turning it again
  puts the label twice as far out as the file says, and on a dense board that is
  what makes labels sit on their neighbours;
- `justify` names what the point means: `Center` centres the string on it, the
  corner words anchor a corner;
- `(extent w h)` of a *stroke*-styled text is the metric the face has: two captions
  of one face differ by exactly one character step
  (`16.1163 − 14.0208 = 2.0955 mm`), which with the cap height below fixes the glyph
  ink at 0.59 of it and the step at 0.86.
- `fontHeight` is a *line* height, not a cap height: the capitals reach 0.8 of it.
  Both other renderings of this board agree - the Gerber export draws an `H50W5`
  designator about 1.0 mm tall where the style says 1.27, and the made board
  prints it at the same size. Drawing the full height made every string a fifth
  too tall.
- A style can carry both a stroke and a TrueType face, and
  `textStyleDisplayTType` picks one; the same nominal style then states different
  boxes (`SAP223P` 14.0208 × 4.1148 stroke, 12.21317 × 3.6195 TrueType). Compare
  like with like, or not at all.

Texts also live inside pattern definitions (`patternDefExtended` →
`patternGraphicsDef` → `layerContents`), where their coordinates are in the
part's frame and they are drawn once per placement — the polarity `+` marks come
from there.

## Counters on sample (original)

drills 762 · components 312 · vias 528 · nets 248 · texts 57 (5 captions, 52 in
patterns) · pad styles 1 978 · board outline 49 segments.

## Testing

- A dialect test parses the original's shape: mm units, a `[1]` style suffix,
  `justify Center` and `extent`, and checks the caption is centred on its anchor.
- The review corpus reads both files of a design and reports the difference, so a
  loss has to be explained rather than assumed.
