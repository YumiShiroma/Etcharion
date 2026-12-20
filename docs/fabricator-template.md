# Fabricator capability form

DFM checks only what your fabricator actually promises. This form is what to ask
them for; fill it once per fabricator and you have a profile that says who set
each limit and on what basis.

Send the whole form to the fabricator's sales engineer or process engineer. If
they answer with a public capability table instead, that works too: the numbers
are what matter, and the last section says how to turn them into a profile.

Everything below is the **fabricator's** claim, not ours. Etcharion ships no
ready profile: a fresh install checks nothing until you create a profile from
this form or from a template you import. Five example capability tables are
compiled into the build as examples — Резонит rigid and flex, and JLCPCB rigid,
flex and HDI; [templates/README.md](templates/README.md) lists them with their
sources, dates and what each leaves unset. `Examples…` in the profile window
copies them into `~/.config/etcharion/dfm-templates/` once without overwriting
an existing file; `Choose…` picks a JSON file and `Import…` validates and
copies it into the same store. Delete removes the template file and never
changes a profile already created from it. The template format and the import
rules are in [the DFM guide](dfm.md#template-format).

## How to fill it

- Say which **board type** the answers describe: rigid, flex, rigid-flex or
  HDI. Limits differ between them, and a profile is created for one board type,
  so do not mix a flex table into a rigid profile.
- One row per parameter, one column per service level the fabricator sells
  (common names: standard / advanced / premium — use theirs). If they sell no
  tiers, say so and give one column.
- Where a value depends on copper foil thickness, give the table for 18, 35, 70
  and 105 µm (or the thicknesses they use). If it does not depend on foil, write
  one value and mark the foil column "—".
- Put a unit on every number. `0.2` alone is not an answer.
- Where they refuse to publish a value, write "по запросу" — the profile will
  mark it as not checked rather than guess.

## 1. Copper features, mm

| Parameter | Foil 18 µm | Foil 35 µm | Foil 70 µm | Foil 105 µm |
| --- | --- | --- | --- | --- |
| Minimum conductor width | | | | |
| Minimum conductor spacing | | | | |
| Minimum spiral conductor width (coils, heaters) | | | | |
| Minimum spiral conductor spacing | | | | |
| Clearance between a polygon and other copper | | | | |
| Hatched polygon: minimum line / minimum gap | / | / | / | / |
| Copper to routed contour, outer layers | | | | |
| Copper to routed contour, inner layers | | | | |
| Copper to board edge when scored, outer | | | | |
| Copper to board edge when scored, inner | | | | |
| Copper to plated hole, inner layers | | | | |
| Copper to non-plated hole, all layers | | | | |
| Copper to a mask opening that does not expose it | | | | |
| Spacing between copper exposed by mask (finish: ______) | | | | |

## 2. Holes and vias, mm

| Parameter | Value |
| --- | --- |
| Smallest plated hole (drill) | |
| Largest plated hole | |
| Via diameter range (min–max) | |
| Microvia diameter range (laser) | |
| Microvia depth ÷ diameter limit | |
| Plated hole depth ÷ diameter limit (aspect ratio), by board thickness | |
| Annular ring, mounting pad | |
| Annular ring, via | |
| Minimum distance between the edges of two holes | |
| Smallest non-plated hole | |
| Metallised half-hole diameter range | |
| Minimum board thickness | |
| Board thickness range | |

## 3. Solder mask, mm

| Parameter | Value |
| --- | --- |
| Mask expansion beyond copper (min / max) | / |
| Minimum mask web between two openings (green/blue/red) | |
| Minimum mask web (black/white/film) | |
| Mask opening for text on laminate, minimum width | |
| Mask opening for text on solid copper, minimum width | |

## 4. Silkscreen, mm

| Parameter | Value |
| --- | --- |
| Minimum line width | |
| Minimum text height | |
| Minimum silk-to-mask-opening clearance | |

## 5. Paste and stencil (if they stencil)

| Parameter | Value |
| --- | --- |
| Stencil area ratio limit | |
| Stencil aspect ratio limit | |
| Stencil thickness range | |
| Aperture reduction rules (pitch-dependent) | |

## 6. Board and panel

| Parameter | Value |
| --- | --- |
| Board type (rigid / flex / rigid-flex / HDI) | |
| Minimum board size | |
| Maximum board size | |
| Layer count range | |
| Base materials available (Tg, high speed, RF) | |
| Surface finishes available | |
| Scoring: minimum board thickness, tolerance | |
| Routing: cutter diameter, tolerance | |
| Panel: maximum size, gap between boards, tabs | |

## 7. Process notes worth asking for

- Do they check designs before production, and against which rules (their own
  DRC, IPC class 1/2/3)?
- Which class do they assume if the order does not say?
- What do they reject most often, and what is the value they wish designers
  used? This is usually the most useful answer in the whole form.
- Is there a published capability page or PDF? Ask for the link and the date —
  the profile should say where the numbers came from.
- For flex and rigid-flex: minimum coverlay opening and coverlay-to-copper
  clearance, stiffener materials and thicknesses, bend radius for static and
  dynamic bending, and finished thickness including adhesive.

## Turning the answers into a profile

A profile is a JSON file whose keys are the shape of the profile window; the
example below is a working minimum, and every key it omits is simply not
checked. The short version:

```json
{
  "id": "fabrika-2026-11",
  "name": "Fabrika, standard level, 35 µm",
  "ipc_class": 2,
  "trace_width_nm": 200000,
  "spacing_nm": 200000,
  "copper_to_edge_nm": 400000,
  "drill_min_nm": 200000,
  "drill_max_nm": 6500000,
  "annular_nm": 150000,
  "aspect_max": 10.0,
  "mask_expansion_min_nm": 25000,
  "mask_web_nm": 100000
}
```

Distances are nanometres (`0.2 mm` = `200000`), ratios are plain numbers.
Anything you leave out is not checked — an empty field never means "unlimited".

Keep the file with your projects, pass it explicitly
(`etcharion-app dfm board.gerber --profile my-fabrika.json`) or create a profile
from it in the DFM window. Include the fabricator's link and the date in `name`
or a comment, so a year later you know which table it was.

**Sharing it.** If your fabricator's table is public and you are willing to
share the template, open an issue with the JSON and the link; it is imported
like the built-in examples and credited to whoever contributed it. Installed
templates are user data in `~/.config/etcharion/dfm-templates/`; the build
carries only the five examples and `Examples…` copies them there on request.
Do not send us their PDF or a scan of it — a link and the numbers are enough.
