# Metrics log

Append-only record of every number this port has produced, so the final build
can be compared against the starting point instead of against memory.

## How to use it

- One entry per measurement, newest at the bottom of its stage.
- Every entry states the command, the build profile and the fixture. A number
  without those is deleted, not quoted.
- `docs/benchmarks.md` stays the curated summary; this file is the raw history,
  including the runs that were later improved.
- Entries keep their original wording. Earlier entries name planning files and window mockups that have since
  moved out of this repository; those files are not part of the public tree.
- When a stage closes, copy its headline rows into **Baseline** below. That table
  is what "before and after" compares against.

## Environment

| Field | Value |
|---|---|
| CPU | Intel Core i5-6200U, 2 cores / 4 threads |
| Memory | 11 GiB |
| Integrated GPU | Intel HD Graphics 520 (SKL GT2), Mesa 26.2.4 |
| Discrete GPU | NVIDIA GeForce 940M, driver 580.178.04 |
| Vulkan | 1.4.363, both devices visible to one loader |
| Session | Wayland, niri (Smithay compositor) |
| Display | 1920x1080 |
| Rust | 1.100.1, edition 2024 |
| Date of first entry | 2026-10-28 |

## Baseline (start of the port)

Taken from the Python implementation and from the first Rust measurements, so
every later row has something to beat.

| What | Python | Rust, first measurement |
|---|---|---|
| Open the 958k-object board | ~24 s GUI, 14.4 s headless load | parse + model + scene, see 0.0.1 |
| Render, fabrication layers, 1080p | 28–33 fps on the 940M (QSG path) | **200.9 fps** offscreen |
| Render, all layers, 1080p | not measured | 53.8 fps |
| Pick an object | not measured | 0.004 ms after a 463 ms index build |
| Gerber output | reference | 19/19 byte-identical, Arduino Mega |
| Pour a copper layer | Shapely, seconds | 431 ms, board-D `F_Cu` |

## 0.0.1 — GPU selection and presentation

`etcharion gpu-probe`, 1280x720, 300 frames, clear only.

| Device | Median frame | FPS |
|---|---:|---:|
| NVIDIA 940M | 3.213 ms | 311 |
| Intel HD 520 | 0.520 ms | 1924 |

A clear-only frame is presentation-bound; the discrete path pays for a cross-GPU
copy. This is why the GPU choice was revisited with a real board.

| Check | Result |
|---|---|
| Adapters enumerated (Vulkan) | 2 |
| Out-of-range index rejected | `adapter index 9 is out of range; 2 adapters were found` |

## 0.0.1 — board rendering

board-D AGX Thor baseboard, 27 Gerber layers, release build, offscreen, 200 frames,
20 warmup, GPU waited each frame.

| Scene | Device | Instances | Before LOD | After LOD |
|---|---|---:|---:|---:|
| Fabrication layers | 940M | 193,070 | 200.9 fps | **218.8 fps** |
| Fabrication layers | HD 520 | 193,070 | 60.4 fps | **66.5 fps** |
| All 28 layers | 940M | 1,364,764 | 53.8 fps | **58.6 fps** |

Windowed shell, 1600x900: 60.0 fps on both devices — the compositor paces the
window to the refresh rate, so the shell proves the budget but not the headroom.

Parsed: 958,957 objects, 0 unknown aperture macros, 0 unsupported commands,
0 failed region triangulations. Blank-frame check: 107,501 of 262,144 pixels lit.

## 0.0.2 — picking

| Metric | Result |
|---|---:|
| Index build, 958,957 objects | 463 ms |
| Pick latency | 0.004 ms |
| Hits at a known pad, 50 repeats | 50/50 |

Before cached object extents: 4,844 ms to build the same index.

## 0.0.2 — D-code labels

60-frame run at 12x fit: 2,196 labels drawn. At fit: 0 labels, which is the
intended threshold behaviour (25 points per millimetre).

## 0.0.3 — project format

| Direction | Check | Result |
|---|---|---|
| Rust → Python | `etcharion-cli debris <archive> --json` | 19 layers analysed, no complaints |
| Python → Rust | `etcharion project read <archive>` | 19 members, kinds and sides preserved |

## 0.0.5 — writer parity

Byte comparison against the oracle on the same board.

| Fixture | Gerber identical | Excellon identical |
|---|---:|---:|
| Arduino Mega | **18 / 18** | 1 / 1 |
| board-D AGX Thor | 27 / 35 | 1 / 1 |

The board-D gap is rounded pads: both sides write an `AM` outline, but the
reference samples corner arcs with about one degree of overlap.

## 0.0.5 — boolean kernel

board-D `F_Cu`, rings only, release build.

| Metric | Result |
|---|---:|
| Rings in | 6,082 |
| Compounds out | 4,804 (812 holes) |
| Copper area | 4,399.295 mm² |
| Wall time | 237 ms |

## 0.0.5 — pour, including stroked traces

`etcharion pour`, release build.

| Fixture | Rings in | Regions out | Holes | Wall time |
|---|---:|---:|---:|---:|
| board-C Universal, copper | 140 | 140 | 0 | 5 ms |
| board-A, copper | 1,484 | 48 | 1,360 | 84 ms |
| board-D AGX Thor, `F_Cu` | 12,657 | 3,170 | 786 | 431 ms |

Before stroking traces, the board-D row was 6,082 rings in and 4,804 regions out:
pads and their traces were separate pieces of copper.

## 0.0.6 — ODB++ import

Arduino Mega fixture, imported from `arduino-odb.zip` and poured, release build.

| Metric | Result |
|---|---:|
| Layers with geometry | 2 |
| Pads | 86 |
| Lines | 0 |
| Skipped features | 0 |
| Unknown symbols | 0 |
| Pour: rings in | 86 |
| Pour: compounds out | 86 |
| Copper area | 198.394 mm² |
| Wall time | 7 ms |

Cross-check against the same board imported from Gerber: 86 pads, 198.394 mm²,
79.424 x 49.960 mm against 79.420 x 49.960 mm. The 4 µm gap is symbol rounding.

## 0.0.6 — round trip through both formats

Arduino Mega, exported from the Gerber import and read back, release build.

| Format | Compounds | Area | Bounds |
|---|---:|---:|---|
| Original (Gerber) | 86 | 198.394 mm² | 79.424 x 49.960 mm |
| ODB++ round trip | 86 | 198.394 mm² | 79.424 x 49.960 mm |
| IPC-2581 round trip | 86 | 198.394 mm² | 79.424 x 49.960 mm |

Layers, sides, apertures, pads and traces survive; nets and stackup are counted
and reported because the model has no field for them yet.

## 0.0.7 — DFM

`etcharion dfm`, default JLCPCB profile, release build.

| Fixture | Findings | Breakdown | Wall time |
|---|---:|---|---:|
| Arduino Mega | 0 | — | < 10 ms |
| board-C Universal | 0 | — | < 10 ms |
| board-A | 0 | — | < 10 ms |
| board-D AGX Thor | 3,258 | all `drill.microvia` (info) | ~1 s |

With the spacing rule added, same profile, release build:

| Fixture | Findings | Breakdown | Wall time |
|---|---:|---|---:|
| board-C Universal | 715 | all `copper.spacing` | 14 ms |
| board-A | 2,050 | all `copper.spacing` | 134 ms |

The board-D result is the interesting one: before the microvia rule the same
board produced 3,258 **errors** for its 0.1 mm laser vias judged against a
mechanical-drill minimum. Classifying them as information turned a wall of red
into what it is.

## 0.0.8 — panelization

Arduino Mega, 2x2, gap 3 mm, rail 5 mm, 1 mm fiducials, V-score on. Release build.

| Metric | Result |
|---|---:|
| Instances | 4 |
| Fiducials | 3 |
| V-score seams | 2 |
| Panel size | 228.90 x 127.52 mm |
| Build time | 6 ms |
| Panel DFM findings | **0** |

Before the panel gained its own outline layer, the fiducials sat outside every
instance outline and the panel reported 439 copper-to-edge errors. Adding
`Panel_Outline` — and making the edge check use the union of outline layers
instead of the first one — took that to zero.

## 0.0.9 — stackup

board-D AGX Thor, auto-built stackup.

| Metric | Result |
|---|---:|
| Rows | 19 |
| Copper rows | 10 |
| Total thickness | 1.565 mm |
| Validation issues | 0 |

## 0.0.10 — connectivity extraction

`etcharion netlist`, release build.

| Fixture | Nets | Objects connected | Wall time |
|---|---:|---:|---:|
| Arduino Mega | 86 | 172 | 6 ms (debug) |
| board-C Universal | 64 | 778 | **4 ms** |
| board-A | 180 | 4,771 | **6,607 ms** |
| board-D AGX Thor | — | — | did not finish in 600 s |

Two runs of board-A tell the story:

| Change | Nets | Objects | Time (debug) |
|---|---:|---:|---:|
| pairwise sweep only | 273 | 1,993 | 141,651 ms |
| + drill index | 273 | 1,993 | 137,532 ms |
| + midpoint containment | 180 | 4,771 | 39,657 ms |

The midpoint check made it both faster and more correct: a trace lying wholly
inside a pour has no boundary contact, so the sweep alone missed the connection.

The segment index replaced the pairwise sweep entirely:

| Change | board-C | board-A | board-D |
|---|---|---|---|
| pairwise sweep (release) | 4 ms | 6,607 ms | did not finish in 600 s |
| + segment index | 45 ms | 967 ms | 20,439 ms |
| + separate region index | **24 ms** | **343 ms** | **8,385 ms** |

The segment index alone broke containment: a trace inside a pour does not touch
the pour's boundary, and the segment tree has no segment near it. A second index
over region boxes restored those joins and made the whole pass 2.4x faster again.
Final counts: board-C 66 nets / 775 objects, board-A 310 / 4,648, board-D 1,904 /
56,566.

## 0.0.11 — libraries

Arduino Mega, `etcharion library --collect`.

| Metric | Result |
|---|---:|
| Aperture items collected | 18 |
| Layers contributing | 12 |
| Library items after collect | 18 |

## 0.0.12 — automation

Arduino Mega, four-step recipe, debug build.

| Step | Result |
|---|---|
| netlist | 86 nets |
| dfm | 0 findings |
| pour | 86 regions |
| export | 19 files |
| whole run | **85 ms** |

## 0.0.13 — shell

| Metric | Result |
|---|---:|
| Modes | 6 + 2D/3D toggle |
| Panels as overlay areas | 6 |
| Layout persisted to | `$XDG_CONFIG_HOME/etcharion/layout.json` |
| Frame rate, Arduino Mega | 60 fps (display-paced) |
| Tests | 127 |

## 0.0.14 — CAM mode

| Metric | Result |
|---|---:|
| Layer groups | 8 (by kind, empty ones hidden) |
| Table tabs | 3: layers, apertures, findings |
| CAM toolbar | fit, fit window, pour, DFM, undo/redo, rotate, mirror ×2, delete, stackup, tables, labels |
| Tests | 127 |

## 0.0.15 — Analysis mode

| Metric | Result |
|---|---:|
| Profiles selectable | 2 (JLCPCB, Rezonit) |
| Finding card fields | rule, layer, measured, limit, message |
| Netlist extraction | on demand, reported as a count |
| Tests | 127 |

## 0.0.16 — Panelize mode

| Metric | Result |
|---|---:|
| Spec fields | columns, rows, gap, rail, fiducial, V-score |
| Build | 2x2 Arduino panel in one click, then DFM runs automatically |
| Tests | 127 |

## 0.0.17 — Aperture and Component modes

| Metric | Result |
|---|---:|
| Aperture source | collect from the board: 18 items on the Arduino fixture |
| Component source | add a 0603 footprint, or any part already in the library |
| Apply | aperture to the target copper layer, footprint centred on the board |
| Tests | 127 |

## 0.0.18 — Stencil mode

| Metric | Result |
|---|---:|
| Expansion range | −0.1 … +0.3 mm (negative shrinks, which fine pitch needs) |
| Release metrics | area ratio and aspect ratio per opening |
| Thresholds | area 0.66, aspect 1.5 |
| Tests | 131 |

## 0.0.19 — Film compensation

| Metric | Result |
|---|---:|
| Datum | board origin; every coordinate multiplied by the scale |
| Offset | applied to aperture dimensions and trace widths, not to polygon vertices |
| `film` on Arduino Mega | 2 copper layers, 172 objects, 4 apertures, 0 ms |
| `film` on board-C Universal | 2 layers, 795 objects, 32 apertures, 1 ms |
| `film` on board-A | 2 layers, 4 913 objects, 84 apertures, 6 ms |
| Regions | 419 on board-A scaled but not grown — offsetting a filled ring needs the outline kernel |
| Tests | 134 |

## 0.0.20 — Stackup editor

| Metric | Result |
|---|---:|
| Editable fields | kind, linked copper layer, thickness, material |
| Row operations | add copper, add dielectric, remove, rebuild from board |
| Validation | thickness, link, duplicate and dielectric-link issues, live |
| Preview | isometric slabs rebuild on every edit in the same window |
| Tests | 134 |

## 0.0.21 — Command palette and help

| Metric | Result |
|---|---:|
| Palette commands | 19: six modes, fit, fit window, pour, DFM, stackup, tables, save, labels, measure, theme, help, both stacks |
| Shortcut rows in help | 15 |
| New shortcuts | F, Shift+F, M, L, [ , ], Ctrl+P / Ctrl+K, F1, Esc |
| Context guard | board shortcuts are suppressed while a text field has focus |
| Tests | 134 |

## 0.0.22 — Named workspaces

| Metric | Result |
|---|---:|
| Stored fields | name, layout, mode, theme |
| Storage | `$XDG_CONFIG_HOME/etcharion/workspaces.json`, rewritten on save and delete |
| Operations | save current, apply, delete; saving an existing name replaces it in place |
| Tests | 136 |

## 0.0.23 — Recipes and authoring dialogs

| Metric | Result |
|---|---:|
| Stencil recipes | named expansion/thickness pairs, stored in `stencil-recipes.json`, applied or deleted in the panel |
| Aperture editor | circle, rectangle, obround, rounded rectangle; added to the project library |
| Footprint editor | pad rows with X, Y, diameter; any number of pads; added to the library |
| Ops coverage | custom aperture round-trips through `add_aperture` into a layer |
| Tests | 138 |

## 0.0.24 — V5 console chrome

| Metric | Result |
|---|---:|
| Tokens | near-black canvas, opaque `#11171f` panels, amber accent, 7 px panel radius |
| Chrome | 10 px outer margin, 6 px gutters, 40 px top bar, 46 px toolbar |
| Stacks | 288 px left with a live status panel, 322 px right |
| Stage ribbon | Import → DFM → Etch → Panel → Output with live state and click-to-mode |
| Scene grid | 1–2–5 spacing ladder, 44–100 pt between lines, every fifth brighter |
| Inspector | hero card, mode summary and quick actions when nothing is selected |
| Frame time | 16.674 ms median (60 fps) on the Arduino Mega fixture, 940M |
| Tests | 138 |

## 0.0.25 — Persistence and visual depth

| Metric | Result |
|---|---:|
| Persisted | theme, mode, geometry, collapses in `layout.json` version 1; written on change, not only on exit |
| Migration | an older layout file is replaced once, so V5 geometry takes effect |
| Edge stubs | appear only when a stack is collapsed; reopen it with one click |
| Inspector cards | library item, panel summary, finding with a measured/limit bar, stencil release, selection with position |
| Table | column headers, state badges, layer dots, a footer with the current row count |
| Light theme | loaded from the layout and applied; verified on the Arduino fixture |
| Tests | 138 |

## 0.0.26 — Parity corpus

| Metric | Result |
|---|---:|
| Fixtures | 2: `simple` (Gerber + Excellon), `x2` (attributes) |
| Files compared | 3, all byte-identical |
| Task | `cargo xtask legacy`; `--regen` rewrites the corpus with the oracle |
| CI | parity job enabled on push and pull request |
| Parser fix | `.ger` is accepted as a Gerber extension, matching the oracle |
| Tests | 138 |

## 0.0.27 — Revision diff

| Metric | Result |
|---|---:|
| Matching | layer by name; object by kind, aperture, width, polarity, points and holes |
| Reported | layers added/removed/changed, objects added/removed, apertures added/removed/retyped, bounds |
| CLI | `etcharion diff <before> <after> [--json]` |
| Simple revision | one added pad → layers ~1, objects +1; 6 ms debug |
| Tests | 142 |

## 0.0.28 — Background jobs

| Metric | Result |
|---|---:|
| Worker | `crossbeam-channel`, bounded, one job at a time, named threads |
| Progress | spinner in Analysis, the DFM window, the DFM stage and the status panel |
| Stale results | the previous report stays visible until the new one arrives |
| Arduino DFM | completed in the background; badge turned `DFM · OK`, stage `02 DFM OK` |
| Snapshot | the worker gets a cloned board; the clone remains until columnar storage |
| Tests | 142 |

## 0.0.29 — Component model

OpenAir-Max ODB++ job, release build.

| Metric | Result |
|---|---:|
| Layers | 11 |
| Objects | 14 393 |
| Components | 204 (12 top, 192 bottom) |
| Component pins | 655 |
| `parts` wall time | 128 ms |
| Component panel | lists 204 components by reference and value |
| Tests | 144 |

## 0.0.30 — IPC-2581 components

| Metric | Result |
|---|---:|
| Read fields | `refDes`, `part`, `layerRef`, `Location`, `Xform`, `Pin` number/name/net/location |
| Synthetic fixture | 1 component, 2 pins, both connected (GND, VCC), 90° rotation |
| Side | resolved from the component's `layerRef` |
| Tests | 145 |

## 0.0.31 — Net-aware clearance and annular rings

OpenAir-Max ODB++ job, release build, `etcharion dfm --json`.

| Finding | Without nets | With nets |
|---|---:|---:|
| `copper.spacing` | 3 351 | **82** |
| `annular.ring` | 100 | 100 |
| Total | 3 451 | **182** |
| Wall time | — | 1.9 s including connectivity |

Connectivity removes 97.6% of clearance findings on this board: same-net copper
was the bulk of the noise.

## 0.0.32 — Interface polish

OpenAir-Max ODB++ job, 11 layers, 204 components.

| Metric | Result |
|---|---:|
| Type scale | body 13, small 11, button 12.5, mono 12, heading 15 |
| Chrome | 12 px margin, 12 px gutters, 44 px top bar, 50 px toolbar |
| Stacks | 300 px left, 336 px right |
| Content sizing | 11-layer panel ends at its last row; 204 components cap and scroll; table and inspector fit their content |
| Contextual toolbar | six tool sets; CAM keeps the stage ribbon |
| Snapping | grid 0.5 mm and object vertices within 10 pt, toggled in the status panel |
| Tests | 149 |

## 0.0.33 — Drill aspect ratio

| Metric | Result |
|---|---:|
| Rule | board thickness / drill diameter against `aspect_max` |
| Limits | JLCPCB 10:1, Rezonit 8:1, 1.6 mm nominal when the stackup is empty |
| OpenAir-Max | 0 additional findings; 182 total, 1.9 s |
| Tests | 151 |

## 0.0.34 — Tool modes, snap controls and width discipline

OpenAir-Max ODB++ job, component selected.

| Metric | Result |
|---|---:|
| Inspector width | fixed 336 px; content is truncated, never widens the panel |
| Tools before action | Select / Pan / Measure armed first; V, H, M shortcuts |
| Snapping | independent Grid and Object checkboxes; step disabled with Grid off |
| Snap feedback | accent cross at the snapped cursor position |
| Defaults | Grid on at 0.5 mm, Object off |
| Tests | 151 |

## 0.0.35 — Mask and silkscreen rules

OpenAir-Max ODB++ job, release build.

| Rule | Findings |
|---|---:|
| `mask.expansion` | 678 |
| `silkscreen.over_pad` | 79 |
| `silkscreen.width` | 44 |
| `copper.spacing` | 82 |
| `annular.ring` | 100 |
| Total | 983 |
| Wall time | 2.05 s including connectivity |

The 678 mask findings are consistent with the source's zero solder-mask expansion:
every opening is reported against the 0.05 mm profile minimum.

## 0.0.36 — Inspection and release CLI

OpenAir-Max ODB++ job, release build.

| Command | Result |
|---|---|
| `info --json` | 11 layers, 14 393 objects, 445 drills, 204 components, bounds 96.56…194.91 × −124.05…−51.02 mm |
| `debris` | 18 zero-length traces, 0 duplicate groups, 0 missing apertures |
| `accept` | HOLD: outline absent, 182 errors and 801 warnings, 1.9 s |
| `batch` | 1 of 2 synthetic boards passed; x2 fails board size as expected |
| Tests | 160 |

## 0.0.37 — Test points and version

OpenAir-Max ODB++ job, release build.

| Metric | Result |
|---|---:|
| Probe candidates | 111 at 1.00 mm or larger |
| Deduplication | one candidate per position, top layer wins |
| Nets | assigned from extracted connectivity; 110 of 111 carry a net |
| CSV | `x_mm,y_mm,diameter_mm,layer,net` |
| Tests | 162 |

## 0.0.38 — 3D export

OpenAir-Max, release build.

| Source | Mesh | Result |
|---|---:|---|
| ODB++ (no outline) | 8 vertices, 12 triangles | bounded-box fallback |
| Gerber directory (Edge_Cuts) | 1 446 vertices, 2 888 triangles | outline strokes unioned before extrusion |
| Formats | OBJ, STL | ASCII |
| Tests | 165 |

## 0.0.39 — Component round-trip and BOM

OpenAir-Max ODB++ job, release build.

| Path | Result |
|---|---:|
| ODB++ export → `parts` | 204 components, 655 pins |
| IPC-2581 export → `parts` | 204 components, 655 pins |
| BOM | 204 rows, LCSC column populated |
| Tests | 167 |

## 0.0.40 — Assembly checks and positions

OpenAir-Max ODB++ job, release build.

| Metric | Result |
|---|---:|
| Assembly findings | 0: references unique, values present, placements inside the outline |
| `positions` | 204 rows with side, X/Y, rotation, pins |
| Total DFM | 983 findings, unchanged |
| Tests | 171 |

## 0.0.41 — DFM waivers

OpenAir-Max ODB++ job, release build.

| Metric | Result |
|---|---:|
| Waiver | all `silkscreen.width` findings |
| Waived | 44 findings |
| Active findings | 939 of 983 |
| Matching | rule, optional layer, optional position within 0.01 mm |
| Tests | 173 |

## 0.0.42 — Pour clearance

OpenAir-Max Gerber directory (with pours), release build, net-aware DFM.

| Rule | Findings |
|---|---:|
| `mask.expansion` | 676 |
| `copper.spacing` | 83 |
| `silkscreen.width` | 66 |
| `annular.ring` | 44 |
| `silkscreen.over_pad` | 36 |
| Total | 905 |
| Wall time | 2.34 s |

The ODB++ job skips surfaces, so its totals stay at 983; the Gerber source models
pours and exercises the boundary-segment pass.

## 0.0.43 — Parser inspection CLI

OpenAir-Max Gerber directory, release build.

| Command | Result |
|---|---|
| `parse` | per-file objects, apertures, bounds, unknown macros |
| `native` | raw G/D/M/X counts and FNV-1a hash per file |
| `schema dfm/info/diff/job` | versioned JSON Schema printed |
| `export-fab/odb/ipc2581` | aliases over `export --format` |
| Tests | 176 |

## 0.0.44 — Remaining CLI commands

OpenAir-Max and the synthetic simple fixture, release build.

| Command | Result |
|---|---|
| `stencil` | 1 500 pads on 2 layers, min area 0.88, 15 below aspect |
| `check-nets` | 247 nets, 3 820 of 4 037 copper objects connected, 217 unconnected, 445 drills |
| `intersect` | simple board with itself: 7 compounds, 44.052 mm² |
| `subtract` | simple board with itself: 0 compounds |
| Aliases | `union`, `extract-netlist`, `compare-netlist` |
| Tests | 176 |

## 0.0.45 — 3D view and panel resizing

OpenAir-Max, release build.

| Metric | Result |
|---|---:|
| 3D preview | bounds envelope, 8 vertices, 12 triangles |
| Export mesh | hulled outline, 282 vertices, 560 triangles on OpenAir-Max |
| Camera | drag orbits, scroll zooms (0.2–8×) |
| Thickness | preview z ×6 so a 1.6 mm board reads as a solid |
| Panel widths | left 220–520 px, right 240–560 px, persisted |
| Tests | 176 |

## 0.0.46 — Pour-to-pour, mask web and hole spacing

OpenAir-Max Gerber directory, release build.

| Rule | Findings |
|---|---:|
| `mask.expansion` | 676 |
| `copper.spacing` | 83 |
| `silkscreen.width` | 66 |
| `annular.ring` | 44 |
| `silkscreen.over_pad` | 36 |
| `mask.web` | 15 |
| `drill.spacing` | 2 |
| Total | 922 |
| Wall time | 2.56 s |

Pour-to-pour added no findings on this board; the synthetic tests cover it and
same-net pours are skipped.

## 0.0.47 — Pin net editor

| Metric | Result |
|---|---:|
| Pin list | selectable, one row per pin |
| Edit | net text field and Clear |
| Geometry | unchanged; no rebuild on a net edit |
| Tests | 181 |

## 0.0.48 — Components in project archives

OpenAir-Max ODB++ job, release build.

| Metric | Result |
|---|---:|
| Sources synthesised | 11 Gerber/Excellon members from the package |
| Components in manifest | 204 with pins and nets |
| Python oracle | `load_project` reads 204 components |
| Tests | 182 |

## 0.0.49 — Panel containment and a stable grid

OpenAir-Max Gerber directory, release build.

| Fix | Result |
|---|---|
| Inspector and table | bodies scroll inside their rectangles; long content cannot cover the neighbour |
| Grid pitch | fixed 1 mm in world coordinates, independent of zoom |
| Snap | grid step defaults to 1 mm; crosshair guides at the snapped point |
| Zoom | unit test proves the world point under the cursor is unchanged by a 2× zoom |
| Tests | 183 |

## 0.0.50 — Scale and snap correctness

OpenAir-Max Gerber directory, release build.

| Fix | Result |
|---|---|
| Startup fit | runs on the first frame and again on a window resize; the board fills the free area at 100% after fullscreen |
| Camera scale | fitted in physical pixels; the zoom-under-cursor test keeps the world point fixed |
| Object snap | nearest vertex ranked by distance, pad beats a trace with a smaller box |
| Tests | 184 |

## 0.0.51 — Snap target priority

OpenAir-Max Gerber directory, release build.

| Fix | Result |
|---|---|
| Pick priority | a flash on a trace wins; smaller boxes only break ties within a kind |
| Object snap | follows the picked object, then its nearest vertex |
| Refit | first frame and every window resize; 100% after fullscreen |
| Tests | 185 |

## 0.0.52 — Cursor-anchored slider zoom and width discipline

OpenAir-Max, release build.

| Fix | Result |
|---|---|
| Wheel zoom | anchor is the raw pointer; the snapped cursor is a separate readout |
| Slider zoom | anchors at the last cursor position instead of the screen centre |
| Panels | scroll areas get `max_width` and layer names truncate; width cannot be pushed by content |
| Tests | 185 |

## 0.0.53 — Pinch zoom and board origin

OpenAir-Max, release build.

| Fix | Result |
|---|---|
| Pinch | `zoom_delta` handled, anchored at the pointer |
| Pan during zoom | suppressed; per-frame pointer delta instead of cumulative drag |
| Origin | settable from the cursor, resettable, persisted in `layout.json` |
| Grid / X-Y | drawn relative to the origin |
| Tests | 185 |

## 0.0.54 — Dependency graph cleanup

| Metric | Before | After |
|---|---:|---:|
| Crates | 18 | 16 |
| Internal edges | 76 | 39 |
| Unused internal dependencies | 28 | 0 |
| Tests | 185 | 185 |

`columnar` and `cli` were headers with no code and ten declared dependants.
Both are retired (ADR 0005); `cargo machete` now runs in CI.

## 0.0.55 — Camera controller

| Metric | Result |
|---|---:|
| Extracted | `CameraController`, `fit_camera` in `ui/src/camera.rs` |
| Tests | pan with DPI, slider zoom anchor, fit centring |
| Tests total | 188 |
| UI file | 5 509 lines (was 5 497; the controller lives in its own file) |

## 0.0.56 — UI modules

| File | Lines |
|---|---:|
| `ui/src/lib.rs` | 1 976 (was 5 509) |
| `ui/src/panels.rs` | 1 497 |
| `ui/src/windows.rs` | 854 |
| `ui/src/chrome.rs` | 642 |
| `ui/src/canvas.rs` | 548 |
| `ui/src/camera.rs` | 150 |

`Shell::ui` is 442 lines instead of 544; panel bodies, windows, chrome and
canvas now live apart. Behaviour unchanged: 188 tests, 58.7 fps on OpenAir-Max.

## 0.0.57 — CLI modules

| File | Lines |
|---|---:|
| `app/src/main.rs` | 192 (was 3 661) |
| `app/src/cli/convert.rs` | 1 148 |
| `app/src/cli/inspect.rs` | 870 |
| `app/src/cli/render.rs` | 631 |
| `app/src/cli/net.rs` | 361 |
| `app/src/cli/load.rs` | 304 |
| `app/src/cli/automation.rs` | 179 |

Dispatch and help stay in `main.rs`; `info` was re-run on the parity fixture as a
smoke test. 188 tests.

## 0.0.58 — DFM rule modules

| File | Lines |
|---|---:|
| `dfm/src/lib.rs` | 1 423 (was 2 435) |
| `dfm/src/rules/copper.rs` | 380 |
| `dfm/src/rules/drill.rs` | 245 |
| `dfm/src/rules/mask.rs` | 163 |
| `dfm/src/rules/silkscreen.rs` | 148 |
| `dfm/src/rules/assembly.rs` | 76 |
| `dfm/src/rules/board.rs` | 36 |

33 DFM tests still pass; the graph is unchanged.

## 0.0.59 — Apply theme styles only when the theme changes

| Metric | Result |
|---|---|
| Removed | `set_visuals` and `all_styles_mut` on every frame |
| Guard | `applied_theme: Option<Theme>` |
| Tests | 188 |

## 0.0.60 — IPC-2581 parser split

| File | Lines |
|---|---:|
| `ipc2581/src/lib.rs` | 622 (was 958) |
| `ipc2581/src/parser.rs` | 464 |
| `parser.rs` handlers | `start` 114, `empty` 132, `end` 127 |

The 339-line `parse` is now a short event loop over a `State`; the three XML
event handlers are separate. Six IPC tests pass.

## 0.0.61 — Grid snap helper

| Metric | Result |
|---|---:|
| Extracted | `snap_to_grid(world, origin, step)` |
| Test | non-zero origin snaps to the origin-relative grid |
| Tests | 189 |

## 0.0.62 — UI tests

| Metric | Before | After |
|---|---:|---:|
| Tests | 189 | 205 |
| UI tests | 9 | 26 |
| `egui_kittest` | absent | 0.36.2 (dev-dependency) |
| `ui/src/lib.rs` | 1 976 lines | 1 940 |
| `Shell::ui` | 442 lines | 401 |

`egui_kittest` needs no GPU: it runs egui headlessly and drives widgets through
AccessKit. The shell itself still cannot be built without a wgpu device, so the
tests cover the extracted widgets — mode chips, the CAM ribbon, the tool row and
the shortcut table — rather than a full window.

## 0.0.63 — Code-shape ratchet

| Metric | Value |
|---|---:|
| Files scanned | 72 |
| Functions scanned | 850 |
| Function limit | 120 lines |
| File limit | 1 000 lines |
| Nesting limit | 7 |
| Baselined offenders | 37 |
| Aggregate gate | `cargo xtask check` |

The baseline is the current debt, not a target: 5 files over 1 000 lines
(`ui/lib.rs` 1 940, `ui/panels.rs` 1 497, `dfm/lib.rs` 1 409, `app/cli/convert.rs`
1 148, `odbpp/lib.rs` 1 028) and 7 functions over 200 lines (`inspector_panel`
489, `ui` 400, `stackup_window` 276, `table_panel` 246, `edit` 229, `extract`
229, `status_panel` 229). None may grow; every fix must lower its entry.

## 0.0.64 — Instruction audit

| Metric | Value |
|---|---:|
| Literal UI strings found | 2 |
| Translation keys | 426 → 428 |
| Gates | `check-style`, `i18n-check` (keys + literals), `cargo deny`, hooks |
| Tests | 205 → 209 (literal scanner) |

The audit found two violations of a rule that existed as prose only:
`ui.label("V-score")` and `ui.label("D-code")`. `i18n-check` now scans the
render calls for literal words, and the pre-commit hook runs the whole gate set
so the next one fails on the commit instead of in a review.

`cargo deny` had never run: `deny.toml` did not parse (trailing commas after
`deny = []` and `skip = []`). With that fixed, two licences were genuinely
missing from the allow list (`Ubuntu-font-1.0` from `epaint_default_fonts`,
`bzip2-1.0.6` from `zip`), the internal path dependencies were treated as
wildcards, and four unmaintained advisories came from `winit` and `accesskit`
with no upgrade path in egui 0.36. All are now explicit, and the check is green:
`advisories ok, bans ok, licenses ok, sources ok`.

## 0.0.65 — Duplicate-version gate

| Metric | Value |
|---|---:|
| `cargo tree --duplicates` exit code | always 0 |
| Enforced family | 9 egui crates |
| Current duplicates in the family | 0 |
| Duplicates elsewhere | 8+ pairs, all transitive |
| Tests | 209 → 212 |

The CI step that claimed to keep the egui stack at one version ran a command
that always succeeds. It is now `cargo xtask check-dupes`, which parses the tree
and fails when any of `egui`, `eframe`, `epaint`, `ecolor`, `emath`,
`egui-wgpu`, `egui-winit`, `egui_extras` or `egui_kittest` appears twice.

Duplicates outside the family stay a `cargo deny` warning: `syn 2`/`3`,
`thiserror 1`/`2`, `calloop`, `smithay-client-toolkit` and friends arrive
through `winit` and `accesskit`, and a hard ban would block upgrades chosen by
upstream, not by us.

## 0.0.66 — Panel export and DFM reporting

| Metric | Before | After |
|---|---:|---:|
| Files written by `panel 2×2` | 33 | 123 |
| Layers after reading the panel back | 33 | 123 |
| Drills after reading the panel back | 451 | 1 804 |
| `panel 1×1` DFM findings | 3 792 (2 999 errors) | 922 (129 errors) |
| `panel 2×2` DFM findings | 15 168 | 3 688 |
| Tests | 212 | 217 |

`output_name` replaces a source extension only when the layer name ends with a
Gerber or Excellon one; `write_layers` errors on two layers mapping to one file
instead of overwriting. The DFM summary in `panel` now extracts nets, so a 1×1
panel reports exactly the source board's numbers.

## 0.0.67 — Pointer profiles

| Metric | Value |
|---|---:|
| Gesture resolver | `ui/src/input.rs`, pure, 5 tests |
| Profiles | mouse (wheel zoom, drag pan), touchpad (two-finger pan, pinch zoom) |
| Persistence | `Layout::input`, defaults to mouse for old files |
| Tests | 217 → 223 |
| UI tests | 26 → 32 |
| Frame, OpenAir-Max | 16.71 ms (59.8 fps) |

The canvas used to pan on any drag and zoom on any scroll, which is wrong on a
touchpad. `input::resolve` now returns a pan delta and a zoom factor for the
active profile; a pinch suppresses the drag that arrives beside it. The profile
is chosen in View → Profile, stored in `layout.json`, and the help window renders
the matching table.

## 0.0.68 — Gerber round trip

| Metric | Value |
|---|---:|
| Source objects (OpenAir-Max) | 34 699 + 445 drills |
| First export → read | 57 056 |
| Second export → read | 57 056 |
| Arc-carrying files in the source | 8 |
| Tests | 223 → 224 |

The gap is arcs: the model stores sampled points, so `Arc` is written as a
polyline and read back as one trace per segment. The second pass is a fixed
point, so there is no duplication or leak. Writing true arcs needs the centre,
radius and direction in the model and an ADR; a test now pins both behaviours.

## 0.0.69 — Worker snapshot

| Metric | Before | After |
|---|---:|---:|
| Snapshot for a job, 35 144 objects | 8.71 ms | 47 ns |
| Extrapolated at 1 M objects | ~250 ms | 47 ns |
| `tr()` per call | 0.49–0.69 µs | unchanged |
| `tr()` per frame (226 calls) | 0.11–0.16 ms | unchanged |
| Frame, OpenAir-Max | 16.709 ms | 16.637 ms |

`Shell.board` is a `SharedBoard` over an `Arc<Board>`: `DerefMut` calls
`Arc::make_mut`, so call sites still read `&mut self.board`, a job takes a
pointer, and the first edit after a job start copies once while analysis never
does. The palette moved to `ui/src/palette.rs` in the same change, which took
`lib.rs` from 1 888 to 1 796 lines. The translation cache was tried and removed: the hash lookup plus
the `String` clone cost more than Fluent formatting for messages this short.
Both numbers come from `measure_board_clone` in `app/src/cli/tests.rs` and
`measure_tr_throughput` in `i18n`, both `#[ignore]` and run by hand.

## 0.0.70 — Panelization tails

| Metric | Value |
|---|---:|
| New `PanelSpec` fields | 7, all defaulted |
| Panels with tabs, bites, vents, marks | `Tabs`, `MouseBites`, `Vents`, `BadBoards` layers |
| `panel 2x2 --rotation 90`, files written | 127 |
| Layers after reading it back | 127 |
| Drills after reading it back | 2 032 (1 804 + 224 bites + 4 vents) |
| Tests | 226 → 231 |

Rotation is limited to quarter turns: the model has no rotated apertures, so a
45-degree rectangle pad would be wrong; `PanelError::InvalidRotation` says so.

Found while testing: `Layer::bounds()` scanned the whole point pool, and
`replace_object` appends points without reclaiming the old ones, so bounds
covered every previous position of an edited object. It now unions the current
objects; a regression test moves a 10 mm trace to 2 mm and checks the bounds
follow.

The `panel` command moved to `cli/panel.rs` with its argument parsing split from
the report, which took `convert.rs` from 1 130 to 977 lines and removed three
baseline entries.

## 0.0.71 — Undo coverage

| Metric | Value |
|---|---:|
| Commit kinds | object patches, layers, library, panel |
| Commands now undoable | film, paste, panel, collect, new aperture, new footprint, apply item |
| Tests | 231 → 236 |
| `panels.rs` | 1 497 → 1 455 lines (duplicated actions replaced by shell methods) |

Undo for a panel stores the source board and the spec and rebuilds on redo, so
a panel is never held twice. Layer commits store only the layers a command
touched. The interface now calls one shell method per action, which removed
four copies of the same `panelize`/`paste`/`library` block from the panels.

## 0.0.72 — Property editing

| Metric | Value |
|---|---:|
| New commands | `set_layer_properties`, `set_object_aperture`, `set_object_polarity` |
| Validation | empty name, duplicate name, unknown D-code |
| Tests | 236 → 241 |
| Translation keys | 448 → 482 |
| `inspector_panel` | 465 → 446 lines |
| `edit.rs` | 812 lines (test modules split into `edit/`) |
| Frame, OpenAir-Max | 16.67 ms (60.0 fps) |

Layer properties are a `Commit::layer_meta` — name, kind and side only, so the
history does not copy geometry for a rename. Object properties reuse the object
snapshot. The pin editor moved to `properties.rs` as a free function, which is
what bought the inspector the room for the object section.

## 0.0.73 — Release package

| Metric | Value |
|---|---:|
| Command | `release <board> -o <dir|file.zip>` |
| Files on OpenAir-Max | 34 (30 layers, drill, 2 reports, BOM, manifest) |
| Package size, zipped | 746 KB |
| Gate | errors block; `--force` marks the manifest `forced` |
| Tests | 241 → 244 |

Export naming gained a fallback: when two layers would get the same tidy name
(`board.gtl` and `board.gm1` both want `board.gbr`), it keeps the whole name
instead of refusing, and only a real collision is an error. The release tests
found this: their synthetic board has exactly that shape.

## 0.0.74 — Report parity

| Metric | Value |
|---|---:|
| Reports compared | `info` for `simple` and `x2` |
| Facts | 6: title, layer/object/drill counts, bounds, per-layer objects |
| Tolerance | 0.001 mm on bounds |
| Tests | 244 → 247 |
| Parity | 2 fixtures, 3 files byte-identical, 2 reports matching |

Aligning the report exposed two conventions worth keeping: `info` now counts
drills separately from artwork (the oracle always did, and "30 layers" that
includes one drill file was misleading), and bounds include stroke and aperture
extents, so a pad is not invisible to the reported size.

## 0.0.75 — Edited geometry in the archive

| Metric | Before | After |
|---|---:|---:|
| Edited layers saved | 0 | all |
| Archive members, OpenAir-Max | 31 | 61 (30 sources + 30 `board/`) |
| Round-trip of a moved pad | lost | kept |
| Tests | 247 | 248 |

Found while writing the diff: `read` reparsed the sources and ignored the model,
so every Save dropped geometry edits. ADR 0006 adds an optional `board/` copy to
the version 6 archive, which the oracle ignores and older readers never see.

## 0.0.76 — Diff of components and connectivity

| Metric | Value |
|---|---:|
| Component identity | reference designator |
| Changed fields | value, footprint, side, position, rotation, pins |
| Connectivity | net and connected-object counts, pin nets |
| Tests | 248 → 253 |
| `diff` command | moved to `cli/diff.rs`, 132 lines split into parse, run, report |

## 0.0.77 — Library package

| Metric | Value |
|---|---:|
| Package format | `etcharion-library`, version 1 |
| OpenAir-Max export | 333 aperture items |
| Import | merge by id, one undo step, stored in the archive |
| Validation | foreign format, unknown version, duplicate id |
| Tests | 253 → 260 |

Found on the way: the project archive did not store the library at all, so an
import followed by a save would have lost it. It now lives in the manifest next
to the components.

## 0.0.78 — Shell tails

| Metric | Value |
|---|---:|
| Frame, OpenAir-Max (directory) | 16.69 ms median, 91 frames |
| Frame, OpenAir-Max (archive) | 16.62 ms median, 61 frames |
| Recent list | 10 paths, newest first, unique |
| Keyboard | `Ctrl+O` opens, `Ctrl+S` saves |
| `lib.rs` | 1766 → 1686 lines, palette actions moved out |
| `windows.rs` | 1 000 → 900, the file dialog moved to `files.rs` |
| Tests | 260 → 266 |

The dialog takes the path as text: there is no native picker, so the state is a
string, a dialog kind and the archive the board came from. Opening a board goes
through one hook, `OpenHook`, which the application fills with its loader — the
interface still does not know Gerber from ODB++.

One bug on the way: the palette listed `Ctrl+S` for Save while nothing bound it.
The binding exists now, and `Ctrl+O` sits next to it in the same table.

Correction after review: a save target is only a `.etcharion` file. A Gerber
directory, an ODB++ or IPC-2581 file, or a source archive is an input and never
becomes the save target; `Ctrl+S` on such a board opens Save as… rather than
writing a file next to the sources. The dialog forces the extension, so a typed
`out.zip` is written as `out.etcharion`. A first save is proposed beside the
source it was read from: a Gerber directory `openair-max` or an archive
`openair-max.tgz` both propose `openair-max.etcharion`. Four tests pin the
rules — extension case-insensitivity and the proposal included — and the count
went 262 → 266.

## 0.0.79 — DFM outcomes, part 1: limits and classification

| Metric | Before | After |
|---|---:|---:|
| Copper layers on OpenAir-Max | 2 (`.g1`/`.g2` were `other`) | 4 |
| `mask.expansion` findings | 676 | 1 (0.527 mm > 0.200) |
| worst `drill.hole_to_hole` gap | report not comparable | 0.2025 mm against 0.45 |
| Profile limits | one number each | layer-count variants resolved from the board |
| Tests | 266 | 268 |

The oracle reported exactly one mask expansion finding for OpenAir-Max, 0.527 mm
against a 0.200 mm maximum. This port reported 676: the profile stored the
recommended 0.05 mm expansion as a *minimum*, so every opening that matched its
pad was flagged. The rule is two-sided now, as the reference profile is.

Two other differences fell out of the same comparison. KiCad's `.g1`/`.g2` inner
copper was classified `other`, which made a four-layer board look like a
two-layer one and applied the wrong limits; and the profile carried one flat
limit per rule where the fabricator quotes two.

## 0.0.79 — DFM outcomes, part 2: rules and the corpus

Compared against the oracle on OpenAir-Max, after the limit fixes:

| Rule | Oracle | This port |
|---|---|---|
| `drill.annular_ring` | 22 rows, 17 at 0.100 mm and 5 at 0.000 | 22 rows, same split |
| `drill.hole_to_hole` | 12 pairs, 0.202 mm | 12 pairs, 0.202 mm |
| `mask.expansion` | 1 row, 0.527 mm against 0.200 | 1 row, 0.527 mm against 0.200 |
| `paste.stencil_wall` | 4 openings, 0.002309 mm | 4 openings, 0.002309 mm |
| `silkscreen.min_width` | 66 strokes, 0.080 mm | 66 strokes, 0.080 mm |
| `mask.bridging` | 4 pairs, 0.0154 mm | 5 pairs, 0.0154 mm |
| `mask.trace_clearance` | 45 features, 0.0005 mm | 99 features, 0.0005 mm |
| `silkscreen.pad_clearance` | 405 + 39 objects, 0.000 mm | 49 + 17 objects, 0.000 mm |
| `copper.spacing` | 11 pairs, 0.0005 mm | 17 pairs, 0.0059 mm |
| `interlayer.copper_clearance` | 602 + 63 + 33 pairs (info) | not implemented |
| summary | 24 errors, 7 warnings, 3 infos | 24 errors, 8 warnings, 0 infos |

The corpus gained a `report/dfm.json` per fixture and `cargo xtask legacy` now
compares it: `simple` and `x2` match, including `outline.missing`, which this
port did not have.

Open: the three-way differences left are geometric — the reference engine
matches copper to openings by true polygon area and distance, this port by boxes;
`silkscreen.pad_clearance` under-counts for the same reason, and
`interlayer.copper_clearance` is not written yet.

## 0.0.79 — DFM outcomes, part 3: exact geometry

| Metric | Before | After |
|---|---:|---:|
| `mask.trace_clearance` objects | 99 | 58 (oracle 45) |
| `silkscreen.pad_clearance` B / F | 49 / 17 | 399 / 39 (oracle 405 / 39) |
| `copper.spacing` pairs | 17 | 14 (oracle 11) |
| `mask.expansion`, `paste.stencil_wall`, `drill.*`, `silkscreen.min_width` | | unchanged, still exact |
| DFM on OpenAir-Max | 3.9 s | 5.9 s |
| Tests | 268 | 282 |

The bounding-box distance is a *lower* bound on the true distance, so a box rule
can only invent violations. That is what the counts showed: a diagonal trace has
a box the size of its bounding square, and every opening inside that square was
reported. `shape.rs` now measures edge to edge with the stroke width included,
and the box is only the R-tree key.

Two bugs fell out on the way: a pad was treated as "inside" a bent trace because
the trace's points were taken as a closed polygon, and the broad-phase window
did not allow for stroke width, so a trace exactly at the limit was skipped.
Both have tests. The first run of the exact model took 64 s because every
comparison rebuilt and re-sorted the other shape's boxes; caching them per object
and pruning by box brought it to 5.9 s.

Still apart: `copper.spacing` (11 pairs against 14, worst gap 0.0005 against
0.0059) — the remaining difference is connectivity, not geometry: this port's
net extraction merges more copper into one net, so more pairs are skipped.

## 0.0.80 — Conformance system, part 1: requirements as data

| Metric | Value |
|---|---:|
| Requirements | 30 (public 6, fabricator 17, own 7) |
| Checked against the source by a person | 9 |
| Covered by a conformance case | 0 |
| Profile fields with a citation | 23 of 23 numeric fields on JLCPCB, 4 on Rezonit |
| New gate | `cargo xtask standards` (in `cargo xtask check`) |

What the gate proves and what it does not. It proves that every limit a profile
uses names a requirement, that the requirement's value equals the profile's
number, and that no identifier is duplicated. It does not prove the number is
right: `source.checked` is `false` for every JLCPCB limit, because those values
came from a reference profile's YAML rather than from the capability sheet. The
matrix reports the difference between "cited" and "checked", so a reader can
see that 21 of 30 requirements are open or unchecked.

The decision and its constraints are in ADR 0007: the project cannot buy
IPC-2221B and must not reproduce it, so a requirement stores an identifier, a
limit and a link, never a clause.

### Cases

| Metric | Value |
|---|---:|
| Cases | 4 (`legacy-simple-info/dfm`, `legacy-x2-info/dfm`) |
| Requirements linked to a case | 0 |
| `cargo xtask conformance --local` | 4 of 4 match |

The four cases are the legacy corpus re-expressed as conformance cases: they
prove the runner works and give the format cases of the next step something to
replace. They are marked `provenance.origin = "legacy python corpus"`, so a
reader can see they are a regression, not a standard.

### The Ucamco corpus

The first external artifact is Ucamco's Gerber test set (55 KB, SHA-256 pinned,
downloaded into `target/conformance/`, never committed). Ten cases run against
it; two of them found real gaps:

| File | Objects | Unsupported commands | Verdict |
|---|---:|---:|---|
| `Two_square_boxes.gbr` | 8 | 0 | clean |
| `Polarities_and_Apertures.gbr` | 23 | 0 | clean |
| `SMD_prim_21.gbr` | 8 | 0 | clean |
| `A_drill_file.gbr` | 29 | 0 | clean |
| `sample_macro.gbr` | 53 | **6** | `%LM`/`%LR`/`%LS` layer transforms are ignored |
| `Nested_blocks.gbr` | 22 | **6** | `%AB` blocks are not instantiated |

The two gaps are recorded as `known_gap` in their cases: the case passes only
while the count stays at six, so a fix or a regression is visible instead of
silent. `gerber.aperture-macro` and `gerber.region-polarity` became the first
covered requirements.

### Review before the test machinery

A read-through of the conformance system before starting the test work found
places where the gate could pass for the wrong reason. All are fixed, not
waived:

| Problem | Fix |
|---|---|
| `schema info`/`schema dfm` did not list keys the reports emit (`drill_tools`, `count`, `bbox_mm`, …) | the schemas now carry every emitted key; `schema job` was removed because `build` has no `--json` |
| only three of the nine JSON reports had a schema | every report with `--json` has one now: `dfm`, `info`, `diff`, `debris`, `parts`, `testpoints`, `check-nets`, `boolean` and `stencil`; a unit test rejects a `required` key with no property |
| `verified_by` was only checked one way, so a case could be named as proof without naming the requirement back | `conformance --check` now checks the link from both ends, with a unit test for a silent case and a dangling case |
| `conformance --local` skipped a case whose input was missing and still exited 0 | a missing input is now a failure; `--allow-missing` is an explicit local opt-in |
| the expected report was parsed only at run time | `--check` parses it, so a typo fails before the binary runs |
| `conformance` walked `standards/` itself, a second parser of the same directory | it uses `standards::requirements()` |
| a `profile` link without `id`/`field` was silently read as "no link", and an open requirement could name a case | `standards` rejects both, with a test for each |

The remaining review notes are design, not defects, and stay open: `Case` is a
struct with fourteen optional fields instead of one variant per operation;
`conformance` borrows `project_info`/`project_dfm` from `legacy`, which is a
naming smell; and `mask.rs::best_match` ranks candidates by bounding-box area
and keeps the first eight, so a crowded opening can miss the pad it belongs to.

## 0.0.81 — Test machinery

### Fuzzing the parsers

Two `cargo-fuzz` targets, `gerber` and `excellon`, with the same property:
untrusted bytes return a `Result`, never a panic or a hang. The crate sits
outside the workspace because it needs nightly and a sanitizer.

The first campaign of 30 000 runs per target found two panics, both fixed before
the harness was committed (commit `cc2ea08`):

| Target | Input | Panic |
|---|---|---|
| `gerber` | `%FSLAX85Y46500000*%` | `10i128.pow(6_500_000)`: attempt to exponentiate with overflow |
| `excellon` | `Y..X..` on one line | byte range starts at 33 but ends at 29 |

After the fixes, 40 000 runs per target complete without a new finding. The
committed seeds are four small files from `conformance/cases/`; new corpus
entries go under `target/`, so a run leaves the tree clean.

### Property tests

Three generated checks, 112 cases in total at the default settings:

| Crate | Property |
|---|---|
| `gerber` | 48 random layers: write → parse keeps the object kinds, and a second write is byte-identical |
| `excellon` | 32 random drill files: hits, slots and used tools survive write → parse |
| `geom` | 32 random pairs of squares: each boolean is deterministic and its area obeys union/intersect/subtract bounds |

The Excellon property found one wrong expectation immediately (a tool declared
in the layer but never used is not counted by the parser, which reports used
tools); the test now derives the expected count from the objects.

### Performance and allocation

Criterion medians, release build, 3 s measurement, 10 samples:

| Benchmark | Median |
|---|---:|
| `gerber/parse/20k-flashes` | 4.92 ms |
| `gerber/write/20k-flashes` | 7.42 ms |
| `gerber-corpus/parse/29 files` | 41.1 ms |
| `excellon/parse/20k-hits` | 5.02 ms |
| `excellon/write/20k-hits` | 14.96 ms |
| `dfm/run/4k-pads` | 84.3 ms |

The whole application on OpenAir-Max: `info` 56 ms, `dfm` 639 ms (median of
three release runs). Both are inside the budgets in `docs/benchmarks.md`.

`dhat` in testing mode, 2 000 objects: Gerber parse allocates 43 blocks /
361 833 bytes, Excellon 33 blocks / 360 833 bytes. The tests pin 200 blocks and
1 MB — about twice the measurement, so a clone per object fails the build.

### Snapshots

Three widget snapshots, 1–6 KB each, committed as baselines:

| Snapshot | What it pins |
|---|---|
| `mode_chips_dark` | six mode chips, the selected one, dark palette |
| `stage_buttons_dark` | five stages with state counters, the active one |
| `finding_row_dark` | severity chip, rule, count, measured and limit values |

They live behind the opt-in `snapshots` feature (`egui_kittest/snapshot` and
`egui_kittest/wgpu`), so the default `cargo test --workspace` still needs no
GPU. A separate CI job installs `mesa-vulkan-drivers` (lavapipe) and runs
`cargo test -p etcharion-ui --features snapshots snapshot`.

The baselines were generated on the development machine (NVIDIA 940M, because
egui_kittest falls back to a discrete adapter when no CPU device is present).
The comparison threshold is the crate default (0.6 weighted YIQ, zero failed
pixels), chosen by egui_kittest to hold across wgpu backends; the first CI run
is the check that lavapipe agrees. If it does not, the fix is to regenerate the
baselines on lavapipe, not to raise the tolerance.

`UPDATE_SNAPSHOTS=1` updates failing images, `UPDATE_SNAPSHOTS=force` all of them; `.new.png`,
`.diff.png` and `.old.png` are ignored.

## 0.0.82 — 3D preview

The preview was an untextured envelope: a box shaded by triangle index, so the
"top" colour did not follow the face. It now draws the board the way a CAM
review expects.

| Change | Detail |
|---|---|
| Silhouette | `board_mesh` (hulled Edge_Cuts) instead of the bounding box |
| Copper | top and bottom copper from a `Scene`, cached next to the board and dropped by `DerefMut` on the first edit |
| Colour | `layer_colour`: top red, bottom blue, matching 2D |
| Shading | face normal and a fixed light; top, bottom and sides get different greens |
| Thickness | stackup total, stretched by `clamp(min(w,h)·0.05 / t, 1, 8)` and labelled |
| Snapshots | `scene3d_dark.png` (top copper, flash and trace) and `scene3d_bottom_dark.png` (bottom region), 25–26 KB each |

The cache is the reason this is usable on a real board: rebuilding the scene
every frame would cost more than the 2D view it replaces. It is invalidated by
the same copy-on-write that starts an undo snapshot, so a stale preview cannot
outlive an edit.

Still a CPU painter, not a wgpu pass, and still outer copper only. Inner layers
would be hidden inside the solid; components, mask and silkscreen are not drawn.
The OBJ/STL export remains geometry-only.

### Tests

Two unit tests (outer copper only, thickness stretch) and two snapshots, one per
side. Default `cargo test --workspace` runs 309; the five snapshots take it to
314 under `--features snapshots`.

## 0.0.83 — Gerber display

Opening `rpi-uhat` made four gaps visible at once: layers with objects looked
empty, the grid showed through the board, clicking a pad selected the mask
opening, and fab/courtyard lines painted over every pad.

| Symptom | Cause | Fix |
|---|---|---|
| `User_Drawings` 389 objects missing, dim dots the only clue | `default_visibility` hid `Mechanical` and `Other` | every layer is visible by default |
| grid through the board | first tried a substrate fill; the dark fill read as a black rectangle over the grid | reverted: the grid stays visible, the board is not painted over |
| pad click selected `F_Mask` | pick ranked object kind only, so mask and copper tied and iteration order decided | layer rank first: copper, drill, outline, silk, mask, paste, documentation |
| white fab rings on pads | layers drawn in file order, so `F_Fab` landed on `F_Cu` | draw order by kind: documentation, mask, paste, copper, silk, drill, outline |
| traces and small flashes disappeared when zooming out | shader LOD dropped strokes narrower than 0.9 px and flashes smaller than it | LOD removed: geometry always draws; only D-code labels are zoom-gated |

The 3D copper cache hangs off `SharedBoard` and is dropped by the copy-on-write
that starts an undo snapshot.

Tests: three (default visibility, draw order, copper over mask). Default
`cargo test --workspace` runs 312; the snapshots take it to 317.

## 0.0.84 — Pointer control

The mouse profile zoomed on the wheel and panned on any drag; the Select tool had
no rubber band, the right button did nothing, and the snap marker appeared only
while snapping was on.

| Input | Action |
|---|---|
| Wheel | pan vertically (down scrolls the view down) |
| Shift + wheel | pan horizontally |
| Ctrl + wheel | zoom at the cursor |
| Two-finger scroll | pan (Touchpad profile, FreeCAD style) |
| Pinch | zoom |
| Right click | select one object |
| Left drag | box-select every visible object whose bounds intersect the box |
| Middle drag / Space + drag | pan |

The crosshair is drawn at the cursor at all times, not only with snapping on,
and it is larger: radius 7, arms to 14 points, a centre dot. It sits on the
snapped world point when object or grid snapping is active and on the raw cursor
otherwise. A box selection keeps the first hit as the primary selection — the
inspector and the property editors use it — and draws every hit's outline.

Four input tests: wheel pan and its direction, Shift axis swap, Ctrl zoom, and
the old touchpad pan/pinch pair. Default tests are 314.

Not done: the multiple selection is visual and does not yet drive edits; origins
are the next tool and are not part of this stage.

## 0.0.85 — Origins

The source files settled the question. The CAM350 export
`st500-commnew_panel2x2` has no `%TF`, no origin attribute and no job sidecar;
its coordinates are symmetric around zero (`[-273.406, -345.389]` …
`[273.405, 345.389]`), so the space origin is the coordinate zero in the panel
centre. The Altium export `board-A` behaves the same way: its origin is
`(0, 0)` and the board sits at `79.85…175.85` by `36.95…113.05`, far from it.
KiCad is no different: the board origin lives in `.kicad_pcb`, not in Gerber.

The app had one `origin_mm` used as both grid and coordinate reference, and it
was never drawn.

| Piece | Result |
|---|---|
| Model | `Origins { space, grid, film_box, panel_array }`; grid, film box and array follow space until set |
| Snap | grid snapping counts from `grid()`, status coordinates subtract `space()` |
| Markers | space crosshair, grid diamond, film box and panel array squares with labels |
| Toolbar | `Origins` menu: Space, Grid, Film box, Panel array, Datum, Reset |
| Datum | window takes the cursor point and target X/Y, then moves space |
| Archive | `board.origins` in `manifest.json`; older archives default to zero |

A geometry edit is not rebuilt for an origin change: nothing in the GPU buffers
depends on it. The markers are drawn over the board, so they stay visible.

One registration bug sat underneath: the grid was painted against the whole
window rect while the board callback used the canvas rect, so their centres
differed. Panning kept the offset; zooming anchored at different points and the
grid visibly slid against the board and the origin. The grid is now painted
inside the canvas, against the same rect as the board.

Formats: Gerber has no field to read. Our export will store the origins as X2
user attributes when that path is implemented; ODB++ and IPC-2581 need a sample
from the source system before the field names are chosen. Until then the archive
is the only persistent store.

Tests: `grid_follows_space_until_it_is_set` and `origins_survive_the_archive`.
Default 316, 321 with snapshots.

## 0.0.86 — Zoom anchor

Zoom always anchored at the cursor, which is conventional but makes the origin
travel across the screen whenever the cursor is somewhere else. The anchor is a
setting now:

| Anchor | Behaviour |
|---|---|
| Cursor (default) | the world point under the pointer stays under it; the origin moves as the board scales |
| Space origin | the origin stays under the same screen point while the board scales around it |
| View centre | the canvas centre stays put |

The setting lives in View → Zoom anchor and is stored in the layout. Cursor is
the default: the point under the pointer stays put, so a zoom does not throw the
view away from where the user was working. Space origin is one click away when
the origin must stay registered.

No new test: the three anchors are the same `zoom_at` call with a different
point, and the camera maths is already covered by `CameraController` tests.
Default tests 316.

## 0.0.87 — One view transform

The remaining vertical mismatch had a structural cause: the grid and the origin
markers recomputed `centre + delta * scale` in place, and the fit shifted the
camera centre by the difference between the stage and the window so the board
would not hide under the panels. The board callback used the shifted camera; the
markers used the same numbers, but every extra copy of the formula was a place
for a sign or an offset to diverge.

`view::View` is now the single transform: `screen(world)`, `world(screen)`,
`pixels(world)`, and the camera passed to wgpu. The grid, the origin markers,
the cursor, snapping and the zoom anchor use it; nothing recomputes the formula.
`fit` no longer shifts the camera centre: it scales to the stage and keeps the
centre at the board centre, so the board and the origin share one screen point.

Tests: screen/world inversion, a 100-point vertical pan moving content by
exactly 100 points, and pixels equalling points times `pixels_per_point`.
Default tests 318.

## 0.0.88 — Grid and origins inside the board pass

The grid and the origin marker were egui shapes; the board was a wgpu callback.
During a fast pan the two layers could be a frame apart, which reads as the board
sliding under the marker. The same symptom appeared in the iced spike, where the
board is a shader widget and the markers a canvas — evidence that the split, not
the toolkit, was the cause.

`BoardGpu::set_grid` builds the grid, the origin cross and its ring as
`SegmentInstance` lines from the same camera and draws them **before** the layer
ranges in the same render pass. `BoardPaint` carries the grid/space origins;
the egui `paint_grid` and `paint_origins` are gone. Everything that belongs to
the Gerber — board, grid, origins — now shares one wgpu pass; only menus and
panels remain egui.

The cursor crosshair stays an interface element.

## 0.0.89 — Object snapping, cycling and the object inspector

`PickIndex::nearest_snap` replaces the old search, which first had to hit an
object and then looked only at its vertices. It now weighs every vertex and
every edge of every object within ten screen points, so a trace axis or a region
boundary is a snap target, not only an endpoint. Distance decides; a vertex wins
a tie over an edge, and a pad wins over a trace at the same distance. `Snap`
carries the owning hit, the world point and `SnapKind`.

The cursor marker shows the kind: a square for a vertex, a diamond for an edge;
grid snapping keeps the plain crosshair. The status bar names the target
(`D53 · vertex`) and the inspector explains it on hover. Object snapping is on by
default.

`PickIndex::pick_all` and `rank` share the layer/object ordering with `pick`, so
a box selection promotes a copper pad instead of whichever layer the files
sorted first. Tab and Shift+Tab cycle overlapping objects under the cursor;
Escape closes floating windows first, then clears the selection. A click picks
with the raw pointer: snapping the click to the 1 mm grid could move it off a
small pad.

The CAM inspector adds side, aperture shape and size, stroke width, polarity,
region point and hole counts, the X2 `.N` net and the object index. A rubber-band
selection adds a header with the count, a list that promotes one hit and a clear
button.

## 0.0.90 — Cursor in the board pass, exact flash boxes, any grid step

The crosshair and its snap glyph were egui shapes painted over the wgpu callback.
They are `BoardGpu::set_cursor` segments now, drawn after the layers and the
selection overlay in the same render pass, so the marker cannot lag the copper
under it. A vertex shows a square, an edge a diamond, a grid snap a small cross.

`point_in_polygon` clamped a negative edge slope to `f64::MIN_POSITIVE`, so every
ring lost hits along the half where edges descend: a click near the upper edge of
a pad or a pour could miss it. The ray cast divides by the real slope now; region
picking uses the same fix.

Flash bounds were built from a half extent, which assumes the aperture is centred
on the flash origin. An outline or a macro is placed where its points are, so the
selection frame — and the pick index envelope — could sit half a pad away.
`Layer::flash_bounds` returns the real, possibly asymmetric box; rectangles and
circles keep the fast symmetric path.

The grid uses the snap step instead of a fixed 1–2–5 ladder. A step too dense to
draw skips lines in 1–2–5–10–… multiples, so the drawn lines stay on the
requested lattice; the input accepts 0.0001 to 99999.9999 mm. The step and the
coordinates are shown with four decimals.

`model/board.rs` reached the file limit, so the aperture outline and bounds
arithmetic moved to `model/aperture.rs`; grid and cursor geometry moved to
`render/grid.rs`, and the pick tests to `render/pick/tests.rs`.

## 0.0.91 — The board pass no longer mirrors Y

The three shaders negated world y before clip space. NDC y points up, like the
model, so the board, grid, origins, selection overlay and the new cursor were
drawn upside down. Grid and origin markers are symmetric, so nothing looked
wrong; a click picked the object at the true world point, and that object's
overlay then appeared at the mirror of the cursor across the canvas centre. The
crosshair moving into the same pass inherited the mirror and stopped being under
the pointer — which is what made the defect visible at last.

The shaders now scale the world offset by the camera without negating y, the
same mapping as `Camera::screen_to_world` and `View`. A test walks a world point
through the shader formula and back through `screen_to_world`, and checks that a
point above the camera centre lands above the screen centre.

## 0.0.92 — Overlay without the UI lock, bounded selections

A rubber band over the 21-layer sample selected all 44 028 objects. The
inspector then laid out 44 028 rows in a scroll area and the overlay uploaded
176 112 segments, which dropped the window to 4 FPS; the crash report was a
debug-build `RwLock` timeout on the renderer, taken from the UI thread.

The overlay no longer touches the renderer from the UI thread at all: `Shell`
keeps the line list and a generation, the callback carries both, and `prepare`
uploads the list when the generation changes. The only remaining renderer lock
in the shell is the one that swaps `BoardGpu` after an edit.

Selections above 2 000 objects draw one frame around the whole set instead of
2 000 separate frames. The inspector list is capped at 500 rows, virtualised,
and reports the remainder as `+N`. A full-board selection now runs at 37 FPS
instead of 4 and survives the frame without a lock timeout.

Default tests 332.

## 0.0.93 — V-Sync is a setting

The GUI asked for `AutoVsync` when it created the window, and only `--no-vsync`
could change that, for one run. `Layout` now stores `vsync` (default on, so
existing layouts behave as before), the View menu toggles it, and `ui::run`
combines the saved value with the command-line flag.

The present mode belongs to the surface configuration, which eframe builds when
the window is created and re-applies on resize. A runtime toggle would be
silently reverted by the next resize, so the setting is applied on the next
start; the menu tooltip says so.

Tests: a layout written before the key existed still loads with vsync on.
Default tests 333; locale keys 590.

## 0.0.94 — The grid and cursor buffers are cached

`set_grid` and `set_cursor` rebuilt and uploaded their buffers on every frame,
even when neither the camera nor the pointer had moved. On the 21-layer `video`
sample that held the window at 38 FPS with V-Sync on and 26 with it off; the
difference looked like a present-mode problem, but both runs were paying the
same per-frame churn.

Both calls now keep a key: camera, viewport and grid spec for the grid, camera,
viewport and cursor mark for the pointer. An unchanged key skips the upload; a
pan, zoom, resize, origin or step change rebuilds the grid, and the cursor
rebuilds when it moves or changes snap kind. The sample holds 60 FPS with V-Sync
on and off.

`AutoNoVsync` still selects `Immediate`, but the Wayland compositor paces
presentation at the monitor rate, so disabling V-Sync adds no frames here.

## 0.0.95 — Click through the stack

Picking returned the best object and stopped there, so a top-copper pad hid the
inner and bottom pads at the same point. A click now walks the stack: the first
click on a spot selects the best hit, a second click on the same spot (within
four pixels, same camera) selects the next one and wraps. `Tab` and `Shift+Tab`
share the same state, and the status bar shows `2/3` while the pointer is still
on the stack. Box selection and clearing reset it.

The pick order gained a layer side between the layer kind and the object kind:
top copper, inner, bottom, unknown. A pad still beats a trace, and the smaller
area still wins inside one rank. An identical pad on the top now wins over the
inner one regardless of area, which is what "click the pad I see" means on a
multilayer board.

Tests: top layer wins an identical inner pad, click order, same-spot detection,
wrap-around. Default tests 338; locale keys 592.

## 0.0.96 — The selection frame is 1.5 pixels

The overlay stroke lived in world space: `half_width = 0.04 mm`. At 150 px/mm a
selection frame was twelve pixels wide and covered the pad; at fit zoom it was
sub-pixel and disappeared. `set_overlay` takes the camera scale now and derives
the half-width from `OVERLAY_PX = 1.5`, so the frame is the same on screen at
every zoom. The buffer is rebuilt when the zoom changes, not only when the
selection does; panning leaves it alone. Measurement lines share the stroke.

Test: the half-width times the zoom is 1.5 px across five decades of scale.
Default tests 339.

## 0.0.97 — Preferences window

Settings were spread between the View menu, the top-bar theme button and the
left panel. `Edit → Preferences…` (`Ctrl+,`) opens one window with Appearance
(theme, density including Compact, toolbar width), View (camera HUD, D-code
labels, zoom anchor, selection frame), Input (mouse or touchpad) and Performance
(V-Sync with its restart note). Everything writes into `Layout`, which is saved
when it differs from the last copy; there is no Apply button.

The selection stroke moved into the same place: `Layout.selection_px` (default
1.5, slider 0.5–4.0) is passed through the paint callback, and the overlay buffer
rebuilds when either the zoom or the width changes.

The About window moved to `windows.rs` as part of the same edit; `lib.rs` is
still under its file ratchet.

Tests: missing `selection_px` loads as 1.5; `Ctrl+,` opens Preferences.
Default tests 341; locale keys 624.

## 0.0.98 — D-code labels in the board pass

The labels were egui text painted over the wgpu callback, so a pan could move the
copper one frame before its D-codes. They are stroke segments now
(`render/labels.rs`): a 4x6 font for `D` and the digits, nine points tall at any
zoom, with a dark halo so a red label stays readable on a red pad. The UI collects
up to 2 000 anchors in view each frame; the callback fingerprints them with the
zoom and display scale and rebuilds the buffer only when the fingerprint
changes. Labels draw after the layers, under the selection frame and cursor.

Tests: a label is `D` plus its digits, the height is nine points across three
decades of zoom, and the key follows the set and the scale.
Default tests 344; locale keys 624.

## 0.0.99 — File menu, `.etchio` projects and a maximised window

The File menu was Open/Recent/Save/Save As/Quit. It now starts with New
project, carries the shortcuts in the labels, and ends with Import (which opens
the same loader), Export and Print. Export and Print are visible but disabled
until their dialogs exist, so the menu says where they will be instead of
silently missing them.

Projects use `.etchio`; the old `.etcharion` extension is not read or written.
A first Save proposes
`~/Documents/Etcharion/Projects/<name>/<name>.etchio`, creates the folder and
remembers the path at the top of Recent; Recent is capped at five and reordered
on every save, which is the "last saved" order the specification asks for.

The window opens maximised, so it fills the screen on niri and keeps the native
decorations on Windows and macOS.

Tests: recent cap, project path, save name. Default tests 344; locale keys 636.

## 0.0.100 — Centred dialogs and a working import browser

Every modal window is anchored to the centre of the content rect: the file
dialog, Preferences, About, Help, Workspaces, aperture and footprint editors,
the datum dialog, Stackup, DFM and Tables. They used to open wherever egui
remembered them, which on a maximised window could be off screen or under a
panel.

Import is no longer the Open dialog with another name. It has its own title,
starts in the home directory (or the folder of the path field), and shows a
small browser: folders first, then files; a click on a folder enters it, a click
on a file chooses it. The hint lists the accepted formats. The same browser is
available to Open; the Recent list stays for projects.

Default tests 344; locale keys 640.

## 0.0.101 — Import chooses the format before the sources

The import dialog has the shape of the reference CAM tool: a type column on the
left (Automatic, Gerber X2, ODB++, IPC-2581, PADS ASCII, NC Drill, NC Mill, DXF)
and a file or folder browser on the right. Automatic, Gerber, ODB++, IPC-2581
and NC Drill import now; PADS, NC Mill and DXF are marked as queued and the
Import button is disabled for them. There is no separate native picker: the
analog window keeps the format and the source in one place and needs no extra
dependency. Folders are scanned as a set, which is the multi-file path.

Default tests 344; locale keys 666.

## 0.0.102 — Panels own the wheel under the pointer

The canvas read `smooth_scroll_delta` and `zoom_delta` from the context, so a
scroll in the layer list or in any dialog also panned the board underneath.
Both are now taken only when `response.hovered()` holds, which egui computes
from the top layer under the pointer; the same gate stops the crosshair and the
snap search from following the pointer across a panel. Panning that started on
the canvas still works while the drag is held.

Default tests 344.

## 0.0.103 — Multi-select import and the module split

Import can take several files or a folder. Ctrl-click toggles files in the
browser; a plain click selects one; "Use this folder" selects the current
directory; "Use path" and the Import button take the typed path. The application
loader gained `load_many`: layers are appended in the chosen order, duplicate
names get a numeric suffix, components and library items are concatenated, and
the first non-empty stackup wins. Two import tests pin the merge and the rename.

Composition: `files.rs` had grown into three screens. The directory browser is
`browser.rs` now, the format list, selection and dialog are `import.rs`, and
`files.rs` keeps opening, saving and the project path — 392 lines, down from 598.
New code stays inside the 1 000-line file and 120-line function limits; no
baseline entry was added.

Default tests 346; locale keys 672.

## 0.0.104 — One window per module

`windows.rs` was 980 lines and edited for every dialog. It is `windows.rs` plus
ten files now: palette, about, help, workspaces, aperture editor, footprint
editor, datum, stackup, DFM and tables. The stackup window was 276 lines with a
nesting depth of 8; it is a skeleton over header, rows, actions, issues and
preview, each inside the limits. Tables lost its nested body the same way. The
split removed four baselined offenders outright instead of moving them.

The directory browser's `..` button is `↑ Up` with a "Parent folder" tooltip.

Default tests 346; locale keys 676.

## 0.0.105 — Nerd Font fallback

egui ships Ubuntu and Hack, which have no glyphs in the Nerd Font private-use
area, so `↑` rendered as nothing. `fonts::install` loads Symbols Nerd Font from
the system as the last fallback for both the proportional and the monospace
family; if no Nerd Font is installed the interface falls back to words. The
browser's Up button uses `nf-fa-arrow_up` (U+F062).

Default tests 346.

## 0.0.106 — Panels split per surface

`panels.rs` was 1277 lines. It is eleven lines of module declarations now:
`panels/layers.rs`, `modes.rs`, `inspector.rs`, `tables.rs` and `status.rs`.

The three long bodies were split by mode, not just moved: `inspector_panel` is a
40-line dispatcher over component, library, stencil, panel, finding and CAM
bodies; `table_panel` is 39 lines over three tab helpers; `status_panel` is 12
lines over DFM, snap, zoom, units, origin and footer rows. The hero's badge row
became a helper, which also removed its depth violation.

Baseline offenders fell from 23 to 18; nothing new was added to the baseline.

Default tests 346.

## 0.0.107 — Shell state out of `lib.rs`

`lib.rs` held the types, `new`, every post-construction mutation and the frame
loop. The mutations now live in `shell.rs`: rebuilds, history edits, jobs, the
panel-height arithmetic and the chrome frames. `lib.rs` is 938 lines for the
first time, and its file entry left the baseline.

`new` and `ui` are still baselined. The next step is the frame loop: split `ui`
into stage, left/right stacks, windows and frame start/end, then the file holds
only the types and the two entry points.

Baseline offenders 17; default tests 346.

## 0.0.108 — The frame loop split

`ui` was 324 lines inside `lib.rs`. The trait implementation moved to
`shell_update.rs` and became nine pieces: frame start (timing, theme, jobs,
dropped files, shortcuts), stage geometry, splitters, top bar, toolbar, left
stack, right stack, windows and frame end (layout save, `--frames`, repaint).
`ui` itself is the twenty-line skeleton that calls them.

`lib.rs` is 599 lines now — types, `new` and `run`. Baseline offenders 16;
default tests 346.

## 0.0.109 — Chrome split

`chrome.rs` was 962 lines: pointer readout, menus, top bar, ribbon and a block of
editing actions. It is ten lines of module declarations now, with
`chrome/top_bar.rs`, `menus.rs`, `toolbar.rs`, `status.rs` and `actions.rs`.
Rendering and commands are separate: a menu decides what to run, the ribbon is
a table of tools, and the actions own the edits.

`lib.rs` remains at 599 lines; `new` is the last function over the limit.

Default tests 346.

## 0.0.110 — Edit menu and the move/copy tools

The Edit menu carries the full set now: Undo, Redo (`Ctrl+U`), Find (`Ctrl+F`,
focuses the filter field; disabled in DFM), Move (`M`), Copy (`C`), Rotate
(`Ctrl+R` / `Shift+Ctrl+R`), Mirror (`Ctrl+T` / `Shift+Ctrl+T`), Delete,
Origins and Preferences.

Move is a drag tool: pressing `M` arms it, the selection frame follows the
pointer while the button is held, and the board is edited once on release, so
undo is a single step. Copy duplicates the selection in place and selects the
copy, ready to drag; `etcharion_ops::duplicate` records the new object in the
undo stack, and a test pins append/undo/redo.

Default tests 348; locale keys 690.

## 0.0.111 — Rebuilt boards install from the paint callback

Edit commands and the move tool call `rebuild`. That used to take the renderer
write lock from the UI thread, which is the lock eframe is holding while the
frame is painted; the debug-build lock timeout fired after ten seconds. A
rebuilt `BoardGpu` now travels in `BoardPaint` and is inserted by `prepare` into
the callback resources, so no UI path takes the renderer lock. Copying an object
during a frame and leaving the window open no longer trips the timeout.

Default tests 348.

## 0.0.112 — The drag deadlock was a nested context lock

The first real drag took the egui context lock twice. `canvas` asked
`response.dragged_by` inside an `ctx.input` closure, and `dragged_by` itself
calls `ctx.input`; `Context::input` takes the context write lock, so the second
call waited for the first and egui's debug timeout fired after ten seconds. The
programmatic `select_area` tests never went through `dragged_by`, which is why
the box selection only crashed under a real mouse.

The two drag states are read before entering `ctx.input` now. Redo, copy, move
and box selection all go through the same panning expression, so this was the
common failure after any Edit command that left a drag next.

Default tests 348.

## 0.0.113 — Move shares the left button with box selection

Move used to need a selection before it armed, so choosing it from the Edit
menu did nothing visible and the next drag silently selected instead. It now
arms on the command alone and shows `status-move` in the status bar plus the
move cursor over the canvas.

The left button is split by what is under the press: on geometry the drag moves
the selection (picking it first when nothing was selected), on empty space it
draws the rubber band and the tool stays armed for the drag that follows. The
preview frame and the status offsets follow the pointer, and the board is
edited once on release; a finished drop leaves the tool, like the one-shot
`MOVE` command of a CAD package. `select_drag` is gated on "no move in flight"
rather than on the tool, which was the bug: the two gestures could not coexist.

Default tests 348; locale keys 694.

## 0.0.114 — Commands run before the selection, on the whole selection

The Edit commands and the move tool now follow the same order as the rest of
the editor: pick the command or the tool, then pick or box the objects, then
act. Move stays armed until Escape or another tool instead of ending after one
drop, so the same tool can move several things in a row.

A drag with Move armed starts on the selection — the frames follow the pointer
— and starts anywhere else as a rubber band, so both gestures live on the left
button without a mode switch. The cursor is `Move` over the selection only,
which is the hint that there a drag moves and elsewhere it selects.

Every command now applies to the whole selection, across layers:
`translate_many`, `rotate_many`, `mirror_many` and `delete_many` record one
commit, so a mixed-layer rubber band is one undo step. The pivot is the centre
of the union bounds rather than the primary object's centre.

Default tests 350; locale keys 696.

## 0.0.115 — A command chosen without a selection waits for one

Rotate, Mirror, Copy and Delete are commands, so they run the instant they are
chosen. With nothing selected that instant was the problem: the command returned
early and the rubber band that followed did nothing. Each of them now arms
`Pending` instead, the status bar names it, and `pick_at` / `select_area` fire it
as soon as the click or the box produces a selection. A command chosen with a
selection already in place still runs immediately, which keeps the fast path.

The pending command survives clicks on empty space, is cancelled by Escape,
another tool, or arming Move, and never coexists with the move tool.

Default tests 350; locale keys 698.

## 0.0.117 — The status block stays, the layer list scrolls

0.0.116 turned the status readouts into a bottom strip; the strip is reverted and
the status block is back at the bottom of the left stack, where the panels that
are still to come expect it. The real defect was the layer list drawing past its
panel: the scroll area had no maximum height, so the rows ran over the status
block instead of scrolling.

Both panels now declare their rect and clip to it, the layer list scrolls within
the height left after the header and the filter, and the status block scrolls
too, so neither can paint over the other at any window size.

Default tests 350; locale keys 700.

## 0.0.118 — The status block gets the height, the layer list gives it up

The left stack now splits 300 px for the status block and the rest for the layer
list, which scrolls; the list lost its 170 px floor and the status block lost
two rows. Removed: the DFM hint line and the engine footer with the frame time
and the adapter, both of which belong in a diagnostics view rather than in the
strip the user works in. Kept and now fitting: the pointer coordinates, the
armed command or move offset, snapping, zoom, units and the space origin.

Default tests 350; locale keys 700.

## 0.0.119 — Rotate and mirror turn around the space origin

The transform commands used the centre of the selection as their pivot, so a
group that was rotated on one side of the board ended up somewhere else
entirely, and two groups rotated one after another never agreed. The pivot is
the space origin now, the point `Origins -> Space origin` sets and the status
block shows: a group keeps its place relative to the board datum, and the same
command on the same group always lands on the same geometry.

The selection-centre helper is gone; nothing else used it. The Help entries name
the origin as well.

Default tests 350; locale keys 698.

## 0.0.120 — The shortcut reference is generated from the bindings

`Shift+F1` opens a window of its own with every key, grouped by File, View,
Tools, Edit and Windows. The rows are `shortcuts::BINDINGS`, the table the
resolver is tested against, so the reference cannot describe keys that no longer
work: a test presses every key spec in the table and fails if a row produces the
wrong binding or more than one.

That test found two real defects on its first run. `Ctrl+F` fired Fit as well as
Find, because plain `F` had no modifier guard. And `M` armed Measure and Move at
once; the Edit menu spec gives `M` to Move, so Measure moved to `Shift+M` — the
only single-letter tool key that had to give way.

The Help window keeps the pointer and mode sections and links to the new window
instead of carrying its own copy of the key list.

Default tests 352; locale keys 710.

## 0.0.121 — The layer type becomes a real enum, the kind is derived

`Layer` stores `ty: LayerType` now, the board's own word for a layer: 44 variants
from `Graphic` and `Top` through `Negative Plane`, `Paste Mask Top`, the
dielectric and stiffener entries, to `PlaceBoundBottom`. The names are the ones
the reference layer dialog shows and they round-trip through `Display` and
`FromStr` in both prose and underscore form.

`LayerKind` survives as something derived: `Layer::kind()` maps the type to the
coarse bucket, so the renderer, DFM, pour, panel, diff and CLI keep their
meaning. `LayerRow` in the UI does the same. `LayerMetaState` records the exact
type, so undo restores it and a side change re-derives a type that fits the side.

The five new model tests cover the name round trip, the reference spellings, the
bucket and side agreement for all 44, the Gerber extension table and the
space-free parse. Default tests 357.

## 0.0.122 — Layer types travel beside the version 6 manifest

The project manifest is the Python oracle's interchange format and has no field
for the 44 layer types, so a type would have been lost on save. It is written to
`etcharion/layer_types.json` instead, a member the manifest never references;
the oracle reads the manifest and looks members up through it, so it never opens
the side-car, and our reader prefers it over the derived default.

Two tests pin the contract: a board saved with `Negative Plane` reads back as
`Negative Plane`, and the manifest still carries exactly the version 6 fields —
no `type` under a layer, no top-level `layer_types`, so a project written here
still opens there. Default tests 359.

## 0.0.123 — Importers name the layer type, X2 has the last word

`LayerType::from_name` refines the coarse classification with the words a
fabricator puts in the file name: `F_Cu` → Top, `B_Cu` → Bottom, `In1_Cu` →
Internal, `F/B_Mask`, `F/B_Paste`, `F/B_Silkscreen`, `Edge_Cuts` → Border,
`F/B_Courtyard` → PlaceBound, `F/B_Fab` → Assembly, `User_Drawings` → Graphic,
`NPTH` → NC Secondary, a rout or mill file → NC PunchRout. `Layer::new` calls it,
so every importer — Gerber, Excellon, ODB++, IPC-2581 — benefits without being
touched, and the project reader uses it instead of the bare default.

`LayerType::from_file_function` reads the X2 `%TF.FileFunction%` attribute and
the loader prefers it over the name, which is what the attribute is for:
`Soldermask,Top`, `Copper,L2,Inr`, `Profile,NP`, the mask variants and
`Other,RefDes` all map to their types.

Six model cases and the file-function table bring the default tests to 362.

## 0.0.124 — The icon font ships with the binary

The UI looked for `SymbolsNerdFont-Regular.ttf` in `/usr/share/fonts`, in the
OTF directories and in `~/.local/share/fonts`, and silently dropped the icon
family when none of them existed. A font the program draws with must not depend
on the machine, so a 175 KB subset of the same face — `U+F000–F2FF` only — is
compiled in from `crates/ui/assets`, with its MIT licence and the re-subset
recipe beside it. `arrow_up` always returns the glyph now instead of an empty
string when the system probe failed.

Two tests keep it honest: the embedded bytes are a non-empty TrueType face and
the arrow is one character. Default tests 364.

## 0.0.125 — Audit: the layer type is actually wired, and the dead classifier is gone

The audit of 0.0.121–0.0.124 found four holes. `Layer::new` still called
`LayerType::default_for` — the `from_name` call documented in 0.0.123 never
reached the constructor, so importers were naming types by bucket after all; it
calls `from_name` now, with a constructor test over five file names.

The X2 attribute also overrode too much: `Other,Comment` on `F_Courtyard.gbr`
downgraded the layer to `Graphic`, while the name said `PlaceBoundTop`, and with
the kind derived the layer changed bucket too. `from_file_function` returns
`None` for `Other` and `Mechanical`, so only fabrication families override a
name. On the video fixture every layer now reads correctly: Border, NC Primary,
Internal for In1/In2, Assembly for Fab, PlaceBound for Courtyard, Graphic for the
User layers.

`classify_file_function` in the Gerber crate was left dead once the model owned
classification; it is deleted with its test. `diff` compared the derived kind for
"retyped" layers, so a layer that stayed copper while moving from Top to Internal
was not reported; it compares the type. `info --json` exposes the type, which is
how the fixture above was checked.

Default tests 364.

## 0.0.126 — Layer properties get their own module, and the type has a setter

Adding `set_layer_type` pushed `ops/src/edit.rs` past the 1000-line limit, so the
layer commands moved to `ops/src/edit/layer.rs` with `LayerMetaState`; the parent
re-exports them, so no call site changed and the file is 919 lines again.

`set_layer_type` was the missing mutator: the UI could set a coarse kind but not
a type, which is exactly what the Type column of #45 needs. A type that carries a
side moves the layer to it, so the two fields cannot disagree, and the change is
one undo step — a test sets `Top` → `Internal` and undoes it.

Default tests 365.

## 0.0.127 — Two colours per layer, and they are real

The layer sketch gives each layer a flash colour and a draw colour: a pad and the
trace that reaches it are both copper, and one colour per layer cannot tell them
apart. `Layer.colors: LayerColors` carries both as RGBA bytes, defaulted from the
type — copper by side, mask translucent, silk off-white, paste semi-transparent,
drill dark, border yellow — so a fresh layer looks like it did before the change.

The scene reads them: traces, arcs and regions take the draw colour, flashes and
outline flashes take the flash colour. A test builds a layer with red flashes and
green draws and checks both in the scene.

The side-car member grew the colours next to the type — the version 6 manifest
still carries neither — and its handling moved to `project/src/layers.rs` because
`project/src/lib.rs` crossed the 1000-line limit. Default tests 368.

## 0.0.128 — The layer panel becomes the table from the sketch

The panel is a table now: a header with add, delete and rename and the layer
count, then one row per layer with the visibility dot, the name, a combo holding
all 44 types and two colour buttons, one for flashes and one for draws. Changing
a type is one undo step through `set_layer_type`; the colours are appearance, not
geometry, so they are applied without touching the history and saved with the
project.

Three commands landed with it: `add_layer` (a free `Layer N` name, defaults from
the type), `delete_layer` and `move_layer`, each one undo step, and
`set_layer_colors`. The old row widget is gone, because the row now edits the
board rather than reporting a click.

The panel scrolls inside its own rect and the status block keeps its height, so
the new rows cannot cover it. Default tests 371; locale keys 720.

## 0.0.129 — The layer list is flat, in board order

The panel grouped layers under eight purpose headings; the type is a column now,
so the headings only split the stack the user had arranged. The list runs in
board order, the filter still narrows it, and the height estimate drops the group
lines.

Default tests 371.

## 0.0.130 — The type selector sits left of the layer name

The row is one line now: visibility dot, the type combo, the name, then the two
colour buttons on the right. The order is the one the sketch uses — what the
layer is, then what it is called — and the row height halves, so the height
estimate follows.

Default tests 371.

## 0.0.131 — Icons come from the bundled subset, not from a system face

The rename button drew a black box: `✎` (U+270E) is not in the bundled subset and
not in egui's default face, so the glyph fell back to nothing. Literal symbols in
widgets are exactly the hazard the font rule exists for.

`fonts` now exports `ICON_PLUS`, `ICON_MINUS` and `ICON_PENCIL` from the compiled
range, the layer header and the footprint and stackup "remove" buttons use them,
and a test fails when an icon falls outside `U+F000–F2FF`. Default tests 372.

## 0.0.132 — Variant A: a Coords panel and a thin status line

The left column now follows the sketch: the layer table on top, a **Coords**
panel under it, and a thin status line at the bottom. Coords carries the pointer
readout, the grid scale (`M`), snapping, zoom, units and the space origin — the
controls that were buried in the status block. The status line answers one
question, "what will the next click do": the selection count, the armed command
or move offset, and one line of DFM state.

Heights: 84 px for the line, 236 for Coords, the rest for the layer table, each
area clipped to its own rect so a long list or a long status cannot paint over
its neighbour. The status helpers moved to `panels/coords.rs`; the old block is
gone. Default tests 372, locale keys 726.

## 0.0.133 — Coords keeps the grid step beside the coordinates, the status loses DFM

Red-mark review of 0.0.132. The Coords panel drops the origin row: the space
origin is set and reset from `Edit -> Origins`, and repeating the row in the
panel only took height. The grid step moved onto the coordinate line and is
called **Гrid step** instead of `M` — the same number the coordinates are snapped
to, so it reads where it acts.

The status line loses its DFM row. It now carries only what the next click will
do: the selection count, the armed command or the move offset. Heights follow:
168 px for Coords, 76 for the line, the rest for the layer table.

Default tests 372; locale keys 728.

## 0.0.134 — The snap hint belongs to the status line

`D45 · edge` and the `1/3` stack position sat under the coordinates in the Coords
panel, where they read as another coordinate. They answer the same question the
status line answers — what the next click will act on — so they moved there, next
to the selection count, and the Coords panel keeps only what it owns.

Default tests 372.

## 0.0.135 — The status line is readable

The status texts were set at 9.5–10 px, which is a caption size, not a size for
the sentence that says what the next click will do. The selection count, the snap
hint, the stack position and the armed command are 12 px now, and the line grew
from 76 to 88 px to hold them.

Default tests 372.

## 0.0.136 — Info Selected, the Selection filter, and the tables move to Tools

The right column is the sketch's now: **Info selected** on top and the **Selection
filter** under it. The filter is a real gate, not a label: a click and a rubber
band check every candidate against the open buckets, hidden layers as before, and
a selection that the filter no longer allows loses its frame instead of keeping
one on objects a click cannot reach. `All` and `None` reset it. In DFM mode the
bottom panel keeps the checks list, because that is the mode's own list of issues.

The aperture, drill and object tables left the right column and open from
`Tools -> Tables` (`Ctrl`-free, no shortcut yet), which is the answer to Q2: the
appendix tables live with the tools, not beside the inspector.

Default tests 373; locale keys 736.

## 0.0.137 — The filter becomes the reference dock, with checkboxes that gate picking

The bottom-right panel is the reference program's data dock now: a tab strip over
**Layers, Apertures, Parts, Nets and Findings**, one table each, and a `Show`
checkbox per row that decides what a click and a rubber band may reach — per
layer and per aperture, on top of the kind buckets and the hidden-layer rule. The
layer tab shows the type and the object count; the aperture tab uses the same
shape line the inspector prints.

Selecting a row that the filter no longer allows drops the frame, so the overlay
never shows objects a click cannot pick. Parts lists the component table
read-only until the netlist gives a part a selection meaning; Nets says so
instead of pretending.

The old kind-checkbox panel is gone: per-layer gating is strictly more precise.
Default tests 373; locale keys 744.

## 0.0.138 — The dock takes half the column and owns Ctrl+F

The data dock was sized by its row count, so it grew and shrank under the pointer
while the inspector above it moved. It takes half the right column now, with the
inspector above and its own estimate only breaking a tie in a very short window.

`Ctrl+F` and `Edit -> Find` focus the dock's search field, which filters layers by
name and type, apertures by layer name, D-code and shape line, and parts by
reference, value and footprint. The layer panel keeps its own filter for narrowing
the stack, but Find no longer points there — that is where the selection filter
lives.

Default tests 373; locale keys 746.

## 0.0.139 — Dock fixes, ODB++ tarballs, and a gate for missing translation keys

Four fixes the dock needed. One flat D-code list: Gerber numbers apertures per
file, but the dock lists a code once with the shape of the first layer that
carries it and switches it off everywhere, as the reference does. A 14-pixel
right margin inside the scroll so the last column stops hiding under the
scrollbar. The missing `tab-parts` and `tab-nets` keys are defined — they had
been rendering as their own names. And the search box now answers across every
tab at once: a layer, a D-code and a part come back in one list instead of
hiding behind the active tab.

The key bug is the interesting one, so `i18n-check` grew a second scan: every
literal passed to `tr("...")` must exist in the English bundle. A one-line
experiment (`tr("definitely-missing-key")`) fails the gate, which is how the tab
keys should have been caught.

ODB++ jobs also arrive as gzipped tarballs, and the reader only took ZIP: the
archive type is now chosen by magic bytes, the tarball is unpacked entry by entry
(`unpack_in`, so an entry cannot escape the temporary tree), and a test round
trips a job written by our own writer through tar+gzip. A plane layer whose matrix
type says `SIGNAL` and whose name says nothing now reads as inner copper instead
of a second top.

Default tests 374; locale keys 750.

## 0.0.140 — ODB++ reads every layer and every surface

Importing a full job lost half of it. Two causes. `parse_matrix` accepted
`CONTEXT=BOARD` only, so the twenty documentation and mechanical layers in
`CONTEXT=MISC` never entered the board. And the feature parser knew pads and
lines but not surfaces, so copper pours and plane bodies were counted as skipped:
a copper layer of a real job came out as its pads with the flood removed.

Both are fixed. `MISC` layers are board layers, every layer the matrix lists is
pushed even when it carries no features — the stack must agree with the job — and
a `S`/`OB`/`OS`/`OE`/`SE` surface becomes a region whose islands after the first
are holes. A name that says `EDGE.CUTS`, `outline` or `profile` is typed `Border`
whatever bucket the importer guessed.

Feature parsing moved to `odbpp/src/features.rs`, which brought the file back
under its limit, with tests for a surface with an island hole and for a `MISC`
layer. Default tests 376.

## 0.0.141 — The stack follows the template, and a D-code labels one layer

`LayerType::render_rank` carries the reference template
(`default_layer_rendering_order.jpg`): rank 1 is the top of the board —
silkscreen, then paste, then mask, then the top copper, the dielectrics and inner
layers, the bottom copper and its mask, paste and silk, the border, the
documentation, the assembly drawings, the drill data and the placement bounds
last. `order_for_render` sorts the stack by that rank after every import — app
loader, project sources, ODB++ — stable, so two layers of one type keep the order
the files arrived in. The board pass draws by the same rank reversed, so the
previous kind-based priority is gone.

D-code labels now belong to one layer: the first layer in the stack that carries
a code owns its labels. The map is rebuilt with the layer rows, not per frame.

Default tests 377.

## 0.0.142 — The colour picker no longer rebuilds the board per frame

Dragging a layer colour rebuilt the whole scene and the GPU buffers on every
picker frame — a full pass over 44 000 objects sixty times a second, which is the
lag the picker showed. The colour now lands on the layer immediately, so the
swatch and the saved project see it, and the rebuild waits for the pointer to
come up: one pass per edit session instead of one per frame. Until then the
canvas keeps the previous colour, which is the honest thing to show while the
colour is still being chosen.

Default tests 377.

## 0.0.143 — One D-code label per position

A mask opening, a paste pad and the copper pad under them share a centre and each
carries its own D-code, so three labels printed on top of each other: `D18` and
`D38` read as one smear. Labels are now placed once per position, and the position
goes to the copper pad — the aperture a technician reads — with the render rank
and the code breaking a tie, so the choice is stable from frame to frame.

Default tests 377.

## 0.0.144 — Labels give way to their neighbours

Exact-centre deduplication left the near misses: a mask opening a few micrometres
off the pad printed its code under the pad's own, and the pair read as a smear.
A spot now takes a label only when no accepted label is within a glyph box of it
— 18 px across, 10 px down, converted to world millimetres by the zoom — and the
accepted order still puts copper first, so the pad keeps its code.

Default tests 377.

## 0.0.145 — D-code labels read on any layer colour

The text took the layer's own colour, so a red D-code on a red pad and a silk
label on a light board both disappeared, and 9 points was a caption size. The
glyphs are 11 points in one colour — near-white — over a near-black halo drawn
2.4 stroke widths wide, so the label no longer depends on what is underneath it.
The anchor still carries its layer colour for the caller that wants it.

Default tests 377.

## 0.0.146 — The code sits on its pad, not beside it

The label was anchored at the flash origin with an offset, so it hung off the
pad's upper-right corner and read as belonging to the gap. The run of glyphs is
centred on the origin now, across and down: the width is the glyph count times the
advance and the baseline is half the font height below the centre. A test pins
both axes to the origin.

Default tests 378.

## 0.0.147 — Info selected reads like a table

The field grid printed labels and values at one size and one colour, so a pad's
width and the layer's name looked alike. Labels are 10.5 points in the tertiary
colour now and values are 11.5 in the monospace face, right-aligned and striped
row by row: the eye runs down the numbers, and two widths compare without
counting digits.

Default tests 378.

## 0.0.148 — The inspector loses its card and fills its half

The hero card at the top of Info selected — an icon, the layer name and a kind
badge — repeated what the field table says two rows later, and the panel stopped
where its content stopped, leaving a strip of bare board between it and the dock.
The card is gone and the frame covers the whole half of the column, so the gap to
the dock is the standard 12 px and nothing shows through.

Default tests 378.

## 0.0.149 — Layers move by dragging their grip

Each row carries a grip on its left; dragging it shows the accent line above the
row the drop would land on, and releasing moves the layer there through
`move_layer`, one undo step. The row rects are collected while the table draws, so
the drop target is the row actually under the pointer rather than a computed
index.

Default tests 378.

## 0.0.150 — The whole layer row is the target

A click on the row selects it, a double click shows or hides it, and a drag from
anywhere on the row reorders it; the grip stays as the affordance rather than the
only handle. The row registers its interaction before its own widgets, so the type
combo and the colour buttons keep their clicks and everything else on the line
belongs to these three gestures. The rename field moved to its own method to keep
the row editor inside its size limit.

Default tests 378.

## 0.0.151 — Reordering rows: a frame instead of a line, and three new buttons

The drop target is drawn as an accent frame around the row the layer would land
on, not a line above it, so the row that moves is the one that lights up. The
layer header gained two buttons beside add, delete and rename: show every layer
and hide every layer.

Two costs came out of the drag. D-code labels are not built while a row is
dragged — a viewport query per frame whose numbers nobody reads mid-gesture — and
a drop on the row it started from no longer rebuilds the scene at all.

Default tests 378; locale keys 754.

## 0.0.152 — The active layer is framed, and the inspector fills its side

The active layer was a soft fill behind the name, which fought the visibility dot
and the two colour swatches. It is a rounded frame around the whole row now, the
same shape as the drop target.

The inspector was sized from an estimate of its content, so it stopped wherever
the fields stopped and left a strip of bare board above the dock; the estimate
became wrong the moment the hero card left. The right column is split in two: half
for the dock, the rest for the inspector, and the gap between them is the standard
12 px. `inspector_height` is gone with its last caller.

Default tests 378.

## 0.0.153 — Even stripes, and a row that fits inside the scrollbar

The inspector's field rows were a grid, and a grid sizes its columns to the
longest cell: the stripe stopped mid-panel and the values did not line up with the
panel edge. The rows are painted now, one rect per row across the full width, with
the label on the left and the value on the right, so the striping reads as stripes
and the numbers as a column.

The layer row used the whole content width, which includes the scrollbar: the two
colour buttons and the active frame were cut on the right, and the frame looked
asymmetric. The row is 14 px narrower and its frame is drawn inside, so the scroll
and the colours no longer touch.

Default tests 378.

## 0.0.154 — The empty inspector matches the busy one, and the picker stops asking for frames

With nothing selected the panel printed its counts as plain text and its two
actions as bare links, while a selected object got the striped field table. The
empty state uses the same table now — layers, objects, findings, netlist,
components — and the two actions are real buttons, so the panel does not change
dress when the selection goes away.

The colour picker still felt heavy. It was asking for a frame every frame while a
colour was pending, which is an unbounded frame rate over the board; the release
input already produces the frame that rebuilds, so the request is gone.

Default tests 378.

## 0.0.155 — The empty inspector ends at its fields; film moves to Tools

The empty Info selected dropped the two action buttons and the film-compensation
group, which is what the red mark asked for. Film compensation is not gone: it
opened as one more group inside the inspector, where it competed with the fields,
and it is a `Tools -> Film compensation` window now — offset, scale, apply, the
summary of what the command touched.

The colour picker is still heavy for a different reason: the rebuild waited for
the pointer to come up, so every pause in a drag rebuilt the whole scene. It waits
for the popup to close as well now, which is one rebuild per colour, not one per
click inside the picker.

Default tests 378.

## 0.0.156 — D-codes follow what is visible

With only the top copper visible, no labels appeared at all. The owner of a code
was a map built from every layer, so a hidden mask or paste layer could own a code
the visible copper shares: the copper lost its label to a layer nobody could see.
The owner is decided from the hits of the frame now — the first visible layer that
places a label for that code keeps it — and the map, plus its rebuild hook, is
gone.

Default tests 378.

## 0.0.157 — A colour repaints the layer, it does not rebuild the board

The picker was slow because a colour is baked into the vertex data, so changing it
ran `Scene::build`: every region triangulated again for a colour the user was
still dragging through. Geometry does not depend on what the eye likes.

`Scene::recolour(layer, flash, draw)` writes the colours of one layer's ranges —
segments and regions take the draw colour, flashes the flash colour — and the
shell keeps the scene it built the GPU from, so a change re-uploads the buffers
without triangulating anything. A test pins it: the colours change, the vertex
counts do not.

The picker applies the colour immediately now, and the deferred-rebuild flag is
gone with the last reason for it. Default tests 379.

## 0.0.158 — The click follows the stack

Picking ranked by a private list — copper first, then drill, outline, silk, mask,
paste — so a click on a pad selected the pad even when a mask opening or a silk
line was painted over it. The stack decides the painting since 0.0.141; it decides
the click now: `pick`, `pick_all` (the Tab cycle) and the box-selection order use
`LayerType::render_rank`, with the pad-over-trace rule and the smaller box as the
tie-breakers.

Two tests carried the old rule and now carry the new one: the mask opening is the
first hit when it is drawn above the copper, and the cycle lists hits in stack
order. Default tests 379.

## 0.0.159 — Review pass over 0.0.121–0.0.158

Three findings, two fixed here. Escape closed the palette, help, shortcuts,
workspaces, the aperture and footprint editors, About and Preferences, but not
the stackup, the tables, the DFM report or the new film window: `close_floating`
now names every floating window.

A layer that still wore its type's palette kept the old colours when the type
changed, so a silk layer turned copper stayed pale. Both `set_layer_type` and
`set_layer_properties` repaint a layer that was still on its old defaults and
leave a colour the user chose alone; a test covers the two cases.

The documentation audit compares the roadmap rows with the metrics sections and
table rows: 158 rows, 156 sections, two explained gaps — 0.0.116 was reverted the
next version, and 0.0.4–0.0.5 shares one grouped section and one grouped table row
from before the per-version convention. No actionable mismatch.

Default tests 380.

## 0.0.160 — The layer table has a column menu

The header carries a three-bars button that opens the column menu: type, the two
colours, the side and the object count. Type and colours are on — they are what
the table is for — while the side and the count are off until asked for; a row
draws only what its flags ask, and an empty right side just gets narrower.

The flags live in `Layout`, so they survive a restart like the theme and the panel
widths, and an older `layout.json` loads with the defaults because each field is
`serde(default)`.

This closes #45: every region of the sketch is in place. Default tests 380;
locale keys 764.

## 0.0.161 — The aperture editor is ported

The dialog is the Python implementation's editor adapted to this design: a D-code
combo listing the apertures of the selected layer, the shape family — circle,
rectangle, obround, rounded rectangle and regular polygon — the parameters that
family takes, and a preview on the right drawn from the same
`ApertureShape::outline` the board pass uses, so what is shown is what will be
drawn.

Opening the editor seeds it from the selected flash. `Apply` replaces the
aperture definition through `set_aperture_shape`, which records the whole layer
for undo, because an aperture is shared: every flash of that code follows it in
one step. `Save` puts the shape in the project library as before.

Default tests 381; locale keys 772.

## 0.0.162 — The aperture editor opens from Tools and never opens empty

The editor was reachable only from Aperture mode's ribbon, which is not where a
CAM user looks for it. `Tools -> Aperture editor` opens it now. Opened without a
selection it seeds from the first D-code of the layer, so the fields and the
preview are never blank; opened with a flash selected it seeds from that flash.

Default tests 381.

## 0.0.163 — A opens the aperture editor

The editor had no key of its own. `A` opens it now, from the same table the
resolver and the Shortcuts window read, so the reference lists it without a second
edit: `A` is free (the tool letters are V, H, M, C, Shift+M), and the binding only
fires without a modifier and outside a text field.

Default tests 381.

## 0.0.164 — The aperture editor's left column is the reference's

The port had the shapes but not the editor: no custom outline, no scale, no fit,
and a column of bare widgets. The left side follows the Python dialog now — a
label column of one width, a custom-outline vertex table with editable X and Y, a
scale field that multiplies the table, a remove button per row and "Add vertex",
and "Fit shape", which replaces the outline with the circle or rectangle its
bounding box describes.

Switching to the custom outline starts from the current width and height instead
of an empty table, so there is always something to edit. The scale resets to 100 %
on every opening, which is what keeps a second edit from compounding the first.

Default tests 381; locale keys 780.

## 0.0.165 — The aperture editor is closed, its parity tail is #49

The editor reached the scope it was given: five standard shapes plus the custom
outline, their parameters, rotation where the model has the field, the vertex
table with add, remove, scale and fit, a preview drawn from the same outline the
board uses, Apply as one undo step and Save to the library. The three pieces the
reference still has and this does not — Gerber macro import, library import and
export inside the window, rotation for the plain rectangle and obround, and the
orange changed-field marks — are #49 rather than a half-finished dialog.

No behaviour changed in this entry; the work is the record.

Default tests 381.

## 0.0.166 — Rotated rectangles, changed-field marks and library files

Three pieces the previous entry put off are in, because they did not need to wait.
`Rectangle` and `Obround` carry a rotation now; `outline()` rotates them, and the
Gerber writer answers a rotated one with the outline macro it already uses for
rounded rectangles, so the shape survives a write/read round trip — a test writes a
rectangle rotated 30°, parses it back and finds four corners.

The dialog marks a changed field in the warning colour the moment the assembled
shape differs from the one it loaded, which is the reference's orange mark by
another name. And the library travels as a file: `export_apertures_file` writes
the aperture items as JSON, `import_apertures_file` reads them back as one undo
step, and the dialog has a path field with Save and Load.

Still in #49: Gerber macro import into the editor. Default tests 382.

## 0.0.167 — The preview shows what changed, not only that something did

A warning-coloured label says a field moved; it does not say by how much. The
preview now draws the shape **as loaded** as a dashed ghost behind the edited one
— egui has no dashed stroke, so the ring is cut into 6 px dashes with 4 px gaps —
and marks every vertex of a custom outline with an accent dot, so a hand-drawn
corner can be checked one at a time. A small caption names the dashed line.

The ghost disappears when the edit matches what was loaded, which is also when the
labels go back to their quiet colour. Default tests 382; locale keys 784.

## 0.0.168 — The editor marks the field that changed, in a colour that shows

Three complaints from the screen. One changed number lit every label, because the
mark compared the assembled shape; `field_marks` compares each field with the
loaded one now, and only that row turns.

The ghost was drawn in the tertiary text colour, which is invisible over a filled
shape; it is violet — `#C684FF` — and thicker, and the preview owns a grid with a
stronger line every 50 px and axes through the centre, so an aperture is judged
against steps rather than an empty panel.

The library buttons said "Save project" and "Open…", which is the file menu's copy:
they read Export and Import now. Default tests 382; locale keys 788.

## 0.0.169 — The dashed ghost closes, and the editor's left column is used

The ghost stopped short of the last edge: `windows(2)` yields every pair except
the one that closes a ring, so the dashed outline had a gap along the bottom and
the left. The closing pair is pushed explicitly and the ring reads as a ring.

The left column had a third of its height empty. D-code and Shape share the same
84 px label column as the parameters, and the actions moved under the fields —
Apply, Add to library, the name and the library file — so the column is filled
from top to bottom and the preview stands alone on the right.

Default tests 382.

## 0.0.170 — The reference's extra aperture shapes

Four families from `~/Documents/for_etcharion/apertures` are in the model and the
editor: **donut**, **thermal**, **D-pack** and **home plate**. None of them is a
Gerber native shape, and two of them — the ring and the thermal — are not even
simply connected, which a single ring cannot express. They are built as sets of
simply connected sectors: a ring is 48 annular sectors, a thermal is eight sectors
per spoke with the gap taken as a length along the outer edge, a D-pack is one
rectangle per pad, and the home plate is one five-point ring turned by its
rotation.

The editor grew the fields each needs — thickness; inner diameter, spokes and gap;
two gaps, columns and rows; the cut — and the preview shows them through the same
`outline()` the board uses. The Gerber writer already answers a non-native shape
with the outline macro, so a donut writes and reads back as 48 primitives. A test
pins the ring counts.

Default tests 383; locale keys 814.

## 0.0.171 — Corner styles, mirroring and the five home plates

The rectangle now says how its corners are cut — square, round or chamfer — and
which way it is mirrored, which is what makes a chamfer point the right way. The
ring follows: four points for square, eight for chamfer, the rounded sampler for
round, mirrored across X or Y and then rotated.

The home plate is five shapes, as in the reference: plain with one cut corner,
inverted with a notch, flat with no cut, the cut rounded, and the notch rounded.
A test pins the vertex counts — 5, 7, 4, and more than 8 for the two sampled ones
— and another checks that mirroring X flips the first corner.

Both are non-native in Gerber unless the rectangle is plain and unmirrored, so the
writer falls back to the outline macro as it does for the other extra shapes.
Default tests 385; locale keys 842.

## 0.0.172 — Opening a project replaces the cached scene too

Changing a layer colour after opening another project brought the previous
project's board back. `recolour` repaints the shell's cached scene, and
`install_board` built a fresh scene without storing it: the cache still held the
board that was open before. The scene is assigned on install now, so a colour
change repaints what is actually on screen.

The same function also installed its buffers by taking the renderer write lock
from the interface thread — the deadlock the Edit commands were cured of in
0.0.111 still lived on the open path. It goes through the paint callback's pending
slot like every other rebuild.

Default tests 385.

## 0.0.173 — Every shape's fields reach the model, and the import dialog is dressed

The rectangle's corner style, mirroring and rotation were dead controls: the
dialog built the shape with `Deg::ZERO, CornerStyle::Square, Mirror::None` no
matter what the fields said, and the obround did the same with its rotation. They
pass the state through now, the rectangle takes an explicit corner size (a radius
or a chamfer), and the separate "rounded rectangle" leaves the shape list because
the rectangle's round corners do the same job.

Two shapes were drawn from the wrong parameter. The thermal used the gap length
as its only angular input, which closed almost the whole ring; the reference takes
the spoke's **angle** — four spokes at 45° leave four 45° gaps — and that is what
the ring follows now. The donut was an ellipse cut into radial sectors; the
reference draws the ring of a rounded rectangle, so it is the outer and the inner
rounded-rectangle boundary paired into quads. The D-pack gained its rotation. The
home plate is the reference's five shapes: a point, a notch, a truncated point and
the two rounded versions, sampled at the tip.

The import dialog had a bare column of format links and a browser floating in
empty space. The format list is a framed column, the browser sits in a framed
area, the buttons are a right-aligned footer with the accent Import, and the
window opens at a size that fits both.

Default tests 385; locale keys 848.

## 0.0.174 — Thermal and home plate leave the editor; the import list fills its panel

The two shapes whose preview did not match the reference photographs are out of
the shape list and recorded as #50, with the parameters the photographs name. They
stay in the model — a file that contains them still opens and draws — and the
thermal's sector count is one per spoke now instead of eight, which is what made
it a pinwheel.

The import dialog's browser had a fixed 240 px list inside a panel that filled the
window, so most of the panel was empty. The list takes the height it is given and
the panel has a minimum width, so the rows and the frame agree.

Default tests 385.

## 0.0.175 — The chosen import format keeps its frame, and Tools gains Draw to flash

The import list filled the selected row but drew no outline, so after the menu
closed nothing said which format would be imported. The row carries the accent
stroke while it is selected.

`Tools -> Draw to flash` turns the selected traces and arcs into flashes of their
own aperture at the centre of their bounds — one commit per layer, disabled
without a selection, and a region without a D-code is left alone because it cannot
be a pad. This is the first of the three #33 tools.

Default tests 386; locale keys 850.

## 0.0.176 — Draw to flash makes an aperture out of a polygon

The tool was wrong about what it converts: it took the D-code of a trace, and a
trace has none — a line is graphics. What needs the tool is the filled **region**,
which carries no D-code either and cannot be a pad until an aperture exists for
it.

Each selected region becomes a flash at the centre of its bounds, with an aperture
built from its own outline relative to that centre; two regions with the same
outline share one aperture, and the D-code is the next free one. Traces and arcs
are left alone and the status line says why. One commit covers the set; undo
restores the regions. The aperture the command created stays in the layer's table
— the commit records objects, not the D-code table — which is harmless because no
object refers to it.

The command moved to `ops/src/edit/flash.rs` to keep `edit.rs` inside its limit.
Default tests 387; locale keys 852.

## 0.0.177 — Draw to flash covers both kinds of source

The tool converted regions only, but a line can carry an aperture too — a draw
command with a round tool leaves `D53` on a trace, which the inspector shows. So
the command takes both: a **region** gets an aperture built from its outline, and
a **trace or arc that already has a D-code** becomes a flash of that same
aperture, at the centre of its bounds. Only a line with no aperture is refused,
because there is nothing to flash with, and the status line says so.

Tests cover the three cases: a region, a line with a D-code, and a line without
one. Default tests 388.

## 0.0.178 — A rotated pad reaches the shader

Changing a flash to a rotated obround drew it upright. The model, the dialog and
the outline were all right; the renderer was not: `push_flash` built every
rectangle and obround with rotation zero and dropped the field. It reads the
rotation now, so a rotated rectangle or stadium comes out rotated on the board and
in the preview alike.

A rectangle with chamfered corners or a mirror is no longer drawn as a rounded box
— the box shader cannot cut a corner — so it falls back to the exact outline
triangles. A test pins the obround's rotation reaching the instance.

Default tests 389.

## 0.0.179 — Oversize and undersize

The second #33 tool is a modal with two numbers: millimetres added to each side —
negative shrinks — and a percentage of the current size, 100 leaving it alone.
A trace thickens or thins its stroke; a pad is measured on its aperture, and
because an aperture is shared by every flash of its D-code, a resized pad gets an
aperture of its own, looked up among the existing ones first so repeating the
command does not litter the table. Regions are left alone: offsetting a polygon
outline is its own problem.

One commit per layer, `Tools -> Oversize / Undersize…` disabled without a
selection, and the status line says when the selection had nothing to resize.
Default tests 390; locale keys 862.

## 0.0.180 — Oversize changes the dimension, not each side

A pad of 0.8 × 1.45 asked to change by −0.05 came out 0.7 × 1.35: the command
added the change to both sides, so a "per side" reading halved it twice. The
number is the change of the dimension itself — 0.8 − 0.05 = 0.75 — and the
percentage scales that same dimension once. The dialog's label and hint say so.
A test pins the arithmetic: a 0.1 mm trace with +0.1 becomes 0.2, a 1.0 mm circle
becomes 1.1.

Default tests 390.

## 0.0.181 — Oversize can put the resized copies on a new layer

The reference's resize dialog asks where the result goes, and this port did not:
it always changed the selection where it stood. The modal now has a destination —
**On this layer** (in place, as before) or **New layer** — and a name for the new
layer, prefilled with a localized default.

On a new layer the resized objects are copies: the source keeps its geometry and
its size, and the copies land at exactly the source coordinates, so the two
versions can be compared or hidden independently. The new layer inherits the
source's type, side and colours and carries only the apertures its objects use;
the name never collides (`Pads`, `Pads 2`). One commit creates the layer, so undo
removes it in one step. An empty result — nothing resizable in the selection —
creates no layer at all.

The dialog's fonts follow the theme's body size now: labels 12, hint 11, and the
destination is a pair of framed chips rather than a plain combo.

Default tests 393; locale keys 876.

## 0.0.182 — A waiting command collects objects until the right button

The rule was written in the backlog but not in the interface: *the tool comes
first, the objects second, the right button last*. Commands armed themselves
correctly, but the first click fired them — `apply_pending` ran from `pick_at` and
from the rubber band — so a set could hold one object only. `Draw to flash` and
`Oversize / Undersize` were worse: their Tools entries were disabled without a
selection, which is the reverse order.

Now an armed command never fires on a pick. A left click adds an object to the
set (a second click on it takes it back out), a rubber band adds an area, and
picks may sit in unrelated places on different layers. The right button runs the
command on everything picked; `Esc` drops the command and keeps the picks. The
status line names the armed command, counts the picks and states both keys.
`Draw to flash` and `Oversize` arm themselves when nothing is picked, and the
oversize dialog offers **Pick objects** instead of **Apply** for that case; every
entry that can wait carries the same hover hint.

The picking set moved to `ui/src/picking.rs`, which keeps `canvas.rs` inside its
file limit. Default tests 394; locale keys 886.

## 0.0.183 — A two-finger tap confirms on the press, not on the click

The confirmation added in 0.0.182 listened for `secondary_clicked()`. egui ends a
click when the pointer has moved more than the click radius between press and
release, and a touchpad tap moves the cursor a point or two, so the tap produced
a press and no click: the command never ran, and the only way to confirm was to
press the physical button.

The canvas now confirms on the right-button **press** while another tap map sends
a middle click; the release that belongs to the confirming press is swallowed so
it cannot pick an object right after the command. The status line and the hover
hints say "right button or two-finger tap", and the help table calls the touchpad
gesture by its name. `scene_click` moved to `ui/src/picking.rs` beside the
picking set, which keeps `canvas.rs` inside its file limit.

Default tests 394; locale keys 886.

## 0.0.184 — The layer header's column menu moves to the edge

The column menu sat between the two visibility buttons, so "show all" and "hide
all" were split by an unrelated affordance, and the pair read hide-then-show. The
menu now sits at the right edge with the other view settings, and the eyes follow
the reading order: the open eye shows every layer, the crossed eye beside it
hides them. Neither button changes what it does — the same menu toggles the same
four columns, and both eyes still act on every row.

Default tests 394; locale keys 886.

## 0.0.185 — Coords is anchored to the hint line

The left column placed Coords under the layer list: `coords_y` was
`stage.min.y + left_height + gap`, and `left_height` follows the number of
layers. A project with three layers therefore put Coords near the top and left a
strip of bare board between it and the hint line at the bottom, which reads as a
broken panel rather than a short list.

`layout::left_stack` owns the placement now: the hint keeps the bottom,
`Coords` sits one gap above it, and the layer list may use everything above
`Coords` (capped at its own content height, minimum 140 px). Two tests pin the
arithmetic: the anchored position on a tall stage and the minimum list on a
stage too short for both.

The window also opens as a maximized column under niri through the user's window
rule for `app-id=etcharion`; that is machine configuration, not a repository
file.

Default tests 396; locale keys 886.

## 0.0.186 — The window leaves the maximized state to the compositor

`with_maximized(true)` reached niri as `xdg_toplevel.set_maximized`, which niri
reads as "maximize the window to the edges" — no gaps, no borders, the window
painted over the wallpaper. The maximize key (`maximize-column`) gives a
different state: full width, but the layout gaps, rounded corners and borders
stay. Two screenshots differed exactly there: one taken after the key, one after
a plain restart.

The window now asks for 1600 × 900 and nothing else. Under niri the user's
window rule (`open-maximized true` for `app-id=etcharion`) opens it as a
maximized column, which is the same state the key produces; on a compositor
without such a rule the window opens at its requested size.

The change is one field of the viewport builder and has no unit test: the
window state belongs to the compositor and needs a live Wayland session to
observe. Default tests 396; locale keys 886.

## 0.0.187 — Align layers moves one layer onto another

The third #33 tool: two layers are chosen in a dialog — the reference that keeps
its place and the layer to move — then one object is picked on each, and the
right button confirms. The moved layer is translated so the two picked objects'
bounding-box centres coincide. Translation only: a rotation would also have to
rotate every aperture in the table, and scaling would change the dimensions the
user is correcting rather than their placement.

`ops::align_layer` measures both centres, builds the shift and hands the whole
layer to `translate_many`, so the move is one commit and undo restores every
object. Coincident centres record nothing. The tool uses the pick set from
0.0.182: the first click is accepted only on the reference layer and the second
only on the source, the status line names the layer it waits for, and `Esc`
leaves the tool. Tests cover the shift, the untouched reference layer, undo and
the coincident-centre case. Default tests 398; locale keys 908.

## 0.0.188 — The last command's message is back in the status panel

0.0.118 dropped the engine footer from the status block, and the last status line
went with the frame time and the adapter. Since then about twenty commands set
`Shell::saved` — the result of Draw to flash, oversize, open and save, the
aperture library files — and only the aperture editor ever read it: the main
window wrote the reports and showed none of them.

The status panel shows the last message as one truncated line under the selection
and the armed-command rows, with the full text on hover. It is the line the align
tool's prompts already use, so a pick that lands on the wrong layer now says why.
Default tests 398; locale keys 908.

## 0.0.189 — The Tools menu follows the spec, and Measure reports

The menu was the port's history, not the paper's list: Measure was only a toolbar
chip, two View actions sat between the tools, and five spec entries did not exist
at all, silently. The menu now follows the reference order — Measure, the three
placement tools, Draw to flash, Oversize, Align, Quick part, Reports — and every
entry that is not built yet is listed and disabled with the reason on hover.
Stackup and Workspaces moved to View, where the other window toggles live.

Measure finished: the third panel (Info Selected in CAM) shows the distance and
ΔX/ΔY in the current unit, Panel mode raises the same numbers as a popup, and
Rules mode has neither the chip, the `Shift+M` binding, nor the palette entry,
because the tool does not work there. The arithmetic is a pure `measured()` and
is tested on a 3-4-5 triangle, an orthogonal pair and an incomplete pair.

Default tests 402; locale keys 928.

## 0.0.190 — Add flash places pads of a chosen D-code

The first of the three placement tools. `Tools -> Add flash` arms the tool on the
selection's layer (or the active one), opens the Apertures tab of the fourth panel
and asks for a D-code. While the tool is armed the code is a choice rather than a
label: clicking it selects it, and hovering shows a vector thumbnail drawn from
the same `outline()` the board pass uses, so the picture cannot disagree with what
is placed.

The chosen pad follows the cursor as a hatched copy in the overlay colour, six
screen points between lines whatever the zoom, with the even-odd rule keeping a
hole empty. A left click places the pad as one commit through `ops::place_flash`,
which appends the object and records only that object and the layer's previous
length — no layer copy per click on a 44 000-object layer. The tool stays armed
for the next pad, `Esc` leaves it, and Rules mode refuses to arm it. Tests cover
the hatch (a square, a hole, a rotation, an empty case) and the placement with its
undo. Default tests 408; locale keys 936.

## 0.0.191 — Add text places a drawn string as filled contours

`Tools -> Add text` arms on the selection's layer, and a drag draws the text's
area; the dialog that follows offers the two faces the interface already ships
(proportional Ubuntu Light and monospace Hack, both read out of egui's own font
table), a millimetre size, bold, italic and the string. Apply places the text as
filled region objects — the glyph outlines from `ab_glyph`, holes kept as holes —
in one commit, so a word is one undo step and exports as Gerber regions without
any font at the other end.

The bundled faces have no bold or oblique weight: bold draws the outline twice
with a small offset, italic is a shear. Both are stated here because they are
approximations, not faces. After placement the text is ordinary geometry and
moves with the selection, which is what the specification asks for.

`text_outline` is pure and tested: an H without holes, an o with one, a space
that only advances the pen, size scaling, the italic lean and the bold copy.
`ops::add_regions` carries the one-commit placement. Default tests 416; locale
keys 964.

## 0.0.192 — Add polygon draws basic rings and contours with holes

The last of the three placement tools, and the dropdown the specification names:
`Tools -> Add polygon` offers **basic** and **contour**. Basic collects points
and places one filled ring when it closes — a click on the first point or the
right button. Contour closes the outer ring the same way and then draws holes
inside it: each further closed ring becomes a hole, and the right button places
the whole shape. The rings being drawn are shown in the overlay, including the
rubber segment to the cursor; the finished polygon is one region object with its
holes in one commit.

`closes_ring` and the millimetre-to-nanometre conversion are pure and tested.
Rules mode refuses the tool like the other placement tools. Default tests 418;
locale keys 982.

## 0.0.193 — The contour polygon is an unfilled frame

0.0.192 read "contour" as an outer ring with holes. A screenshot of two drawings —
a filled rectangle and the same area drawn point by point — showed what the
specification means: **basic** fills the ring, **contour** strokes it. The
contour now places one closed trace along the clicked points with a 0.2 mm width,
so it reads as an unfilled frame instead of a filled region, and the hole flow is
gone: one ring, closed by a click on its first point or the right button.

`ops::add_trace` carries the frame as one commit; the status line names the mode
and the closing gesture. Default tests 419; locale keys 980.

## 0.0.194 — The contour is a polygon object with a width chosen first

Two corrections from use. The width is now picked **before** drawing: the
`Tools -> Add polygon` dropdown carries a millimetre field (0.2 mm by default,
remembered between runs), because a frame whose thickness is fixed after the
fact is not a decision the user made. And the contour is no longer a trace: the
model gained `ObjectKind::Polygon`, a closed stroked ring with a width, so the
inspector calls it a contour and every reader closes the ring explicitly.

The new kind reaches the renderer (a closed polyline), the picker (the closing
edge is hittable), Gerber (a draw closed back to the first point), ODB++ and
IPC-2581 (a line feature per edge), the diff key, the width command and the
object label. The saved project is unchanged: a layer still writes as Gerber, so
a polygon becomes a closed draw and the Python interchange sees no new field.

`ops::add_polygon` stores the ring without a repeated first point and is tested
with its undo. Default tests 420; locale keys 984.

## 0.0.195 — Quick part builds a component from the picked pads

The tool follows the pack's order: arm it, click the pads that stand for the
pins, confirm with the right button, then choose the side and type the
designator. Picks are restricted to pads, so a trace cannot slip into the pin
set. A designator already in use opens a warning; closing it renames the field to
the next free number (`R11` with `R11` and `R12` present becomes `R13`, a gap is
reused), and Apply creates the part. The side is remembered between openings and
the tool stays armed after Apply, as the reference does, so a row of parts is a
row of selections.

The component stores the designator, an empty name, its side, the centre of the
rectangle around the picked pads and one pin per pad. Components had no undo:
`Commit` gained a component list with before and after, so quick part and any
later component command are one reversible step. `ops::quick_part` is tested with
the pin positions, the rectangle centre, undo, a duplicate designator and a
non-pad pick. Default tests 425; locale keys 998.

## 0.0.196 — Quick part proposes the next number after the last part

A part created as `POT1` was proposed as `POT1` again on the next opening: the
field kept its text and the next free number was only computed once, so Apply
either duplicated the designator or the user had to retype it every time.

The dialog now remembers the designator the last part was created with and
proposes the next free number of the same prefix — `POT1` is followed by `POT2`,
a hand-typed `R11` by `R12` — and `R1` before anything exists. A duplicate still
raises the warning and renames the field to the next free number.

Default tests 426; locale keys 998.

## 0.0.197 — Parts on the board and a parts table with names

A component had a position and pins but nothing on the canvas, so a quick part
was invisible once applied. Parts now draw as the rectangle around their pins
(with a margin) and a crosshair on the component position. Two view layers in
View — **Top parts** and **Bottom parts** — decide which side is drawn; they are
view state, not file layers, so nothing new reaches the Gerber writer.

The Parts tab shows the order the specification asks for: `Reference | Coord X |
Coord Y | Angle | Name`, in the current unit. The name is the component's value,
empty after a quick part and typed here; the edit is one component commit, so it
undoes. Clicking a reference selects the part and draws its rectangle and
crosshair even when its side's layer is off, which is how a part is found on a
busy board.

`parts_view` keeps the bounds arithmetic pure and tested. Default tests 427;
locale keys 1010.

## 0.0.198 — Part focus, a filled highlight and a grid-aligned parts table

Three refinements from use. Selecting a part in the Parts tab centres the view on
it, so the highlight is where the eye already is. The highlight is now a filled
accent rectangle with a border, painted over the board with the UI painter —
the board pass carries lines, not translucent areas — and the rectangle is the
**pad bounds**, not the pin centres: a quick part stores them in an `outline`
property (nanometres) when it is created, and an imported part without the
property keeps the pins-plus-margin fallback.

The Parts tab lays its header and rows in one `Grid` with fixed cell widths, so
each value sits under its own column instead of drifting with the text length.

The layer panel gained two rows, **Top parts** and **Bottom parts**, with their
visibility dots and counts: they control the same view layers as the View menu.
They are not file layers — nothing is added to Gerber — but a user looking for
"where are my parts" now finds them where the other layers are.

Default tests 428; locale keys 1010.

## 0.0.199 — Part layers appear with their first part

0.0.198 listed Top parts and Bottom parts unconditionally, so a board that would
never carry a component opened with two empty rows. The rows are now created per
side when the side gains its first part, and the first quick part switches that
side's view layer on, so the new layer shows its rectangle at once. A board with
no parts has no part layers.

Default tests 428; locale keys 1010.

## 0.0.200 — A part's designator and angle are editable in the table

The Parts table could edit only the name. A designator typed wrong, or an angle
that came out as 0, forced the user to delete the part and build it again. Both
cells are editors now: the designator is a text field whose focus also selects
the part (highlight and centring), and the angle is a drag value in degrees,
-360 to 360. Each edit is one component commit and undoes; an empty or duplicated
designator is refused with a status message and the field falls back to the old
value. The name keeps its own editor.

Default tests 429; locale keys 1012.

## 0.0.201 — Escape clears a highlighted part

Selecting a row in the Parts table highlights the part and centres the view, but
nothing removed the highlight: `Esc` cleared the object selection and left the
part lit. The part is part of the selection now, so `Esc` drops it with the rest,
and a click on bare board does the same.

Default tests 429; locale keys 1012.

## 0.0.202 — Review fixes for the parts table and the part view

An intermediate review of 0.0.190–0.0.201 found the editors added in 0.0.200
inert: egui stores no text in a TextEdit and no value in a DragValue, so the
per-frame clones swallowed every keystroke and every drag, and the commit hooks
never fired. The cells now keep their buffer in egui's temporary data, seeded on
focus and committed on its loss; the angle drags against that buffer and commits
on release. An empty designator gets its own message instead of "taken".

Also fixed from the review: the part rows in the layer panel now refresh the
overlay when toggled (they changed a flag nothing redrew); Quick part creates a
component with `refresh_overlay` instead of a full scene/GPU/pick rebuild; the
dialog refuses non-pad picks before opening instead of failing with an internal
error on Apply; the dialog counts as a floating window, so the first `Esc` only
closes it; an empty pin list returns `EditError::NoPads` rather than claiming
object 0 is not a pad; the part rectangle and crosshair follow the component
angle; the selected part's fill hides with its side; and the Tools-menu doc
comment sits on the right function again.

Default tests 430; locale keys 1016.

## 0.0.203 — The Reports window with five working tabs

`Tools -> Reports` opens the reference window: six tabs, a layer scope
(`All layers` or one layer), `Undefined only`, `Run`, `Save` and `Print`. Five
tabs are computed from the board — **D-codes** (shape, angle, flashes, draws,
total per layer), **BOM** (parts grouped by value and footprint with their
references), **Netlist** (nets named by pins, with the pins that carry them),
**Part centroids** (reference, position, angle, side, name) and **NC tools**
(drill layers with their diameters and hits). `Undefined only` keeps apertures
without a standard shape and parts without a value.

`Save` writes the table as CSV to a typed path, quoting only the cells that need
it. **Test points** has no extractor yet and says so instead of showing an empty
table; **Print** is disabled with the reason, because the print dialog arrives
with #27. The calculations live in `ops::reports` and are tested on a small
board: flash and draw counts, the undefined filter, BOM grouping and drill tools.

Default tests 435; locale keys 1050.

## 0.0.204 — The report's Save asks where to put the file

Save in the Reports window wrote `report.csv` into the working directory without
asking, so the user could not see or choose the destination. It opens the app's
file dialog now: a path field and the folder browser, seeded beside the project
(or in the working directory for a board opened from sources), with the file
name following the folder the browser is looking at. The chosen path gets a
`.csv` extension when it lacks one, and the status line names the file written.

The same dialog gained the folder browser for the project save, which only had a
text field before.

Default tests 435; locale keys 1050.

## 0.0.205 — A report tab builds its own table when opened

Switching tabs left the previous table on screen until Run was pressed, so BOM,
Netlist, Part centroids and NC tools showed the D-codes table — whose first
column is the layer name, which reads as "the layer list duplicated". A tab now
runs its report when it is opened, so BOM of a board without components is
empty, the netlist lists the nets its pins name, and NC tools lists the drill
layers of the open board.

Default tests 435; locale keys 1050.

## 0.0.206 — Shell state grouped; the part frame stays on its pads

Two pieces of debt. `Shell::new` had grown to 144 lines, one initialiser per
window added over ten features, which broke the rule that a style-baseline entry
only moves down. The eight window and tool states live in a `ShellUi` now, built
by `Default`, so the constructor is back to 137 lines and the baseline is lowered
with it.

The part angle is placement data, not a drawing instruction: a rectangle that
turns with the number disagrees with the pads it surrounds, and the number cannot
be derived from the board anyway — a real placement angle depends on how the
footprint is packed in tape, which this model does not hold. The frame and the
crosshair follow the pads again; the angle stays in the table, the inspector and
the centroids report for the future pick-and-place output.

Default tests 434; locale keys 1050.

## 0.0.207 — Export: three formats the application can actually write

`File -> Export` opens a dialog with a format list, a layer checklist and a
destination. Gerber X2 writes one Gerber or Excellon file per selected layer
(the app's naming rule, which never collapses two layers onto one file); ODB++
and IPC-2581 write the whole board and say so instead of offering a layer list
that would be ignored. PADS ASCII, NC Drill, NC Mill and DXF are listed and
disabled with the reason — no writer exists for them yet.

The interface does not reach the parsers: `ExportHook` is passed in from the app,
which owns gerber, odbpp and ipc2581, so the architecture edges stay as they are.
The destination is seeded beside the project and a directory format creates its
folder. Print stays disabled; it is the next slice of #27.

Default tests 434; locale keys 1078.

## 0.0.208 — Print: the chosen layers as a vector PDF

`File -> Print` opens the sheet dialog: every layer listed and **none checked**,
because the sheet is what the user chooses, a colour switch, and a PDF
destination beside the project. The plotter is a small PDF writer in the
application — one A4 page, paths only, no fonts, no compression — so a sheet
opens in any viewer and its content can be read with a text editor. Flashes are
filled aperture outlines, traces and polygons are stroked with their width, and
regions are filled with the even-odd rule so holes stay holes. Monochrome plots
black; colour takes the layer palette.

A printer job needs a spooler this build does not have, so the printer row is
disabled with the reason rather than pretending. The dialog goes through a
`PrintHook`, like export, so the interface still knows no writers.

Tests write a PDF and check its header, catalog, page count, xref and the stroke
operator, and that monochrome is black. Default tests 437; locale keys 1098.

## 0.0.209 — The printed PDF has content again

The plot wrote its paths as `m x y` and `l x y`; PDF wants the operands first,
`x y m`. Every path command was therefore invalid and viewers drew nothing — the
sheet came out white. The operators are in the right order now, and the sheet was
checked by rendering a test plot with `pdftoppm`: a trace, a circular flash and a
region with a hole all appear where the board puts them.

A test now rejects a path operator that precedes its coordinates. Default tests
437; locale keys 1098.

## 0.0.210 — The print sheet places the plot where the user asks

The plot was pinned to the bottom-left margin whatever the board was, because its
origin was the margin corner and nothing else. The dialog gained **Placement**:
centre (the new default) or one of the four corners of the margin box. The
placement arithmetic is a pure function of the page, the margin and the scaled
size and is tested for the centre and two corners; a rendered sheet now sits in
the middle.

Default tests 438; locale keys 1110.

## 0.0.211 — The print dialog redesigned after the reference

The dialog is now two columns like the reference: the sheet on the left, a live
preview on the right. The left column lists every layer with a checkbox, its
order number, its name and a colour swatch, plus Select all / Clear all and a
black-and-white switch. Placement is a row of buttons (centre or one of the four
corners), the sheet has portrait/landscape and a scale in percent of the fit
(100 % fills the page), and a layer can get a page of its own. The preview draws
the page, the dashed margin and the plot where it will land, with the caption
`A4, 210 × 297 mm` and a page count when the selection takes several sheets.

The PDF writer follows: landscape swaps the media box, the scale multiplies the
fit, and `separate` writes one page per layer, each fitted to its own bounds.
Multi-page output is a page tree of `Kids`, tested for `/Count 2` and the
landscape media box. A degenerate layer (a line with no height) still gets a page
instead of being skipped.

Not yet in this dialog, from the reference: tile, rotate, mirror, NC tool colours,
a real printer job and header text. Default tests 440; locale keys 1136.

## 0.0.212 — Print scale: 100 % is the real size

The dialog called its scale "percent of the fit", so 100 % meant "as large as the
page allows" — the opposite of what a CAM sheet means. 100 % is now the real size:
millimetres become points one for one, and a **Fit to sheet** button computes the
percentage that fills the margin box, rounded down to a tenth (a 100 mm board on
A4 lands near 95 %). The hint says so, the range starts at 1 %, and the preview
uses the same arithmetic as the writer.

Default tests 440; locale keys 1138.

## 0.0.213 — Audit fixes across export, print, nets and the locale test

A full audit of the recent work found nine defects. **NC Drill export** was wired
in the app but had no format row, so it could not be chosen; it is a fourth
format now and writes every drill layer, failing when the board has none instead
of reporting "0 exported". **Fit to sheet** computed a percentage the scale field
silently clamped to 400 %, so a small board could not be fitted at all; the range
now reaches 5000 %. **PDF strokes** ignored the print scale, turning traces into
hairlines at large percentages and into blobs below 100 %. The **Nets tab** is a
real table with its own footer count and it takes part in the panel search. The
**CSV writer** quotes a carriage return. The **locale test** compared four
hard-coded keys; it now compares every key of both files. The workspace subtitle
shows localised words instead of Rust `Debug` text. The PDF operand-order
regression test came back with the rewritten print test.

The roadmap and the metrics log each carried a duplicated block of 66 rows; one
copy is gone.

Default tests 440; locale keys 1140.

## 0.0.214 — DXF export: the selected layers as a 2D drawing

The DXF row in the export dialog was disabled because no writer existed. The
writer targets **DXF R12**, the dialect every CAM and CAD package reads: a header
with `AC1009` and millimetres as the unit, then `LINE` per trace segment,
`CIRCLE`-equivalent closed `POLYLINE` for aperture outlines, and closed polylines
for polygons and regions, holes included. Layer names keep the board's names with
spaces turned into underscores and cut to the 31-character R12 limit. The dialog
enables its layer checkboxes for DXF, as for Gerber, and proposes `board.dxf`.

PADS ASCII stays disabled: the repository holds no specification for it, and a
writer invented from memory would produce files that PADS rejects.

Tests cover the header, units, layer-name sanitising, the line/polyline split and
the empty selection. Default tests 444; locale keys 1140.

## 0.0.215 — Print sheet tools: rotate, mirror and tile

The dialog's sheet row now has the reference's tools: **Rotate 90°** (a button
that cycles 0/90/180/270), **Mirror** and **Tile**. Rotation and mirroring are a
point transform before the scale, so the writer and the preview agree: 90° swaps
the plot's width and height, mirroring flips the horizontal axis around the
bounds. Tile splits the plot into the pieces an A4 page holds at the chosen
scale, gives each piece a page and clips it to the margin box with a PDF `W n`
path; the preview prints the column × row count.

Tests cover the transform (90° and mirror) and a 300 mm plot tiled across two
sheets with the clip in place. Default tests 446; locale keys 1146.

## 0.0.216 — DXF import: a drawing becomes a board

`File -> Open` and the Import dialog accept `.dxf` now. The reader takes the
ASCII pair stream, reads `$INSUNITS` (inches, feet, millimetres, centimetres,
metres, millimetres otherwise) and walks the ENTITIES section: `LINE` becomes a
trace, `CIRCLE` a filled 32-sided region, `ARC` a sampled polyline, `LWPOLYLINE`
a trace or a region by its closed flag, and `SOLID` a region. Each DXF layer
becomes a board layer with its own name; `TEXT`, dimensions, inserts and splines
are skipped, because a CAM import needs shapes. A file without entities is an
error rather than an empty board.

Tests read a mixed sample, check the entity kinds and coordinates, scale a
drawing in inches (5 in becomes 127 mm) and reject an empty file. Default tests
449; locale keys 1146.

## 0.0.217 — NC Mill import: routing is a drill file that moves

The Excellon reader already knew routing — `G00` positions, `M15` lowers,
`G01` drags, `M16` lifts, and the drag becomes one capsule rather than two hits —
but the file-name recogniser did not know a mill file, so `.mill` and `.rout`
went down the Gerber path (or were not collected from a directory at all). The
recogniser accepts them now, and the Import dialog offers NC Mill as a supported
format. A mill file lands as a drill layer of routed slots.

Tested: the extension recogniser (mill, rout, outline-mill.txt, and a Gerber name
that must not match) beside the existing routed-slot test. Default tests 450;
locale keys 1146.

## 0.0.218 — The file browser redesigned

The shared browser — used by Open and by Import — followed the layer table's
language now instead of a bare list: a header of quiet uppercase columns
(`Name · Type · Size · Modified`), striped rows with a small colour square for a
folder or a file, a filled accent row for the selection, and a clickable
breadcrumb in place of a single dim path. A search field filters by name and the
**format chips** (All, Gerber, Drill, DXF, Project) cut the folder down to what
the dialog can take, so a directory of sources no longer shows its README and
pictures. The five most recent paths sit next to the filter, one click away.

Sizes read in bytes, kilobytes and megabytes; the modified stamp is UTC
(`YYYY-MM-DD HH:MM`) because the interface has no date crate. The size and date
formatting, the civil-date conversion and the extension filter are pure and
tested. The case restrictions of the browser (interface does not depend on the
parser crates) are respected: the filter keeps its own extension list.

Default tests 453; locale keys 1176.

## 0.0.219 — Browser fix: one folder button, columns that fit

The redesigned browser pushed the folder action into its own row *and* left the
old one on top, so the dialog showed "Use this folder" twice; the button lives in
the breadcrumb row now, exactly once, where the folder it acts on is named. The
`Modified` column started at 84 % of the width and the date was clipped by the
frame; columns sit at 50/66/76 % and every date reads in full. The count line
avoids plural agreement: "Folders: 16 · Files: 1".

Default tests 453; locale keys 1176.

## 0.0.220 — Browser: no format chips, path on its own row

The import dialog already chooses the format on the left, so the browser's format
chips duplicated that decision and shrank the list; they are gone, and the search
field is the only filter. The breadcrumbs moved to a row of their own: a long
path used to run under the "Use this folder" button, which sat in the same row.
The action row is now the up arrow and the folder button, and the path below it
wraps.

Default tests 452; locale keys 1166.

## 0.0.221 — Paste: free polygons turn with their aperture

The paste ring on the H5 spacer came out as a scatter of identical curved
slivers. The four openings are one `FreePoly0` macro flashed at four angles, and
the macro evaluator read an outline primitive's points but never its rotation
parameter, so every flash kept the authored orientation. Outline primitives now
turn around the macro origin; the angle is the primitive's last parameter (KiCad
repeats the first vertex before it, so the declared vertex count is not where
the angle starts). Vector lines turn both their centre and direction around the
origin as the spec asks.

The parser also removes line breaks inside a macro block before splitting
primitives, so an exporter that hard-wraps a long free polygon mid-token no
longer loses digits.

Default tests 456; locale keys 1166.

## 0.0.222 — Save and Export: a name apart from the folder, a format apart from the layers

The save dialog reused the open dialog's single path field, listed every file in
the folder and confirmed with "Choose". It is a card of its own now: the table
keeps folders and `.etchio` files, a single click chooses the destination and a
double click opens it, the name has its own field with a fixed `.etchio` (or
`.csv` for a report), recent projects are one click away, and the full target
with an overwrite warning sits above Cancel / Save. A folder can be created
inline. Enter in the name field saves; Esc closes the card.

The export dialog showed five text links, dead PADS/NC Mill buttons and 36 flat
checkboxes. Formats are cards with the shape of their output (folder or file),
including one "coming later" card instead of disabled controls. Layers are
grouped by kind with an all/partial/none header, counts and a name search; whole
board formats explain what they carry. The destination has a Browse picker on
the shared browser, a per-format hint and a summary of the file count; Export
is disabled until there is something to write.

Default tests 461; locale keys 1240.

## 0.0.223 — Drill display: pad holes, per-tool plating and the tool dock

The drill layer sat under the copper, so a through-hole pad was a solid pad and
the one thing the screen had to show — the annulus — could not be judged. The
drill pass now draws between the inner copper and the top copper, so its disc
punches through both sides. The scene indexes every hit and slot and cuts the
hole out of the top copper and top mask flashes: a pad becomes a real ring, an
NPTH opening that is exactly the drill disappears, and a slot cuts a capsule.
Everything below the drill pass is covered by the disc, so only two layers are
cut. A solid fallback is kept beside every cut pad, so hiding the drill layer
restores the pad and its `Show` toggle still hides the holes without rebuilding
a million-object scene.

Region vertices are uploaded in 96 MB chunks now instead of one buffer, so the
board-D board's 17 million triangle vertices no longer hit wgpu's 256 MB
per-buffer limit.

Excellon tools carry plating, hole class and the mill flag now. The reader takes
them from `TA.AperFunction` and `TF.FileFunction`, the writer puts the comments
back, the inspector shows tool type, plating, hole class and slot length, and
the dock has a Drill tab with diameter, hits and slots per tool. The NC-tools
report gained the slots, plating, hole class and type columns.

Default tests 474; locale keys 1274.

## 0.0.224 — Review fixes: three triangle streams, dialog guards and docs

The scene kept region triangles, outline flashes and the cut-pad fallbacks in
one buffer. Recolouring therefore painted every flash with the draw colour, and
the gated cut and fallback were both inside the normal layer range, so they were
drawn twice. The three streams are separate now (`triangles`, `flash_triangles`,
`gated_triangles`), each with its own ranges and GPU chunks: a flash follows the
flash colour, a region the draw colour, and a gated pad draws exactly one of its
two states. The drill pass moved from rank 45 to 60, between the inner and top
copper, so the cut ring shows the disc and the top mask is cut above it.

The Open dialog no longer lists recents twice. The export layer table refills a
stale selection when a board is opened while the dialog is up. A report save
creates its parent folder. Excellon mill detection looks at the file name, not
the whole path, so a folder called `mill` no longer changes a drill file. Enter
in an empty save name no longer saves, and Enter in the new-folder field creates
it. The bottom Dock's Drill tab moved to `panels/drill.rs`, taking `tables.rs`
from 997 lines to 736. README, CHANGELOG, backlog #23, the shell order and the
legacy oracle path were brought up to date.

Default tests 477; locale keys 1274.

## 0.0.225 — DFM mode shell: issue list and repair tools

The Analysis workspace is DFM now, in the mode chips and in the inspector's
eyebrow. Its left panel owns the profile run and the issue list: All, Errors,
Warnings and Info chips filter the findings, and a row selects the finding and
centres the camera. The floating DFM window opens only outside the mode, so the
list is not duplicated on top of the board.

The toolbar keeps the repair shell next to Run: Move, Delete, Pour, Undo, Redo,
Fit and the existing Add menu, which is enabled in DFM because copper, mask and
silk repairs use the same placement tools as CAM. The issue list reuses the
finding rows from the dock; the severity filter is shared with the Findings tab.
Profile creation and the net/via-specific repair tools remain for the next slice.

Default tests 478; locale keys 1286.

## 0.0.226 — DFM profiles: create, edit and keep

The profile chips were read-only built-ins. DFM now offers New profile, which
copies the current limits under a `custom-N` identifier, Edit and Delete for
custom profiles, and an editor for trace width, spacing, drill range, annular
ring, board size, mask expansion and silk width. Profiles persist in
`dfm-profiles.json` beside the layout: `Profile` serialises, `ProfileBook`
replaces by identifier and loads at start, and the run resolves the selected
profile before spawning the worker, so a custom profile is what actually runs.
The tests cover the identifier ratchet, replacement in place and a
serialise/deserialise round trip.

Default tests 481; locale keys 1320.

## 0.0.227 — DFM sketch alignment: checklist on the right, no Add flash

The DFM sketch puts Profiles and Run on the left, a Checklist on the right,
Coords below and the CAM view in the centre. The issue list moved from the left
panel to the right Checklist, with the selected finding's details below the
rows. The generic Add flash/text/polygon menu is disabled in DFM again: the tools
note says Add flash is for every mode except DFM, where repair is a separate tool
set. Move, Delete, Pour, Undo and Redo stay in the toolbar. Ctrl+F remains absent
in DFM, as that note says; the info panel still carries our field set rather than
the exact example, which is recorded for the next fidelity pass.

Default tests 481; locale keys 1322.

## 0.0.228 — Error Explorer: search, waivers and Ctrl+F

The Checklist got a search field over rule, layer and message; Ctrl+F focuses it
from anywhere in DFM. The severity filters stay, and a waived finding keeps a
check mark while the counts drop. The selected finding can be waived with a
reason; the report applies it immediately, and a fresh run re-applies the
session's waivers. DFM's right column is now the Checklist full height, as the
sketch shows; the data dock remains in the other modes. The info panel gained
Layer type and At.

Still open: waivers are session-only (no waiver file yet), and the info panel's
exact field order from `sample_of_info_panel.png` is the next fidelity pass.

Default tests 481; locale keys 1336.

## 0.0.229 — Net and via repair: the first two DFM commands

The DFM toolbar now carries Net and Via. Net writes or clears the X2 `.N`
attribute on every selected object as one undo step; a move or copy keeps it
because `Snapshot` restores attributes. Via places a through via at the selected
pad: a circle pad on every copper layer, a drill hit on the first drill layer and
a Plated/Via tool entry, all in one commit. Both commands undo and redo; the
apertures created by a via stay behind like those from Draw to flash.

The net command labels geometry; it does not re-extract connectivity. The via is
through-all, with no layer span choice yet. Both are recorded for the next slice.

Default tests 484; locale keys 1362.

## 0.0.230 — Connect nets and layer-span vias

Connect joins exactly two selected objects on one copper layer with a trace of a
chosen width: the trace is real copper, so the next netlist extraction and DFM
run see the merged net. It is one undo step and refuses mixed layers or more
than two targets. The via dialog now lists the copper layers: a through via can
carry pads on a subset, while the drill stays through the board. The trace commit
label was corrected from "add polygon" to "add trace".

Connect still joins object centres, not the nearest copper edges, and a trace
can cross another net; DFM reports that as a short. Splitting a net is still a
plain delete, not a cut at a point.

Default tests 485; locale keys 1384.

## 0.0.231 — Cutting a trace and connecting its nearest points

Cut takes the selected trace or arc, asks for a position from its start and a
gap, removes the gap and leaves two objects; undo restores the original and
truncates the appended part. Connect now joins the nearest vertices of the two
selected objects instead of their bounding-box centres, so a trace-to-trace join
starts at the copper rather than in the middle of empty space.

Cut does not yet accept a click on the board, and a region or a closed polygon
cannot be cut. Connect still joins vertices, not the nearest point on a segment.

Default tests 487; locale keys 1400.

## 0.0.232 — DFM ribbon in icons, centred in the window

DFM mode drops the text ribbon and draws its own row of fifteen line icons in
six groups: review, repair, focus, edit, history and view. Extract netlist joins
Run DFM and Checklist in the review group. Every button carries a tooltip with
its name and a one-line explanation, fills with the accent colour while its
command is active, and dims while it is disabled until a selection exists. Three
new actions focus the top copper, silkscreen or solder-mask layer, and the
checklist button reveals the findings panel and puts the cursor in its search
box. Icons are line drawings shipped as SVG, so the theme tints them and one
asset serves both palettes.

The panel is as wide as the icons plus their margins and is centred on that
width, instead of a fixed 980-point strip with empty space on both sides. The
row is measured once with an invisible sizing pass before the panel is placed,
so the panel is the right size on its first frame. Select and Pan left the row:
selecting is the default click or tap, and panning is the keyboard and the
middle button, so neither earned a button.

The width is measured once and cached: changing the interface language moves the
tooltips but not the icons, so the row cannot drift. Other modes keep the text
ribbon, and the row still needs a window wider than itself: below roughly 620
points the last groups clip instead of wrapping.

Default tests 487; locale keys 1440.

## 0.0.233 — A saved side width cannot push the checklist off its column

A layout file written by an older build can hold a side width the splitter would
never allow today — 646 points in the report that opened this entry. The app
loaded that number as-is, so the DFM checklist sat wider than its column and
started further left than the stage, which only became obvious once a DFM run
filled it with rows. Loading now clamps both side widths to the splitter's
240–560 range and rewrites the file once, and the frame loop clamps at use time
as well, so a stale width cannot outlive one launch. The stage rectangle uses
the same clamped width, so the canvas and the panels always agree.

The splitter ranges were also unified: the left stack used to allow 220–520 and
the right 240–560, and neither number was written down anywhere but the drag
handler.

Default tests 489; locale keys 1440.

## 0.0.234 — A finding grid without row breaks widened the checklist

Running DFM on the video board stretched the right-hand checklist and slid it
left, with the finding card on screen showing "Rule … Layer … Measured …
Limit" as one long line. The card used an `egui::Grid` that never called
`end_row`; egui does not wrap cells by itself, so all eight cells were laid out
in a single row about 570 points wide inside a 450-point panel. The panel is an
Area: it grew to its content, then egui constrained it to the screen and moved
it left, which is the jump that was reported. The same omission was in the
panelization summary grid.

Both grids now break their rows, so the cards are two columns and the panel
stays in its column: measured 467 points before and after a DFM run on the
video board, where the same steps used to end at 578.

Default tests 489; locale keys 1440.

## 0.0.235 — Cutting a trace where it is clicked

Cut used to need a selection and then a distance typed into the dialog. It now
takes the point from the board: with nothing cuttable held, the tool arms and
says so in the status line, the next left click on a trace opens the dialog with
the nearest point along it already filled in, and the removed gap is drawn on
the trace with a crossbar so a 0.2 mm gap is still findable at board scale. The
right button or Escape leaves the tool, Enter applies, and the gap keeps the
last value used. The dialog sits at the top right instead of the centre for the
same reason: a centred dialog covers the point it is asking about.

A click on a pad or on a region reports that a cut needs a trace or an arc and
keeps the tool armed, so the next click can still land on copper. A gap wider
than the segment under the click is refused by the editor with the reason; the
engine needs both parts to keep at least two points.

Default tests 492; locale keys 1440.

## 0.0.236 — Analysis is DFM in the code as well

The workspace has been presented as DFM since 0.0.225, but the code still called
it Analysis: the enum variant, the panel function, four translation keys and one
test name. Everything now says Dfm, so a reader cannot mistake the workspace for
a separate analysis feature. A layout saved before the rename stores
`"mode": "analysis"`; the variant keeps that as a serde alias, so the saved mode
and panel widths load and the next save writes `"dfm"`.

Default tests 492; locale keys 1440.

## 0.0.237 — The DFM panels follow the console layout

The left column now leads with the command: the profile chips with their
edit links sit above one primary Run button that carries the last run's error
and warning counts, the resolved limits are printed under it, and the netlist
is a prerequisite row with the count and an Extract link. The DFM panel title
carries the selected profile's name, so the column answers "what will run and
against what" before the user touches anything.

The checklist folds findings into one row per rule with the sum of their counts
and the worst measurement, then unfolds a rule into its findings when clicked.
The selected finding's card is pinned to the bottom of the panel and its list
scrolls above it, so choosing a row no longer moves the panel under the pointer.
The severity filters carry their counts, and the card gains a Go to action next
to Waive.

Coords is untouched and shared with every other mode: the panel language of the
new column (section labels, one primary action, link-styled secondary actions)
is what a Coords revision would follow, not a DFM-only design.

Default tests 493; locale keys 1452.

## 0.0.238 — One Coords design in every mode

The Coords card is drawn by one function for every mode, so a change here is a
change everywhere or nowhere. It now reads as a grid: the two coordinates in
large mono figures, then three rows — Snap, Zoom, Units — each starting in the
same label column so the chips and sliders line up. The grid step moved out of
the coordinate line and into the Snap row it belongs to; the same number used
to be printed twice in one card. The zoom percentage is right-aligned, so the
slider keeps its full width instead of shrinking with the digits.

The card was checked side by side in CAM and DFM after the change: same rows,
same spacing, same numbers.

Default tests 493; locale keys 1452.

## 0.0.239 — Waivers survive a restart

Accepting a finding used to last for the session: close the window and the next
run reported it again. Waivers are now written to
`~/.config/etcharion/dfm-waivers.json`, grouped by board name — the part of the
window title after the dash — so one board's accepted clearance cannot silence
the same rule on another board that happens to have a finding at the same place.
The file is read once per session, applied after every run, and the checklist
shows `1 Waived` with a Clear waivers link that forgets the board's entries and
rewrites the file.

Board identity is the title, so renaming or moving a board loses its waivers;
that is honest, since the geometry is what a waiver is about and the title is
the only stable name the window has today.

Default tests 495; locale keys 1456.

## 0.0.240 — The DFM column fills its space like the layer table

The DFM card used to end after the netlist and leave a hole between itself and
Coords, so the left column read as two unrelated blocks. It now fills the space
down to the coordinates, the way DATA LAYERS does, and the space carries the
numbers a DFM run is about: the resolved limits as a label/value table, the
netlist prerequisite, the errors, warnings and info of the last run, and the
object and layer count at the foot.

Run DFM is a field-styled button with accent text instead of a wide amber bar.
No other panel in the console has a filled call-to-action, and a lone bright
bar made the DFM column look like a different application.

Default tests 495; locale keys 1462.

## 0.0.241 — Locating a finding on the board

Clicking a finding in the checklist now takes the board to it: every layer but
the finding's own is hidden, the camera moves to the spot and closer (ten times
the fit scale), and the rule's other findings are marked with pointers — red for
errors, yellow for warnings, grey for information. The focused pointer is drawn
longer and with a ring, so it is clear which one the card describes. Esc or Show
all layers gives the hidden layers back; leaving DFM does the same.

The card's footer walks the filtered list with chevrons and a `2/9` counter, so
a rule with dozens of violations can be reviewed without returning to the list.
The pointers are painted by egui over the canvas, not by the board pass: the
overlay the GPU draws carries one colour, and an arrow measured in points keeps
its size at every zoom.

Default tests 495; locale keys 1470.

## 0.0.242 — Edge pointers and keyboard walking

A rule's other sites no longer disappear when the camera is close: a finding
outside the stage gets an arrow on the stage border, turned towards it and in
its severity colour, so the direction is visible even though the distance is
not. The border is the stage, not the window: markers under the panels would
never be seen.

Left and right arrows walk the filtered list while a finding is focused, the
same way the card's chevrons do; nudging returns as soon as the focus is left.
The board is a report at that point, not a drawing.

Default tests 496; locale keys 1470.

## 0.0.243 — The Info panel follows the reference field order

A selected object now reads in the order `sample_of_info_panel.png` shows:
type, position, pad type, net, layer, layer type, D-code, shape, size. The
pad type is derived, not invented: a flash with a drill hit under its centre is
a through-hole pad, everything else on a non-drill layer is an SMT pad. Net is
shown even when empty, with a dash, because an empty net is information too.

Side, tool, stroke, polarity, point and hole counts and the index follow below
the block the eye reads first. The Shape row carries the shape word alone; the
size it used to repeat now lives in its own Size row.

Default tests 496; locale keys 1476.

## 0.0.244 — Connecting between vertices and opening closed rings

Connect used to join the nearest *vertices* of the two objects, so two traces
running parallel a tenth of a millimetre apart were joined by a diagonal from
one end to the other. It now finds the closest points between the segments
themselves, interiors included, and starts the trace there; a single-point
object such as a pad's centre is treated as a degenerate segment. Three unit
tests cover parallel traces, crossing traces and a pad against a trace.

Cut now recognises a closed polyline: cutting it once opens the ring instead of
splitting it, so the path starts after the gap, runs round the seam and stops
before it, and the object stays one trace. Undo closes it again. A filled
region is still refused: splitting an area needs a boolean cut, not a path
split, and that is recorded in the backlog.

Default tests 500; locale keys 1476.

## 0.0.245 — Connect is a command, and it warns about what it touches

Connect needed two objects in the selection, but a plain click replaces the
selection, so the second object could only be added by arming some other
command first. It now arms itself: press Connect, pick two objects, confirm with
the right button, and the dialog opens on the pair.

The dialog also counts the other objects on the layer that the proposed trace
would touch — the ends excluded, everything else within both strokes' half
widths — and says so in the warning colour: `3 objects touched — may short
another net`. The count is recomputed when the width changes.

Default tests 500; locale keys 1478.

## 0.0.246 — Cutting a filled region along a line

A region is an area, not a path, so a cut cannot split its outline: the tool
takes two clicks that define a line, strokes that line to the gap width and
subtracts the stroke from the region with the geometry kernel. The result is
one object per remaining piece; the first keeps the object index and the rest
are appended, so undo restores the first and truncates the others. A cut that
leaves the region in one piece is refused.

The line is extended past the region's own diagonal, so two clicks inside the
region still cut it edge to edge. Selecting a region before pressing Cut fixes
the target, and both clicks then define only the line; clicking a region with
the tool already armed starts the same two-click flow. The dialog shows the
layer, the line length and the gap, and the preview draws the removed band with
its ends.

Default tests 502; locale keys 1486.

## 0.0.247 — The DFM ribbon folds, and waivers follow the board's content

The icon row used to be as wide as its fifteen icons at every window size, so a
window narrower than the row clipped the last groups. It is now measured in two
shapes: the full row, and a short row of Run, Checklist, Cut, Fit and a More
menu. The panel picks the shape that fits the available width and folds the rest
into the menu, the way the text ribbon already does; both widths are measured
with invisible sizing passes, so the switch happens on the first frame at that
size.

Waivers were filed under the board name from the window title, so renaming the
project or moving the folder lost them. They are now keyed by the board's
content signature — a hash of its layer names, which travel with the Gerbers —
and a file written by the old build is adopted into the signature on first use.
A board whose layer set changes is treated as a different board, which is the
honest reading of a waiver.

Default tests 504; locale keys 1486.

## 0.0.248 — Walking every spot inside a rule, and seeing the measured gap

A clearance row says "32 violations" but the engine only kept the worst place,
so the checklist could walk rules, not the sites inside one. Each finding now
carries its sites: the position, the measured value, and — for rules that
compare a pair — the two points that achieved the gap. The aggregation folds
them in, worst first.

Locating draws the current site with a 45-degree arrow, marks the rule's other
sites as dots (or edge arrows when they are outside the view), and draws the
measured line between the pair with its value, so `0.016 mm` is visible on the
board rather than only in the card. The card's counter switches to `3/12` for
the spots, and the chevrons and the arrow keys walk them; with one spot they
keep walking findings. The board outline stays visible in the isolated view:
it is the edge every copper-to-edge finding is measured against.

Default tests 506; locale keys 1486.

## 0.0.249 — Nets cross layers only through plated holes, and only in copper

The extractor already joined copper through drill hits across layers, but it
joined through every hit and only checked the hit against each object's
bounding box. A non-plated mounting hole therefore connected the copper on both
sides, and a hole in the corner of a bent trace — inside its box, off its
copper — invented a connection that did not exist.

A hit now joins only plated tools (unknown plating still joins: a file that
omits the attribute means plated), and the hit must land in the real shape: a
polygon test for pads and pours, the stroke width for traces and arcs. Three
tests cover a plated via joining two layers, a non-plated hole leaving them
apart, and a hole in a bent trace's box staying unconnected.

Default tests 509; locale keys 1486.

## 0.0.250 — Finding markers that do not hide what they measure

The distance label sat on top of the measured line, and at the zoom the markers
are used at it covered both the line and the arrow. The label now goes beside
the line, on the side away from the arrow, with a little air around it, and the
arrow, the pair line and its end ticks are drawn heavier and longer: a 45-degree
arrow with a 40-point stem, a 2.2-point line, 8-point ticks and a 7-point ring
at the site. The rule's other spots are dots a little larger than before.

Default tests 509; locale keys 1486.

## 0.0.251 — Copper-to-edge points at the edge it is close to

The rule measured the gap to the outline's box and reported the object's corner,
so the marker sat at a corner rather than on the edge that was too close. The
finding now carries the pair: the point on the copper edge and the point on the
outline directly across from it, with the measured gap between them. A rule
with one site and no pair (a thin trace, a drill) still marks its own position,
so every located finding has an arrow.

Default tests 509; locale keys 1486.

## 0.0.252 — Altium outputs open as a board, not as grey symbols

The board-A fixture is a straight Altium release: `GTL`/`GBL` copper,
`GTS`/`GBS` mask, `GKO` the board shape and a `TXT` NC Drill file. It opened as
five grey layers with no holes, because four things were missing.

The drill file was not recognised: `.TXT` is Altium's drill extension and only
the `M48` header says so. The tool lines carry feed and speed before the
diameter (`T1F00S00C0.300`), which the tool parser did not expect, and the file
declares `;FILE_FORMAT=4:3` with `METRIC,LZ`, so a compact number like `006738`
is 67.380 mm padded on the right, not 6.738 mm. Coordinates repeat one axis on
many lines and the parser required both, dropping 174 of the 686 holes. The
plating is declared per section (`;TYPE=PLATED` / `;TYPE=NON_PLATED`) rather
than per tool.

The layer names say nothing in the stem, so the extension now carries the
function: `GTL`/`GBL` copper, `GTS`/`GBS` mask, `GTO`/`GBO` silk, `GTP`/`GBP`
paste, `GKO` outline, `GM1` mechanical. A name that states its own function
still wins: `board-Edge_Cuts.gm1` stays an outline.

Altium's companion files (`.DRR`, `.REP`, `.EXTREP`, `.LDP`, `.RUL`, `.apr`,
`.APR_LIB`) are reports and rule exports, not artwork; opening one now says so
instead of drawing an empty layer.

The fixture loads as six layers, 3304 objects and 686 drills (the NC Drill
report says 686), extracts 66 nets and runs DFM. The Excellon and Gerber format
notes record the dialect.

Default tests 512; locale keys 1486.

## 0.0.253 — Draw a trace in DFM

Repairing a broken net sometimes means adding copper, not just joining what is
there, and the mode had no tool for it. Draw trace arms on the active copper
layer (the focus buttons choose it, a selected object overrides), takes a click
per vertex with a rubber line to the pointer, and commits on the right button or
Enter as one undo step. The width is a field in the status line, remembered
between runs; Esc leaves the tool without placing anything.

The status panel grew by ten points so the trace prompt, the width and the
confirmation hints fit without clipping.

Default tests 512; locale keys 1500.

## 0.0.254 — A report knows when the board has moved on

Repairing a trace and pressing Extract netlist and then Run DFM left the old
report on screen: the second request was dropped because the first job was
still running, and nothing said so. Jobs now queue — the second starts when the
first finishes — and the status line says it is waiting.

The report also remembers the geometry it measured. Any edit marks it stale and
the checklist says `The board changed after this run` next to a Run DFM link;
the marker clears when the new report arrives. Without that, a repaired board
looked exactly like a broken one.

Default tests 512; locale keys 1504.

## 0.0.255 — A netlist panic that killed the DFM run

Deleting two trace segments and drawing a replacement on the board-A board made
Extract netlist and Run DFM fail with `job: worker stopped without a result`,
and the old report stayed on screen. The worker had panicked: the net list
indexes its union-find arrays by *candidate position*, but the contact and
containment passes used the *object index*. The two differ as soon as a copper
layer holds an object that is not a candidate — a polygon, or anything without
bounds — and the last object's index then points one past the end.

Segments, the region index and the unions now carry the candidate slot. A
regression test puts a polygon before two touching traces, which panicked
before and joins them now. The worker also catches a panic and reports the
message in the status line instead of dying silently.

Default tests 513; locale keys 1504.

## 0.0.256 — A drawn trace has a D-code, like the traces around it

A trace added by Draw trace (and by Connect) carried no aperture: the Info panel
showed a dash for the D-code and for the shape, while a Gerber trace next to it
showed `D41 · Circle`. The stroke width was the same, but the object was not
interchangeable with its neighbours, and an export had to invent an aperture for
it.

`add_trace` now reuses a circular aperture of the same diameter if the layer has
one, and otherwise appends a new code after the highest. A drawn 0.25 mm trace
on a layer that already used `D41` reads as `D41 · Circle`, exactly like the
trace it replaced; a new width gets its own code.

Default tests 514; locale keys 1504.

## 0.0.257 — The trace being drawn shows where the pointer will land

Drawing a trace by eye was guesswork: the overlay drew a thin line in the same
colour as the selection, the snapped point was only the cursor crosshair, and
with the first point down it was hard to tell whether the next one sat on the
grid. The preview is now painted over the board in the accent colour: committed
segments solid with a node at every click, the segment under the pointer dashed,
a ring on the snapped point and the length of that segment printed beside it.

The preview moved out of the GPU overlay (one colour, one width) into the egui
painter, which is what allows the dashes and the label. The snap marker follows
the grid or object snap exactly as the click will.

Default tests 514; locale keys 1504.

## 0.0.258 — The aperture editor is a rail, a stage and a pinned footer

Opening the editor on a thermal or a D-pack pushed the action buttons out of a
560 px dialog with no scroll, the shape combo hid three of the shapes it could
build (Rounded could be loaded but never chosen), and the shape family was only
visible one at a time. Nothing said how many objects Apply would rewrite.

The window is now 956×700 with one scrolling column: the D-code and its object
count, every shape family as a tile drawn from its own outline, a Size section,
Edges only where the rectangle has them, the family's extra parameters, and the
library file folded away at the bottom. The actions are pinned under the content,
so they cannot be pushed off. A row that moved says what it was loaded as
(`← 2.600`), the section header counts moved rows, and Apply names the code and
the object count. A selected object without an aperture falls back to the layer's
first code instead of keeping the previous window's choice, and "Create a code
from this shape" defines a new D-code without going through the library
(`add_aperture_definition`, one undo step).

The preview draws the width and height as dimensions on the outline, marking a
circle as a diameter and skipping the height where there is none.

Default tests 515; locale keys 1528.

## 0.0.259 — The D-code arrows and the shape that was supposed to be gone

Two things the new editor got wrong, both reported from the screen:

The `‹` and `›` beside the D-code did nothing. They moved the state, then the
code path belonging to the combo ran afterwards and wrote the combo's local value
back, undoing the step. The combo now applies only its own choice, and the arrows
step from the state.

The "Rounded rectangle" family was back in the picker although 0.0.173 removed it
in favour of the rectangle's round corners. It is gone again; a file that still
carries the separate family opens as a rectangle with round corners and a corner
size, and its original is normalised the same way so it does not open as
"already changed".

That exposed a real export bug: a rectangle with round or chamfered corners was
written as a native `R` aperture, which has no corner styling, so a rounded pad
left as a square one. Such a rectangle now goes through the outline macro, with a
test that writes one, reads it back and checks the corners are sampled. Corner
style, corner size and mirror now also count as changes, so Apply — which used
to stay disabled when only the corner size moved — enables.

Default tests 516; locale keys 1532.

## 0.0.260 — The preview grid is uniform, and its centre is a crossing

The grid behind the shape was positioned from the panel's left edge and decided
its major lines with a `fract()` test, so a 50 px line could miss its mark and be
drawn as a faint one; every line also landed on a fractional coordinate, and a
0.6 px stroke spread over two columns reads as a doubled, broken grid. The pad
itself sat a dozen pixels off the grid's centre, so "centred" was not visible.

The grid is now indexed outward from the shape's centre in whole device pixels —
ten pixels a line, every fifth stronger — so the spacing cannot drift, nothing is
drawn twice, and the axes cross exactly at the pad's centre. The centre also
carries a slightly stronger line, which is what makes the crossing readable
against the fill.

Default tests 516; locale keys 1532.

## 0.0.261 — A library you can see, and apertures out of a Gerber

Two items that finish the aperture story. The library was write-only: the
project collected aperture items and the editor wrote one, but nothing listed
them whole, nothing deleted one, and an import replaced items without saying so.
And a plot from another tool arrives with pads this program has no shape for —
an `AM` macro — which the parser already evaluates but nothing offered.

The library manager lists every aperture with its own outline drawn beside the
name and size, deletes in one undo step, collects from the board, and imports or
exports JSON or ZIP with an "added / replaced" report. The file grew the marker
`docs/libraries.md` had promised all along, and still reads the bare list the
first version wrote; a foreign marker, an unknown version and a repeated id are
refused.

The editor's **From a Gerber…** window reads a file through the project adapter
(not the interface, which may not know formats), lists its D-codes with their
outlines and copies one exactly as a new code — macros included — or as an
editable outline when the geometry is one ring.

Underneath, the library payload became faithful: it used to keep a name and a
flat list of numbers, so a chamfered rectangle came back square, an outline lost
its points and a macro could not be stored at all. A `definition` key now holds
the whole shape; all eleven families round-trip in a test, and the old payload
still reads.

Default tests 526; locale keys 1580.

## 0.0.262 — The board's annotations: pins, nets, pad stack, centroids

The View menu carried D-code labels and nothing else, though the reference lists
five switches. The other four are here: pin numbers and net names from the
component table, the pad stack (the hole plus the outline of the pad it sits in,
for every drill hit in view) and part centroids — which used to be drawn for
every part with no way to turn them off, so the new switch is a Hide as much as
a Show.

The labels are egui text over the board: constant size in points, a plate on
every label, culled to the viewport and capped. That is the trade the DFM markers
already make; only D-codes stay in the wgpu pass, where a pan would smear them.
A unit test covers the culling, the empty net and the cap, so a dense board
cannot turn the view into a wall of text.

Compositing is not here. The reference's `view.md` lists five switches, not six,
and "whether a layer draws over or under the one beneath it" has no defined
meaning in this renderer: layers already composite by kind and blend by alpha.

Default tests 529; locale keys 1590.

## 0.0.263 — Pin numbers read at the pad centre

The numbers were 8.5 points and offset below the pin, where they read as a stray
digit beside a hole. They are 12 points now and sit on the pad's centre, on their
plate, in the board's text colour; net names moved up to thirteen points above so
the two never stack. Culling, the cap and the zoom gate are unchanged.

Default tests 529; locale keys 1590.

## 0.0.264 — The mode chips follow the work

The top bar carried six modes in the order they were built — CAM, Panel, DFM,
Aperture, Component, Stencil — beside a 2D/3D switch and a Day/Night button.
The chips are four now, in the order a job goes: **CAM → DFM → Panel → Stencil**.

Apertures and components stopped being modes. The aperture library and the parts
window open from Tools, and placing a library item decides by the item's kind
rather than by the current mode, so one command serves both. The parts window
keeps what the mode did — the placed list, the footprint library, the pin
inspector — as a window. 2D/3D moved to View, the theme lives only in
Preferences and left the command palette, and a saved layout naming an old mode
opens in CAM.

Default tests 529; locale keys 1588.

## 0.0.265 — The parts window closes

The parts window could not be closed in the build left running after 0.0.264: a
debug guard that forced it open survived the visual check, so × wrote a flag the
next frame ignored. The guard was removed before the commit, but the process on
screen was the old one. The window now also closes with Escape, like every other
floating window.

Default tests 529; locale keys 1588.

## 0.0.266 — Compositing: the stack read from the other side

`View → Compositing` chooses which layer wins an overlap. **Top layer wins** is
what the board has always done: the draw order is the stackup's rank, so the top
copper paints last. **Bottom layer wins** draws the same geometry in the reverse
order, which is how the bottom of a board is inspected without flipping the
view: the bottom mask and copper cover the top, and the drill pass sits between
them exactly as it does from above.

The order is the only thing that changes; no geometry is rebuilt, so the switch
is instant on a million-object board. `draw_rank` still puts the drill between
the inner and the top copper, and reversing moves it between the inner and the
bottom, which is the same relationship seen from the other side.

Default tests 529; locale keys 1594.

## 0.0.267 — The print dialog reaches a printer, and reports name their probes

The plot dialog wrote a PDF and offered a printer button that said "later". The
button now sends the same plot to CUPS through `lp` — the temporary file is the
form every CUPS client understands — and it only lights up when `lp` is on the
path, because a button that fails on every click is worse than one that says why.

The Reports window gained its last tab. Test points are the copper pads a probe
can land on: position, pad size, layer and the net, taken from the connectivity
pass the report runs for itself. The net column used to be impossible because the
reports crate may not reach the netlist; the window may, and it does.

The report's Print button sends the table as plain text to the same printer —
CUPS lays text out itself, so the sheet is the table and nothing else. Without
CUPS the button stays disabled.

Default tests 532; locale keys 1598.

## 0.0.268 — Info in every mode

`Panel` and `Stencil` replaced the Info panel with their summary and stopped
there: a pad picked under a panel or a stencil could not be read, though the
reference's third panel is the same in every mode. Both now draw their summary
first — instances, fiducials, V-score seams; pads, layers, the area ratio — and
then the selected object's fields underneath, so the sheet is the headline and
the pad is the follow-up. The panel is called Info rather than Inspector where
it is not the property editor, and the Stencil empty state no longer repeats
"nothing selected" above the fields that say the same thing.

`CAM` and `DFM` already had theirs: object fields and the finding card.

Default tests 532; locale keys 1598.

## 0.0.269 — The window no longer waits for the board

Opening a board read the file and built the scene and its GPU buffers on the
interface thread: the board-D board (993 714 objects, 36 layers) held the window
dark for two and a half minutes. `view` now opens the window on an empty board,
spawns a loader thread that reads the files, builds the scene and uploads its
buffers, and installs the result when it arrives. A card names the path and a
spinner keeps the window painting, and the status line says Loading.

A run with `--frames` still loads before the window, because the loaded board is
what such a run measures. One load at a time: a second request while the first
runs reports that it is busy instead of racing to replace the board.

Verified on the board-D fixture: the window is up in a second, the card shows the
path, and the board arrives fitted with its title and 993 714 objects counted.

Default tests 532; locale keys 1602.

## 0.0.270 — Save, export and print no longer freeze the window

Writing the project archive of a large board, plotting a million objects or
sending the plot to a printer all ran on the interface thread. Each now takes a
snapshot of the board and runs on a writer thread; the status line says Writing
and then the result, and a second job is refused while one holds the slot. The
project save still remembers the file and the recent list, which travel back with
the result.

Default tests 532; locale keys 1608.

## 0.0.271 — Panel mode: box the outline, and reach every setting

`panelize` understood rails, V-score, tabs, mouse bites, vents and rotation, but
the settings panel exposed five of its thirteen fields, and a board whose outline
is not rectangular was arrayed as if it were: a V-score seam between two cells met
air where the outline curved away.

The panel now sets rotation, tab width and count, mouse bites and vents as well.
A board whose border is not its own box gets a rectangular inner border around
every instance — `Panel_Inner_Border`, one closed frame per cell — so the seam
meets material along the whole edge. A rectangular board is untouched, and the
frames are skipped when V-score is off because there is no straight cut to
protect. The summary and the Info panel say how many instances were boxed; the
board-A board boxes all four of its cells.

The debug print the instance placer left in the console is gone.

Default tests 535; locale keys 1632.

## 0.0.272 — Panel mode's settings are three steps

The eleven fields were one flat list, and the result — size, seams, fiducials,
whether the outline needs boxing — appeared only after Build. The panel now runs
in the order the work does: **Array** (columns, rows, gap, rail, rotation, with
the cell size underneath), **Features** (fiducial, V-score, tabs per edge, mouse
bite, vents per rail) and **Rotation & result** with a map of the panel drawn
from the same grid the build uses. Each step folds, and its header keeps the
answer: "2×2 · gap 3 · rail 5", "2 on", "0°".

The array starts folded and folds itself again after a build, so the map is what
the panel opens on. Build and Reset are pinned under the steps; the panel was
given the height the three cards need (480 px), and the left column no longer
guesses it from a row count. The live numbers come from `measure_panel`, a new
public function that shares `measure` with `panelize`, so the panel and the build
cannot disagree.

Default tests 536; locale keys 1644.

## 0.0.273 — A panel build killed the window: a region range underflowed

Building a 2×2 panel on the board-A board closed the window with "attempt to
subtract with overflow" in `regions.rs`. `chunk_range` used `then_some`, which
evaluates its argument eagerly: a layer whose region vertices all fell below a
later chunk computed `to - start` with `to < start` even though the ranges did
not meet. One chunk was enough to hide it; the panel's four copies pushed the
region stream past the 4-million-vertex chunk size and the underflow fired.

The miss now returns before the subtraction, and a test covers a range below and
above a chunk. The panel build that found it is verified on screen.

Default tests 537; locale keys 1644.

## 0.0.274 — A built panel keeps the numbers it was built with

After Build the board *is* the panel, so `measure_panel` arrayed the array: the
header read 303.26 × 394.60 mm and every boxed cell and seam doubled, while the
Info card correctly said 145.13 × 190.80. The build now measures the source board
once and stores the result, and Panel mode shows those numbers while the build
report exists. Reset drops the frozen numbers and returns to a live preview of
whatever the board is now. A test pins the cause: measuring a built panel is
larger than the summary that produced it.

Default tests 538; locale keys 1644.

## 0.0.275 — Fiducials moved off the field and onto the rail

The marks were inset by the rail plus two diameters, which put them on the board
side of the rail — inside the field that is cut away, and on the board-A they fell
into the notch. They are now centred in the rail at three panel corners, and a
panel with no rail gets none, because there is nowhere to put them. The settings
map draws them at the same place.

Default tests 540; locale keys 1644.

## 0.0.276 — Panelization no longer runs DFM

Build opened the check window and analysed the array, and `etcharion panel`
printed a net-aware report. The rules are written for one board — spacing,
annular rings, mask webs — and the source is where they belong: DFM is run
before panelization, on the single board, and its report must not be carried
onto geometry named `layer.c0r0`.

Build now clears the old report instead of starting a new one, and the panel
command reports only the array. The check window stays closed until asked.

Default tests 540; locale keys 1644.

## 0.0.277 — The frame attaches by V-score or by tabs

Only the cells were scored, never the border, so the rail was one piece with
every board on the perimeter and nothing could break away. The specification now
carries an attachment: **V-score** scores each cell boundary and the whole array
border, **Tabs** routes the border out and leaves a bridge wherever a tab
crosses. Choosing tabs fills in a usable first tab and a mouse bite when the
fields are empty; the settings map draws the scored border or the route with its
bridges, and the result reads tabs instead of seams. A rail-less panel is not
scored on its border, because there is no border to score.

`--no-v-score` on the `panel` command is now `--tabs`; the old spelling still
works.

Default tests 541; locale keys 1650.

## 0.0.278 — Rails on all sides, on a pair, or not at all

A panel always had a rail, and it always went right round: a 5 mm frame that the
settings could not turn off on one axis. The spec now says which sides carry a
rail — all four, left and right, top and bottom, or none — and the geometry, the
V-score border, the routed tabs, the vents and the fiducials follow it. A
two-sided frame is 10 mm shorter on the other axis, scores only its two borders,
and moves its three marks onto the rails it has. The Array step gains a Rails
row (All / L/R / T/B / None), the map draws the rails that exist, and the panel
command takes `--rails all|sides|ends|none`.

Default tests 543; locale keys 1660.

## 0.0.279 — Panelization no longer duplicates the layer set

Each instance used to get its own copy of every layer, named
`board.gtl.c0r0…c1r1`: a 2x2 panel of a six-layer board arrived as 24 copper
layers instead of six, against the rule that a panel copies objects into their
own layers and never duplicates a layer. The instances now merge: each source
layer is created once with its apertures, attributes and tools, and every
instance appends its transformed objects to it. The layer panel, the export
names and the DFM layer list see the board's six layers again.

Default tests 544; locale keys 1660.

## 0.0.280 — V-score follows the board border, not the middle of the gap

The score lines ran through the centre of every gap and once around the whole
array, which is not where a board comes apart: a scribe is cut along the board
edge. Each instance is now scored around its own border — the box added for a
non-rectangular board is that border — and an edge shared by two boards is
drawn once. For a 2x2 with a gap that is 16 lines instead of 6, four per board;
the settings map draws the same rectangles.

Default tests 544; locale keys 1660.

## 0.0.281 — A bridge between two boards is placed once

Every cell drew a tab on each of its four edges, so the bridge between two
neighbours was two coincident rectangles on the `Tabs` layer and its break line
was drilled twice. The bridge is material across the gap and belongs to the
pair, not to each board: it is placed once now, from the far cell, and the
seldom-used internal tabs follow the same rule as the ones at the frame. A 2x2
with one tab per edge has 12 bridges instead of 16. The settings map shows the
bridges between the boards, not just the ones on the border, and choosing Tabs
gives the bridges a gap when the gap was zero.

Default tests 544; locale keys 1660.

## 0.0.282 — Tabs are perforated like the fab expects

The tab drilled a single row of holes at whatever pitch the diameter suggested.
The process note shows the standard bridge with two rows, one just inside each
board edge, 3 or 5 holes of 0.5 mm at a 0.75 mm pitch and a 0.25 mm web; a solid
tab has none. The build now follows that: a bridge to the frame gets one row at
the board edge, a bridge between two boards gets two, a narrow bridge drops
holes rather than drilling outside itself, and the Features step chooses None,
3 or 5. Choosing tabs starts from a 4 mm bridge, which fits five.

Default tests 545; locale keys 1668.

## 0.0.283 — Fiducials move to the field's inner edge and get a mask opening

The marks were centred in the rail, which only coincides with the rule at a 5 mm
field. A fiducial now sits 2.5 mm from the inner edge of the process field, and
the distance from the field's sides is a setting (`fiducial_margin_mm`, 5 mm by
default), so a wider field keeps the mark near the boards instead of drifting
outward. Each mark also gets a solder-mask opening on `Fiducials_Mask` (3 mm by
default), as the reference process note requires.

The result step warns when the panel falls outside the assembly envelope of
70 x 70 to 460 x 390 mm. It is a settings hint, not a DFM run: panelization
still does not start a check.

Default tests 547; locale keys 1674.

## 0.0.284 — V-score is called V-cut everywhere

The interface, the specification, the layer and the documentation used
"V-score", while the process note and the fab call the same cut "V-cut". One
term now: `FrameAttachment::VCut`, a `V-Cut` mechanical layer, the `panel-vcut`
labels and the `--tabs` command line. The internal helper is `vcut_segments`;
the count in the summary is still `seams`, because it counts lines, not a
process. The generated layer name changes, so an export made before this stage
will not match the new one by name.

Default tests 547; locale keys 1674.

## 0.0.285 — V-cut lines cross the gaps

The cut went around each board as a closed rectangle, so every line stopped at a
cell corner. With a gap that leaves the scrap strip connected to its neighbours
and to the frame: a V-cut has to run along the full board edge, through the gap
at the ends, to detach the scrap. The lines are now a grid — one per distinct
column edge and one per distinct row edge — so a 2x2 with a gap has 8 lines
instead of 16 segments, and the settings map draws the same grid.

Default tests 547; locale keys 1674.

## 0.0.286 — V-cut goes through the process fields to the panel edge

The grid crossed the gaps but stopped at the array border, so the rails stayed
one piece with every board on the perimeter. A V-cut is a straight line through
everything it separates, fields included: the lines now run from panel edge to
panel edge, cutting the top and bottom rails at every column edge and the side
rails at every row edge. The fiducial's default side offset drops to 2.5 mm so
the mark sits between the panel edge and the outer cut line instead of on it.

Default tests 548; locale keys 1674.

## 0.0.287 — A board counts its edits

A panel has to know whether the source changed after it was built, and comparing
two million-object boards is not an option. `SharedBoard` now carries a
revision that every mutable access bumps: the panel stores the revision it was
built from, and a mismatch marks it stale. Copy-on-write is unchanged.

Default tests 549; locale keys 1674.

## 0.0.288 — The source and the panel are separate documents

Building a panel replaced the shell's board, so CAM, DFM and Panel were forced
to look at the same flattened array, DFM had to skip the panel and the frozen
metrics existed to hide the replacement. The shell now holds two documents: the
source and the last panel build. CAM, DFM and Stencil show the source; Panel
shows its own board. Building parks the source and brings the panel in front,
and switching back parks the panel and returns the source unchanged. The panel
remembers the source revision and the specification it was built from, so a
change in either marks it stale in the result step. Each document keeps its own
camera; the scene is rebuilt when a document comes in front, so a parked
document costs no render work.

Default tests 549; locale keys 1678.

## 0.0.289 — Stencil chooses the board or the panel

Stencil generated paste on whatever board the shell had in front, which after a
panel build was the array. Its left panel now carries a Target switch: **Board**
(the source, the default) or **Panel** when a panel exists. The choice brings
that document in front, so the render, the layer list and the paste layers all
belong to the same document; paste generated into the panel is not recorded in
the source history, because the panel is derived. A stale panel is called out
above the settings.

Default tests 549; locale keys 1684.

## 0.0.290 — Panel settings survive a restart

`PanelSpec` lived only in the shell, so closing the window lost the array, the
rail choice, the attachment and the fiducial offsets. It is part of `Layout`
now, loaded with the window and written back when the layout is saved; a
workspace carries its own copy. Opening another board keeps the settings — they
describe how the user panels, not the board — while the built panel is still
rebuilt from the new source.

Default tests 549; locale keys 1684.

## 0.0.291 — Parked views keep their geometry while it is worth it

Switching back to a document rebuilt its scene and picking tree even when
nothing had changed. A parked view now keeps its scene, picking tree, layer rows
and camera. The source is always kept; a panel is kept only up to 500 000
objects, because a four-instance copy of a large board costs more memory than a
switch is worth and rebuilds on return. GPU buffers still exist only for the
document in front, so a parked view costs no render work.

Default tests 549; locale keys 1684.

## 0.0.292 — The backlog is reconciled with the code, and the order is written down

The backlog still described panel settings and the DFM mode as missing, listed
#24, #28 and #29 as open after they had landed, and knew nothing about the
document/view split, the Stencil target or the layout-persisted PanelSpec.
The private status page is the audit: what is in the code, what is really left, which
backlog rows are historical, and the order the maintainer approved — Stencil
tail, Preferences, panel follow-ups, aperture recognition, help and polish,
PADS when a sample arrives. The backlog points at it and its order list is the
new one. No code changed.

Default tests 549; locale keys 1684.

## 0.0.293 — Stencil shows only its four layers

Stencil mode drew and listed the whole board stack. It now shows Top, Bottom,
Paste Mask Top and Paste Mask Bottom — in the canvas, the picking and snapping
flags, the Stencil layer list and the Selection filter. The layer list moved
into the Stencil column under the settings, which takes the column down to
Coords; before Generate paste it has the two copper sides, after it the two
paste masks appear beside them.

Default tests 549; locale keys 1684.

## 0.0.294 — Expansion can be set per aperture

Every pad grew by the one global expansion, which is wrong as soon as a board
has a fine-pitch part next to a coarse one. `generate_paste_with` takes a map of
(copper layer, D-code) to expansion; `generate_paste` keeps the global default.
The Stencil panel lists the apertures of the two copper sides in a folded
Apertures section: a checked row gets its own value, an unchecked one says which
default it follows. The map is per document and is cleared when the document
changes, because the layer indices belong to that board.

Default tests 550; locale keys 1688.

## 0.0.295 — Stencil reaches the aperture tools and the library

Stencil's toolbar had only Generate paste, Save recipe and Fit, so an aperture
could not be created or edited without leaving the mode. The row now carries New
aperture, Aperture library, Collect and Apply as well: the editor opens on the
selected paste layer, Collect fills the project library from the board and Apply
places the selected library shape on the active layer. The aperture library is
the library the rest of the program uses; no separate stencil-only preset pack is
introduced.

Default tests 550; locale keys 1688.

## 0.0.296 — Stencil gets its toolbar, a safe default and a paste editor

Three things the reference screenshots made clear. The Stencil toolbar now
carries Generate paste, New aperture, Aperture library, Collect, Apply, Save
recipe, Fit and D-code labels as SVG icons in the DFM style; the left panel keeps
only the settings and the layer list, without the Generate and Save buttons and
without a More menu. The global expansion starts at 0.00 mm, so paste is the size
of the pad until the user asks for a change, instead of every opening growing by
0.1 mm. And New aperture opens a paste editor: source pad, target paste layer,
scope (this pad or every pad with the aperture), shape and dimensions, symmetric
or per-side compensation, a preview and Apply. The source is a copper pad; the
footprint and library-item scopes from the photographs are the next step.

Default tests 550; locale keys 1750.

## 0.0.297 — Ctrl+click extends the selection everywhere

A click replaced the selection and only a rubber band could collect several
objects. A Ctrl+click (Shift works too) now adds the object under the pointer or
removes it when it is already selected; a miss on bare board leaves the set
alone. Ctrl+drag adds its area to the same set. The modifiers are read from the
pointer press event, so a fast release and a synthetic pointer keep the bit that
the live keyboard state can lose by the time the click is processed.

Default tests 550; locale keys 1750.

## 0.0.298 — Stencil's toolbar holds only Stencil's tools

The mode row still began with Select, Pan, Measure and the STENCIL label, none of
which belong to the Stencil tool list the More menu used to hold. The row is now
only the eight action icons; the mode is named in the top bar, and Select is the
default tool on entry. Pan and Measure are not offered in this mode.

Default tests 550; locale keys 1750.

## 0.0.299 — Every toolbar is content sized and centred

DFM measured its icon row and centred the strip; the other modes used a fixed
width, so a Stencil toolbar with eight icons sat at the left of a full-width
frame. The whole toolbar is now measured with the same code that draws it —
without the right-side status — and the strip is as wide as its content and
centred. The old toolbar-width preference only caps a long ribbon.

Default tests 550; locale keys 1750.

## 0.0.300 — Stencil closes its five open items

The paste editor now has the reference's three sources — graphic pattern,
footprint and library item — with the footprint pair/quad views, four creation
modes (change shape, offset, scale, heel and toe), the library presets (circle,
rectangle, rounded, obround, inverted home plate, thermal, D-pack), a named new
paste layer, and editing of an existing paste opening instead of only adding one.
Recipes carry their per-aperture expansions by layer name and D-code and restore
them on selection. Generate paste records the replaced layers so Undo restores
them when they sat at the tail, and Stencil Info lists the pads below the release
threshold with a click to centre the camera; the board marks them with rings.
Building a panel warns that paste made on the panel is lost when it is rebuilt.

Default tests 551; locale keys 1792.

## 0.0.301 — The paste editor waits for the pad that is chosen after it opens

The window marked itself seeded before it had a source, so opening it on an empty
selection and then clicking a copper pad left the fields at their defaults. It
marks the seed only after a pad or a paste opening was actually read.

Default tests 551; locale keys 1792.

## 0.0.302 — The paste editor seeds the pad's shape, not always a rectangle

A circular pad opened the editor with a rectangle of the right diameter. The
source shape now maps to the editor shape in both the copper and the existing
paste paths.

Default tests 551; locale keys 1792.

## 0.0.303 — The paste preview centres the opening on the pad

The preview mapped aperture points as if every shape started at the origin, so a
rectangle hung in the upper-left corner and a home plate could leave the box.
It now takes the combined box of the source pad and the opening, centres both,
and draws the pad outline in grey behind the amber opening.

Default tests 551; locale keys 1798.

## 0.0.304 — The paste editor becomes the three-column variant

The window from the mockup variant C: source and pads on the left, a large
pad-versus-opening preview in the middle, form and compensation on the right,
with Reset and Apply to paste in the footer on the right, Reset first and Apply
last. The window has a fixed 1080×620 size, so the title and footer stay on
screen.

Default tests 551; locale keys 1792.

## 0.0.305 — The paste editor follows the three-column mockup

The window is laid out as the C mockup: a SOURCE column with selection and pad
cards, a PREVIEW column with the large pad-versus-opening drawing and a SIZES
card, and a narrower PATTERN and COMPENSATION column, all as bordered cards with
uppercase headings. Creation is a combo box, the read-only numbers sit in field
boxes, and Reset and Apply to paste stay on the right, Reset first.

Default tests 551; locale keys 1806.

## 0.0.306 — The paste editor matches the C mockup line for line

The columns now follow the mockup: a bare SOURCE column with the layer and
D-code row, selection and pads chips and the SELECTED PAD card holding the shape
summary and the target line; a single PREVIEW card that fills the middle column
and holds the drawing, Pad and Opening rows and the legend; PATTERN and
COMPENSATION cards on the right with labelled field rows. The window is
980×650, the title and footer stay on screen, and Reset/Apply remain on the
right as requested, Reset first.

Default tests 551; locale keys 1808.

## 0.0.307 — The paste editor reads like the mockup, not a form

The layout was right but the drawing was a default egui stack: 9–10 px text,
controls with no field rhythm, and a target combo that read as two checkboxes.
The window now has its own 13 px header with a single close mark, 11.5 px body
text, 24 px control height, field rows with a rule under each value, a carded
source column with the shape summary and a small target menu, a single full-height
preview card, and pattern/compensation cards whose labels and values line up.
The footer keeps Reset and Apply on the right, as requested.

Default tests 551; locale keys 1808.

## 0.0.308 — The paste editor is the C mockup, not a near miss

The window was rebuilt inside a plain foreground area at exactly 980×650: a
44 px header, a 58 px footer, 16 px body padding and 18 px column gaps. Each
control now paints the mockup's measurements instead of using egui defaults:
9 px letter-spaced uppercase section labels, 28 px field rows, 24 px boxed
monospace values, 25 px amber chips, 7 px cards and a 190 px preview well. The
source column carries the Russian labels and the plain `F.Paste → новый слой`
line, the centre is one tall preview card, and the right column has the shape
and compensation cards with `Symm.`/`Asymm.`. Reset and Apply stay on the right,
Reset first, as requested. A scrim dims the board behind the modal.

Default tests 553; locale keys 1870.

## 0.0.309 — Pair X/Y follows the pads the user selected

The show mode filtered only a footprint around the primary pad, so two pads
picked by hand collapsed to one and Pair Y looked empty. The editor now reads
the whole selection, keeps every flash on the source layer, falls back to the
part only when the set is too small, and uses the same set for the preview and
for Apply — a pair writes two openings. `paste_source` also finds a pad in the
set when the last pick was a copper pour, so the window no longer opens empty.

The preview is the aperture editor's: a grid anchored on the shape, the pad as
a violet dashed ghost, the opening filled amber, width and height dimensions
around the group, and the `dashed: as loaded` caption. A pair keeps the
dimension lines outside the whole group while the labels stay the aperture's
own size.

Default tests 557; locale keys 1868.

## 0.0.310 — Selected paste openings preview again

Seeding from a paste opening left `paste_source` empty, so the preview only
drew the grid and the Pad row showed a dash. The editor now asks for the source
flash — a selected paste opening first, then a copper pad — for the seed, the
show set, the target side and the preview. A pair of selected openings is drawn
as two dashed ghosts and two amber openings, and Apply rebinds both in place
instead of writing a second copy at the same point. The Pad row shows the
source object's size.

Default tests 557; locale keys 1868.

## 0.0.311 — All with aperture means all similar openings

Generated paste gave every pad its own D-code, so "All with aperture" could only
reach the one opening the editor was seeded from. Paste generation now reuses a
D-code for an identical shape, the editor reuses an existing aperture when it
writes a new opening, and "All with aperture" matches every aperture on the
layer with the same shape, including files that already hold one code per
opening. Tests pin both the shared D-code and the shape match.

Default tests 559; locale keys 1868.

## 0.0.312 — The aperture filter can make the selection

The Apertures tab now has a "Select checked" action: it selects every visible
object whose D-code is enabled and whose layer passes the layer filter, giving
the Edit commands a set to rotate, mirror or delete without clicking each
opening. Edit commands also skip objects outside the current filter, so a
selection made before an aperture was switched off cannot be changed by
accident.

Default tests 560; locale keys 1872.

## 0.0.313 — Select or clear every aperture at once

The Apertures tab now pairs "Select checked" with "Select all" and "Clear
selected": the first checks every D-code, the second unchecks them all and drops
the selection that no longer passes the filter. A whole layer class can be
narrowed or restored in one click before an Edit command.

Default tests 560; locale keys 1880.

## 0.0.314 — Offset and heel/toe use the pad as their base

Offset now starts from the pad's own size and lets the compensation grow and
move the opening; the fields show that base read-only, so they cannot drift
from the preview. Heel and toe run along the pad's long axis, with half the
difference as the centre shift. The preview draws the shift, and the centre
well is taller. An in-place edit moves the objects by the difference from the
last applied shift, so applying twice does not accumulate.

Default tests 564; locale keys 1880.

## 0.0.315 — The preview is centred and the pad keeps its size

The aperture editor's 14 px left offset made a single pad sit left of centre;
the stencil preview now centres the drawn extent and reserves equal margins.
The dimension labels no longer paint a plate over the grid, so the grid stays
continuous around a pair. The visual five percent inset is gone: the dashed pad
and the opening are drawn at the same size, with the violet dashes over the
amber edge when they coincide.

Default tests 562; locale keys 1880.

## 0.0.316 — Preferences gain Common and Typography

Common sets the recent-file limit and the default project folder. The limit now
feeds the recent list instead of a hard-coded five, and the folder replaces the
built-in `~/Documents/Etcharion/Projects` root when it is not empty. Typography
is an interface scale stored in `Layout` and applied as the egui zoom factor,
from 0.80 to 1.40 with a 100% reset.

Default tests 565; locale keys 1900.

## 0.0.317 — The interface scale is stepped, not dragged

Changing the egui zoom while dragging a slider moved the slider under the
pointer, so the value jumped between the ends. The slider is replaced by − / +
steps, a percentage readout and the 85/100/115/130 presets; a click applies the
scale and nothing is being dragged while the layout resizes.

Default tests 565; locale keys 1904.

## 0.0.318 — Shortcuts become a table the user can edit

The resolver now evaluates the binding table plus
`Layout.shortcut_overrides` instead of a chain of `if`s. Preferences lists
every binding, marks malformed entries and duplicate key specs, and can reset
the table. The reference also gained the Aperture editor and Tab/Shift+Tab
rows, which the resolver handled but the table did not list.

Default tests 568; locale keys 1914.

## 0.0.319 — A shortcut is recorded, not typed

Typing a spec recorded the character the layout produced: under the Cyrillic
layout a press of the physical `G` key arrived as `п` and parsed as a bad key.
A row now arms on click and stores the next key press, modifiers included, with
`Esc` cancelling and no shortcut firing while the table is listening. The list
also collapsed behind a disclosure and stopped growing inside the window
scroll, which had made every section below it unreachable.

Default tests 572; locale keys 1922.

## 0.0.320 — Layer colours become editable defaults

`LayerColors::default_for` only ever branched on the kind and, for copper, the
side, so the 44 types share 10 colour sets. Those sets are now a `ColourSlot`
with a stable name, and Preferences edits one row per set. An edit repaints the
layers that still show the old colour, a row reset and the section reset put
them back, and `Apply to board` forces every stored set, including layers
coloured by hand. Stored sets live in `Layout.layer_defaults`.

Default tests 576; locale keys 1958.

## 0.0.321 — The panel refuses every edit

Undo and Redo were guarded in the toolbar and the Edit menu but not on the
keyboard, so Ctrl+Z while the panel was in front ran the source's history over
the derived board. One `panel_read_only` now answers for every command that
writes the board: shortcuts, delete/rotate/mirror/nudge, pending commands, the
move drag, the four drawing tools, the layer panel, the inspector fields, the
library and the repair dialogs. `Tool::edits_board` keeps the edit tools from
opening at all, switching to the panel closes the dialogs that were open, and a
`PANEL · READ-ONLY` chip in the top bar returns to the source on a click.

Default tests 578; locale keys 1960.

## 0.0.322 — The Stencil target survives a restart

`StencilTarget` is stored in `Layout` as a preference. The panel is not saved,
so the preference resolves to the source until a build exists again, and a
build applies it: a session that worked on the panel comes back to the panel
once it is rebuilt. The `has_panel` test also stopped calling a panel that is in
front "missing", which had made the target row disable itself right after a
build and had sent Stencil back to the source.

Default tests 580; locale keys 1960.

## 0.0.323 — The panel warns about fiducials and proportions

`panel_warnings` compares every fiducial's distance to the nearest instance edge
and to the panel edge with the 2.5 mm radius of the 5 mm clear area the process
note asks for, and the panel's long-over-short ratio with 3:2. The ratio
tolerance is a setting in the array step, 15% by default and stored in `Layout`.
The result step lists the warnings in the warning colour, beside the size and
stale hints it already had.

Default tests 584; locale keys 1966.

## 0.0.324 — Mixed separation: scored boards in a routed frame

`FrameAttachment::Mixed` scores the internal seams with V-cut and routes the
array border with tabs, the split the Rezonit note asks for. The scorer skips
the field border so it cannot cut the frame free of its bridges, boxing still
runs because a non-rectangular board needs a straight edge to score, and the
metrics and the map show both kinds. The attachment row is now a dropdown: a
third chip did not fit the 300-point column and its hit area sat on the edge of
the scroll viewport.

Default tests 586; locale keys 1970.

## 0.0.325 — A rotated panel turns its pads' apertures

`place_instances` rotated a board's points and left its apertures alone, so a
flash kept its original angle: after a quarter turn a rectangular pad's mask
opening still pointed the old way and drifted off the copper it belongs to,
which reads as the mask being shifted or doubled. `ApertureShape::rotated` and
`MacroShape::rotated` turn every shape that has an angle or a point list, and
the panel rotates each layer's aperture table once, because every instance
shares it.

Default tests 591; locale keys 1970.

## 0.0.326 — Paste openings keep their pad's angle

`grow` reset a rectangle or obround opening to zero rotation, so generating
paste on a rotated panel gave every opening the pad's size but not its angle:
the copper left through an opening that pointed the old way. The opening now
inherits the pad's rotation, and the test covers the whole path — panelize at
90°, generate paste, read the opening's angle back.

Default tests 593; locale keys 1970.

## 0.0.327 — Aperture recognition finds the pad inside an outline

`recognise` fits a standard shape to an imported outline and reports how much
of the tolerance the fit used: circle, rotated rectangle, rounded rectangle,
obround, regular polygon, all measured against the sampled outline both ways so
a hexagon is not mistaken for a circle. An outline that is not a standard pad,
or one drawn away from the flash origin (replacing it would move the copper), is
left alone. The window scans the active layer, the visible layers or the board,
lists what it would replace, and applies the lot as one undo step. The import
window grew the matching action: a macro that is really a rounded pad can be
added as that shape, which is what keeps it editable afterwards.

Default tests 603; locale keys 2012.

## 0.0.328 — Help becomes walkthroughs with pictures

The single scrolling page is now a topic list beside one walkthrough: eight
topics, four numbered steps each, a search that matches titles, keywords and the
steps themselves, and a diagram per topic drawn with the same painter as the
board so it cannot go stale like a screenshot. The mode panels grew a "?" that
opens their topic, and Shift+F1 still hands over to the generated shortcut
reference.

Default tests 610; locale keys 2114.

## 0.0.329 — Help documents every window, and the pictures move

Fourteen topics in three groups cover the window itself, layers and picking, the
edit commands and their dialogs, apertures, panel, stencil, DFM, reports, files,
origins, preferences, the keyboard and the known limits. Every page says what it
is for in one line, lists four or five steps, and names the windows involved
with a purpose each. The diagrams are now loops: the cursor walks the board,
cells land and seams are scored, paste openings grow and settle, the repair
sweeps the trace, and the chips light up in turn — a demonstration rather than a
still, with no binary assets to go stale.

Default tests 611; locale keys 2324.

## 0.0.330 — Help says what to watch, and shows recognition

Every diagram now carries a one-line caption under it, so a loop that moves is
not a puzzle: "an imported outline is fitted to a standard shape", "board cells
land first, then the seams are scored". The apertures picture was rebuilt around
that sentence — a rough outline, a scan line, the standard shape fading in under
it and a tick when the fit is accepted — instead of a ring walking across a row
of shapes.

Default tests 611; locale keys 2352.

## 0.0.331 — The language switches where you can see it

A single chip in the top bar names the language it switches to: RU while the
interface is English, EN while it is Russian. The choice is stored in `Layout`
and reloaded on the next start, so a language picked once stays picked; the
command line only seeds the first run. The Help topic list also stops centring
its labels: each row is a button sized to its text, which lines every title up
with the group heading above it.

Default tests 612; locale keys 2354.

## 0.0.332 — The Russian help text is written, not translated

The help pages read as calques: "Колесо масштабирует у курсора", "Ремонт живёт
в Tools", "правда о том, что на плате". All 151 Russian strings of the help
section were rewritten as Russian rather than as English with Russian words.
The language switch also left the top bar: it is a row in Preferences >
Appearance now, where the rest of the interface settings live.

Default tests 612; locale keys 2354.

## 0.0.333 — The help page switches language where it is read

`EN | RU` sits beside the search field in the Help window, so a page can be read
in the other language without leaving it; the same chips are shared with any
other place that offers a switch, and they refuse to report the language that is
already current. Preferences keeps the full names, where room is not an issue.

Default tests 614; locale keys 2354.

## 0.0.334 — Thermal and home plate are back in the picker

They left the editor's shape list in 0.0.174 and only the model kept them. The
tile list is now `ShapeChoice::ALL`, so the two families cannot fall out of it
again, and the grid is three columns rather than four: nine tiles make a square
block, each tile is wide enough for a two-word label, and "Home plate" is no
longer shortened to its first word. The test draws every tile's picture. Russian
names the thermal relief "Тепловой контакт" with "Перемычки" instead of calque
"спицы", and the home plate "Пластина с вырезом".

Default tests 615; locale keys 2354.

## 0.0.335 — The review debt is re-audited before it is paid

The list was recorded after 0.0.224 and had drifted. DFM waivers are filed in
`waiver_book.json` by board content now, and `cargo machete` is installed and
runs in CI, so both leave the list. What remains is sharper: four UI-thread calls
(report save and print, the folder listing, the Gerber read behind aperture
import), 14 long functions and five files within 30 lines of the limit, the
region and Excellon tails, the opt-in snapshot and unused-key gates. board-D
performance stays deliberately deferred.

Default tests 615; locale keys 2354.

## 0.0.336 — Two drill tools of one size stay two tools

The Excellon writer numbered tools by diameter alone. A plated via and a
non-plated component hole of the same size therefore shared one T number, and
one of the two `TA.AperFunction` hints disappeared on write. The tool key now
carries plating, hole class and drill kind alongside the diameter; codes that
agree on all of it still share a tool, and ordering is still by diameter first.
A test writes two 1.000 mm tools with different plating and reads both back.

Default tests 616; locale keys 2354.

## 0.0.337 — A drilled pour gets its hole

A copper pour under a drill kept its copper: flashes were cut by the drill index
when the scene was built, but the region branch only used holes stored on the
object. The region branch now asks the same index for holes that sit fully inside
the pour and subtracts them; a hole that covers the pour whole removes it, as an
NPTH opening removes a flash. A hole crossing the edge is left alone, the same way
a flash leaves it alone. A test pours a square over one drill and checks the
triangulation grew without a failed region.

Default tests 617; locale keys 2354.

## 0.0.338 — File work leaves the render thread

The report write, the print, the folder listing and the Gerber read behind the
aperture import all ran in the frame that asked for them. They now run on their
own threads: `jobs::Io` holds one file task at a time and reports through a
channel, the report window sends the CSV text and `lp` to it, and the import
window applies a read only if the path field still names the same file. The
browser keeps the last listing per folder and asks a worker for the next one, so
a network or removable folder no longer freezes the interface. Tests cover the
listing filter and that hidden files stay out.

Default tests 619; locale keys 2358.

## 0.0.339 — The export keeps the path you typed; the folder stays in bounds

Clicking another format card used to throw the destination away and start again
from the project folder. It now keeps the directory and changes only the part the
new format owns: a folder format keeps the folder, a file format keeps the stem
and swaps the extension, and a file-to-folder move keeps the file's folder. The
new-folder field is one path component: `/`, `\` and `..` are refused with a
message instead of creating something outside the folder on screen. A test covers
each switch and the name check.

Default tests 621; locale keys 2360.

## 0.0.340 — One vertex upload for the board and its pours

`regions::upload` was a byte-for-byte copy of `board_gpu::upload`; the region pass
now calls the board one. Two uploads that must agree cannot drift apart if there
is only one.

Default tests 621; locale keys 2360.

## 0.0.341 — The locale gate reports keys nothing reads

`i18n-check` kept the languages on one key set but never asked whether a key
reached the interface. It now scans every Rust source for the quoted key, with
one declared exception for `theme-{}`, and compares the result with
`xtask/i18n-baseline.txt`: a new unused key fails, and a baselined key that is
read again must leave the file. The first run found 88 leftovers; the 35 stale
`stencil-paste-*` keys from the reverted inline design are gone, and the other 53
sit in the baseline until they are either wired up or removed.

Default tests 623; locale keys 2290.

## 0.0.342 — `netlist::extract` says what it does, in four parts

The 162-line function was one loop that collected copper, indexed segments,
unioned contacts, indexed pours, unioned containment and numbered nets. It is now
`candidates_on`, `join_touching`, `join_contained` and `group_nets`, with `extract`
29 lines of sequence. No behaviour change: the netlist tests pass untouched, and
the style baseline loses its entry instead of gaining a smaller number.

Default tests 623; locale keys 2290.

## 0.0.343 — The IPC-2581 parser handlers name what they handle

`empty` (125 lines) and `end` (126) were two match blocks that destructured the
whole state to keep short field names. Each arm now has a method of its own —
`empty_primitive`, `empty_point`, `end_pad`, `end_polygon`, `end_line` — and the
handlers are 15 and 13 lines of dispatch. No behaviour change: the parser tests
pass untouched.

Default tests 623; locale keys 2290.

## 0.0.344 — `inspect testpoints` parses, writes and prints separately

The command mixed flag parsing, the net lookup, CSV output, JSON output and the
20-line table in one body. It is now `parse_testpoint_args`, `write_testpoint_csv`,
`print_testpoint_json` and `print_testpoint_table`, with `testpoints` 30 lines of
sequence. The printed text and exit codes are unchanged.

Default tests 623; locale keys 2290.

## 0.0.345 — `render pick` parses, probes and prints separately

The command mixed four flags, the board-centre fallback, the timing loop and the
hit line. It is now `parse_pick_args`, `pick_point` and `print_pick_hit`, with
`pick` 53 lines of sequence. Output and exit codes are unchanged.

Default tests 623; locale keys 2290.

## 0.0.346 — `render edit` is a sequence of named steps

The 229-line command parsed seven flags, picked a target with a fallback to the
first flash, ran three operations, checked undo/redo and wrote the board. It is
now `parse_edit_args`, `edit_target`, `apply_edits` and `report_history`, with
`edit` 62 lines of sequence. Output and exit codes are unchanged.

Default tests 623; locale keys 2290.

## 0.0.347 — The ODB++ writer is one function per file

`write` (182 lines) created the tree, wrote the matrix, every layer's features,
the net names and both component files. It is now `write_matrix`, `write_layer`,
`write_components` and `write_component`, with `write` 19 lines of sequence and
one `io` helper replacing twelve copies of the same error mapping. The writer
tests pass untouched.

Default tests 623; locale keys 2290.

## 0.0.348 — The IPC-2581 writer is one function per section

`to_string` (136 lines) wrote the header, the layer list, the primitive and
line-width dictionaries, every component marker and every layer feature. It is
now `write_layer_list`, `write_standard_dictionary`, `write_component_marker`,
`line_widths`, `write_layer_features` and `write_region_feature`, with
`to_string` 13 lines of sequence. The parser tests and the round trip pass
untouched.

Default tests 623; locale keys 2290.

## 0.0.349 — `BoardGpu::new` builds pipelines and uploads a scene, separately

The 159-line constructor wrote the vertex attributes for three pipelines inline,
built them and uploaded three buffers. The attribute tables are constants now,
and `build_pipelines` and `upload_scene` do the two halves; `new` is 55 lines of
setup and field initialisation. No behaviour change.

Default tests 623; locale keys 2290.

## 0.0.350 — `convert boolean` parses, loads sides and prints separately

The 152-line command parsed four flags, loaded both boards, picked the layers,
collected their rings, ran the boolean and printed two report formats. It is now
`parse_boolean_args`, `pick_layer`, `load_boolean_sides`, `layer_rings`,
`compound_area` and `print_boolean_report`, with `boolean_between` 41 lines of
sequence. Output and exit codes are unchanged.

Default tests 623; locale keys 2290.

## 0.0.351 — `net dfm` parses, runs and reports separately

The 142-line command parsed six flags, built the profile, extracted nets, ran the
report, applied waivers and printed JSON, Markdown or a file. It is now
`parse_dfm_args`, `dfm_text` and `emit_dfm`, with `dfm` 54 lines of sequence. The
exit code still says whether any error finding survived.

Default tests 623; locale keys 2290.

## 0.0.352 — Pour spacing checks each layer with one helper

`check_region_spacing` (148 lines) built the layer index, walked every pad and
trace against it and then every pour pair, with the net and limit checks repeated
in both loops. It is now a short layer loop over a `PourSpacing` value whose
`against_copper`, `between_pours`, `same_net` and `finding` methods carry the
shared rules. The DFM tests pass untouched.

Default tests 623; locale keys 2290.

## 0.0.353 — Recipe steps are one function each

`job::run` nested every operation inside one match, and the export branch added
two more levels; the depth reached 8. The loop now calls `run_step`, which
dispatches to `dfm_step`, `pour_step`, `panel_step`, `netlist_step` and
`export_step`; each is a straight match arm, and the deepest of them is two.
`run` is depth 4. The recipe tests pass untouched.

Default tests 623; locale keys 2290.

## 0.0.354 — Every drill tool can be shown on its own

The drill dock listed its tools but could only hide the whole layer. Each row now
carries a Show toggle, keyed by layer name and D-code; a toggle rebuilds the
scene without that tool's hits and slots, and the picker, the cycle and object
snapping ignore it too. The key is the layer name, so a tool stays hidden across
a project reload instead of pointing at whatever took its index. A scene test
builds two drill tools, hides one and checks that one flash is left.

Default tests 624; locale keys 2290.

## 0.0.355 — Review debt #51 is closed

What is done: file work left the UI thread, the Excellon merge, region pours and
the drill Show landed, the export path and folder names were bounded, the
duplicate upload is gone, the unused-key gate exists, every long function but one
was split, and the recipe step depth is 4. What is deliberately left: `Shell::new`
stays at 135 lines because its literal is one line per state field and splitting
it would scatter the shell's state; snapshots still need a GPU runner and are
stale, so they stay opt-in; five files sit within 30 lines of the size limit and
are watched, not split; the board-D timings stay deferred.

Default tests 624; locale keys 2290.

## 0.0.356 — DFM acceptance: the mode runs the real board

The acceptance pass used the board-A fixture. `dfm` loaded it, ran the built-in
`jlcpcb` profile with nets, and reported 35 findings in 3.9 s, with the exit code
following the error count. The profile book and the per-board waiver book keep
their round-trip tests, the repair tools (Move, Delete, Pour, Undo, Cut, Net,
Connect, Via) write the same board CAM sees, and the checklist filters, search and
waivers are the 0.0.225–0.248 shell. Nothing in the mode needed a fix, so #42
closes with this run as its evidence.

Default tests 624; locale keys 2290.

## 0.0.357 — Hidden drill tools do not follow a project

The Show toggles are keyed by layer name, so a new board with a layer of the same
name would inherit the old board's hidden tools: the dock would draw them
unchecked while the scene, built without the filter on load, still showed them.
Installing a board clears the set.

Default tests 624; locale keys 2290.

## 0.0.358 — The Russian chrome and CAM panels read as Russian

Sixty-eight strings of the top bar, the CAM panels and the dialogs they open were
rewritten. The jargon and the calques that survived the Help pass are gone: flash
became a pad, footprint became a посадка, net is a chain everywhere, findings are
находки, a waiver is исключение, and the stackup is a stack of layers. Two labels
were also wrong in English — the stencil thickness row said only "Stencil" — and
are corrected in both locales.

Default tests 624; locale keys 2290.

## 0.0.359 — Counts agree with the number beside them

`tr` had no plural form, so the toolbar wrote "1 слои" and "5 слоя", the drill
footer "1 инструмент" and "1 отверстия", and the tables "1 апертуры" or "1 цепи".
`Localizer::tr_count` formats a Fluent message with `$count`; the Russian resource
now carries one, few and many forms for layers, apertures, nets, findings, tools,
hits, slots and pads. The English resource carries one and other. The tables also
lost their last literal "warn" and the stencil hero says "ниже порога: N" rather
than "N below".

Default tests 626; locale keys 2308.

## 0.0.360 — The stencil cards finish their Russian

The paste editor's source cards still carried English words in the Russian
locale: Graphic, Footprint, Library, Single, This pad, All with aperture. They now
read Графика, Посадочное место, Библиотека, Одна, Эта площадка and Все с этой
апертурой. The polarity row says «Негатив (светлый)» to match «Светлая» in the
filter, instead of the half-English «Негатив (clear)».

Default tests 626; locale keys 2308.

## 0.0.362 — Export and print read like dialogs, not menu items

The export cards described Gerber as "По файлу на каждый выбранный слой" and DXF as
"Контуры для механиков"; they now say «Файл на каждый выбранный слой» and «Контуры
для механической обработки». The panel result names the fiducials in the nominative
(«Реперные метки») like every other row beside it. Four window titles — Align,
Oversize, Export and Print — were quoting their menu entries, ellipsis included;
they now use their own title keys, so the menu still says «Экспорт…» and the window
says «Экспорт».

Default tests 626; locale keys 2316.

## 0.0.363 — Two own rules gain executable cases

`etcharion.mask-opening-to-trace` and `etcharion.paste-stencil-wall` were checked by
reading the code and nothing else. Each now has a violation and a clean twin: a
1.1 mm mask opening 0.05 mm from a trace against the same opening 0.12 mm away, and
a 0.2 mm square paste opening with a 0.05 mm wall against 0.3 mm with 0.075 mm. The
fixtures are hand-written Gerber, exact where the limits are exact — squares and
rectangles rather than polygon circles. Conformance: 53 cases, 24 of 30
requirements covered, 45 links.

Default tests 626; locale keys 2316.

## 0.0.364 — The pour rule gets the same two cases, and its number stops drifting

`etcharion.pour-spacing` was the last own DFM rule without a case, and its recorded
limit did not match what the rule applies: the requirement said 0.09 mm while
`copper.pour_spacing` takes the profile's copper spacing, 0.10 mm on the reference
two-layer profile. The requirement now says 0.10, and a trace 0.05 mm from a pour
boundary fails while the same trace 0.17 mm away passes. Conformance: 55 cases, 25
of 30 requirements covered, 47 links.

Default tests 626; locale keys 2316.

## 0.0.365 — Object attributes become visible and checked

`gerber.object-attributes` had no case because nothing exposed the parsed TO sets.
The `info --json` report now carries `object_attributes`, a count per attribute key
over every artwork object, and a `parse` case asserts that one pad keeps its
`.C` attribute while the pad after `%TD*%` starts clean. Conformance: 56 cases, 26
of 30 requirements covered, 48 links; only the four Rezonit assumptions remain
open.

Default tests 626; locale keys 2316.

## 0.0.366 — Every cited requirement now has a case

The four Rezonit entries were assumptions nobody exercised. A case can now name
`operation.profile`, so the runner passes `--profile rezonit`, and eight fixtures
cover trace width (0.13/0.20 mm), copper spacing (0.05/0.20 mm), annular ring
(0.10/0.20 mm) and hole spacing (0.30/0.60 mm) against 0.15/0.15/0.15/0.45. All 30
requirements are covered, 56 links; the Rezonit values are still marked unchecked
against a published source, which the matrix says plainly.

Default tests 627; locale keys 2316.

## 0.0.367 — Panel and stencil exports stop landing in the board's folder

Exporting the panel used to write into the same `export` folder as the source
board, under the same layer names, so a panel export could quietly replace the
board's Gerbers. The dialog now follows the document: Panel writes `export-panel`,
Stencil writes `export-stencil`, and the ODB++ and NC Drill folders and the
single-file formats tag along. A stencil export starts with the paste layers
selected, and a Paste button sits beside All and Clear for boards that carry
paste. The `stencil` command gained `-o`, so a script can write the paste Gerbers
without the window. Help says all of this in one line.

Default tests 629; locale keys 2320.

## 0.0.368 — Rezonit stops being a set of assumptions

The four Rezonit limits were marked "this project assumes" because no source was
read. The technology capabilities table answers all four: trace width and spacing
0.15 mm in the advanced class on 35 µm foil, an annular ring of 0.15 mm for a pad
in the same class, and at least 0.20 mm edge to edge between two holes in every
class. The entries moved from `standards/own/rezonit.json` to
`standards/fabricator/rezonit.json`, got the page as their citation, and the
profile's hole spacing dropped from 0.45 to 0.20 mm. The hole fixtures were rebuilt
at the new boundary. Checked against a source: 9 → 13; the matrix now reads 6
public, 21 fabricator, 3 own.

Default tests 629; locale keys 2320.

## 0.0.369 — The panel scene-cache limit is a setting

The parked-panel limit was a constant of 500 000 objects in `documents.rs`,
invisible and different on every machine's memory. It is a row in Preferences >
Performance now, stored in `Layout`, and old layouts without the key get 500 000.
The dialog tests also moved out of `export.rs` into `export_tests.rs`.

Default tests 632; locale keys 2324.

## 0.0.370 — A stencil exports as Gerber, and the dialog remembers the format

In Stencil mode the whole-board cards (ODB++, IPC-2581, NC Drill, DXF) are dimmed
and inert with a line saying a stencil is written as Gerber paste layers; opening
the dialog there also selects Gerber, while the board's last choice returns when
the dialog is opened from CAM or Panel. The chosen card is stored in `Layout`, so
it survives a restart instead of starting at Gerber every time.

Default tests 633; locale keys 2326.

## 0.0.371 — A saved project reopens its panel

The project archive now carries `board.panel_spec`. Saving records the spec of
the panel that was actually built, and the window that rebuilds a project calls
`panelize` with it, so Panel mode is ready as soon as the file opens. Saving while
the derived panel is in front stores the source board, not the array: the panel is
derived and travels as its specification. Older archives open with no panel, and
the format version stays 6 because the manifest already reserved the field.

Default tests 635; locale keys 2326.

## 0.0.372 — A reopened panel opens with its own numbers

Rebuilding a panel from an archive now also restores what the build produced:
the frozen summary and metrics, so Panel mode does not measure the panel as if it
were a source board, and the `PanelSpec` row, so the sliders show the recipe the
panel was made from instead of the local layout. A unit test builds a 2 × 2 panel
from a small board and checks the restored counts.

Default tests 636; locale keys 2326.

## 0.0.373 — The panel camera survives the session

Leaving Panel or closing the window stores its centre and scale in `Layout`, and
a panel reopened from a project starts from that camera instead of the fitted
view. Non-finite or non-positive values are rejected, so a hand-edited layout
cannot put the view nowhere. The camera is a local view preference, not part of
the archive; ADR 0010 now says so.

Default tests 637; locale keys 2326.

## 0.0.374 — The report table keeps its header, and apertures invert

The Reports window used a scrolling grid, so the header left with the first
screen of rows. It is an `egui_extras` table now: the header is pinned, columns
can be dragged and are clipped when narrow, and the rows are striped. The
aperture dock gained an Invert button beside Select all and Clear, which shows
the hidden codes and hides the rest.

Default tests 637; locale keys 2330.

## 0.0.375 — Info copies, reports count

Every row in Info is a button now: clicking it copies the value and a hover hint
says so, which saves retyping coordinates and D-codes. The Reports window shows
the row count under the scope controls, in the locale's plural form.

Default tests 637; locale keys 2334.

## 0.0.376 — The light theme passes AA

Four light-theme inks were lighter than the 4.5:1 WCAG AA threshold on the panel
and field surfaces: tertiary metadata (3.7), the accent (4.5 on panel, 4.45 on a
field), success (4.1) and warning (4.0). They are darker now — `#5f6a78`,
`#ac4e07`, `#0d7a54`, `#8f5f00` — and the accent's soft fill and line follow the
new accent. A test converts the palette to relative luminance and checks every
text/surface pair, including secondary text on hover and press and accent-strong
on the selection fill, so the numbers cannot drift back.

Default tests 638; locale keys 2334.

## 0.0.377 — Long jobs show where they are and can be cancelled

Exports report one unit per written file: the dialog closes to a card with a
progress bar, the target path, elapsed seconds and Cancel, and the writer stops
between layers when it is pressed. Imports show elapsed time and Cancel; the
parser cannot be interrupted mid-file, so cancelling drops its answer and frees
the interface while the thread finishes on its own. Saves and prints have no
unit count and therefore show elapsed time without a Cancel button. The writer's
progress handle is `etcharion_ui::Progress`, and the types the application passes
in moved to `api.rs` so `lib.rs` stays under the shape limit.

Default tests 639; locale keys 2336.

## 0.0.378 — Reports answer the keyboard

The report table is one focus stop: Tab reaches it, a row click puts the
keyboard there, and Up/Down, PageUp/PageDown, Home and End move a highlighted
row, scrolling it into view. Left and Right switch the report tabs when one of
the tabs has focus. The cursor is cleared whenever a report is rebuilt, so it
never points past a shorter table.

Default tests 640; locale keys 2336.

## 0.0.379 — The stencil pattern card uses standard combos

Creation and Shape in the paste pattern card are `egui::ComboBox` controls now
instead of the custom value box with a hand-made menu. The dropdown opens at the
widget, follows the keyboard the way every other combo does, and the card no
longer carries a popup that could be clipped by the card it sits in. Changing
either one still clears the library opening.

Default tests 640; locale keys 2336.

## 0.0.380 — The import browser remembers folders and shows the path

The import dialog keeps the six folders its browser has shown, newest first, in
the layout, and offers up to four of them as one-click jumps above the list: the
one on screen and any folder removed since are left out, because a button that
goes nowhere is worse than no button. The dialog opens in the last folder it used
instead of home, and the path breadcrumb stays where it was. Folders the import
did not show are dropped when they are no longer on disk.

Default tests 641; locale keys 2338.

## 0.0.381 — A destination that cannot be written is refused in the dialog

The export dialog reads the typed destination the way the job will: a name that
ends in a dot or a space, holds a character a Windows share or a FAT stick cannot
carry, or points at a folder when the format writes a file (and the other way
round) gets one quiet line under the field, in the warning colour. The click says
the same thing instead of starting a progress card that fails with an
operating-system message. An empty field stays quiet until it is used, because
that is the state a cleared dialog is in.

The check lives in `export_paths.rs` beside the name builders, so the dialog and
the job read one rule.

Default tests 643; locale keys 2348.

## 0.0.382 — Floating editors reopen where they were left

Reports, DFM, Help, Preferences, Stackup, Tables and the shortcut list keep their
rectangle in the layout and open at it next time instead of in the middle of the
screen. A window that has never been moved keeps its anchored place, and egui
still pulls a remembered rectangle back onto the visible screen when the monitor
has changed, so a rect from a monitor that is no longer attached cannot hide a
window. The rectangle is the outer one egui reports, which is also the one
`default_rect` sets, so a window reopens at the size it closed at.

The helper in `widgets.rs` takes no `&mut Shell`, so each window body still
borrows the shell the way it did.

Default tests 646; locale keys 2348.

## 0.0.383 — A panel is checked as the fabricator handles it

`panel --check` runs the handling rules on the array: material between an image
and the panel edge, rail width, the gap between neighbours, tab width, fiducial
count, V-score width and mouse-bite diameter, plus an informational row for
images marked bad. The engine lives in `dfm::panel` and takes plain data — the
panel outline, one box per image, the specification's numbers — so the DFM crate
still knows nothing about the panel builder, and `ops::panel::panel_cells`
supplies the boxes the builder already computes.

`--report <path>` writes the findings as JSON and `--report -` prints them, in
which case the summary line moves out of the way so stdout stays parsable. The
exit code follows errors, like every other gate. `schema panel` describes the
report.

The parity corpus gains `report/panel.json` and `report/panel-no-rails.json` for
both fixtures: the first is clean on both sides, and the second names
`panel.edge_clearance` and `panel.rail_clearance` on both. The measured distance
is not compared — this port places the field at the panel edge and the reference
insets it by a tenth of a millimetre — so the projection keeps the rule, its
severity, the number of places and the limit.

Default tests 653; locale keys 2348.

## 0.0.384 — Test points come back as an IPC-D-356 netlist

`testpoints --ipc356 <file>` writes the probe candidates as an IPC-D-356A
netlist, and `--ipc356 -` prints it. The records go out in micrometres under the
`CUST 1` header, so `netlist-compare --scale 1000` reads them back to the same
nanometres; access layers come from the board, a bottom pad saying `A02`.

Nets are numbered `N<id>`: connectivity assigns identifiers and does not keep the
names a board house wrote, so the file is a position check rather than a netlist
by name. The test writes a board with a top and a bottom pad, reads the file back
and compares the points.

Default tests 654; locale keys 2348.

## 0.0.385 — A panel is part of the release gate

`release` now runs the handling rules when the board carries a panel
specification, and its errors hold the package next to the board's own: a rail
the fabricator will not hold blocks the release as surely as copper closer than
the profile allows. The package gains `panel.json` and the manifest a `panel`
block with its finding and error counts.

The layout the rules read is built once, in `cli::panel::handling_layout`, so the
`panel` command and the gate cannot drift; the gate itself and the file writing
moved out of `package`, which had grown past the length limit.

Default tests 655; locale keys 2348.

## 0.0.386 — A revision joins the parity corpus

`diff` now reports the kind of each layer in the same spelling `info` uses, so a
report reader can tell artwork from drill without guessing by file name, and
`schema diff` describes the layer rows it writes.

The corpus gains `report/diff-self.json` for both fixtures and
`report/diff-x2.json` on `simple`: a diff needs two boards and the corpus keeps
one directory per board, so the file names the other side. The projection
compares the layers that appear and disappear with the object count each
carried, and deliberately not names, drill layers or layers that changed in
place, where the two engines describe the change in different words.

Default tests 655; locale keys 2348.

## 0.0.387 — The release carries an assembly drawing

A package without a drawing left the technician with CSVs and a plot. `release`
now writes `<board>-assembly.pdf` into the package, and `assembly <board> -o
file.pdf` writes it on its own: A4 landscape, a border and a title block with the
board name, the fit ratio, the tool version and the notes; the silkscreen and
outline layers fitted and centred in what is left; a marker and a reference
designator at every component.

The PDF writer gained the base-14 font it never had — the plot needed no text, a
drawing does — so the text is one `BT`/`Tj` pair per string, escaped, with the
same object numbering for both documents. Notes say the sheet is not to scale and
how many parts it carries; a board with no geometry fails rather than shipping a
blank sheet.

Default tests 661; locale keys 2348.

## 0.0.388 — An arc keeps the circle it came from

The model stores geometry as sampled points, which is what makes one set of
invariants possible, and the price was paid on export: arcs left as chords, one
sagitta off the drawn curve. `GraphicObject` now carries `arc: Option<ArcSpec>` —
the centre and the direction the samples cannot express — and nothing else in the
model, ops, DFM, render or netlist reads it. ADR 0011 records why the hint is not
a second geometry: the samples stay canonical, the hint is checked against them
at export, and a stale hint degrades to chords.

`crates/model/src/board.rs` crossed the file limit with the new type, so the
object model and its extents moved to `object.rs`; `lib.rs` keeps one public path.

Default tests 662; locale keys 2348.

## 0.0.389 — Arcs leave as arcs

The reader now records where the circle was when it samples a `G02`/`G03`
stroke, and the writer emits one `G02`/`G03` draw with `I`/`J` offsets when that
hint still fits the points: every sample within a micrometre of the circle, and
the endpoints the hint describes. A hint left behind by an edit that moved a
point degrades to chords, so the file never claims a shape the program does not
draw. `G01` comes back after each arc, which is what the rest of the file assumes.

The parity corpus had to learn the difference. A file that draws a circular
interpolation is now compared by **shape** through the new
`compare-artwork <a> <b>`: it rebuilds the paths a `D02` starts and compares each
by its start, middle and end point within a micrometre, so one arc and the thirty
chords it was sampled into compare equal. Everything else stays byte for byte,
and the run says which files went through the shape path — `simple` now does, and
still passes.

Default tests 664; locale keys 2348.

## 0.0.390 — The stencil editor says how much an edit will touch

Three things the paste editor left a technician to guess:

- "All with this aperture" now shows how many openings Apply will touch, counted
  the way the edit collects them, so a code that survived as one D-code per pad
  is counted as the many it is.
- Pair X, Pair Y and Quad say how many openings they draw. Only the primary one
  carries dimensions, so the count is what says the other three exist and take
  the same numbers.
- A paste opening carried in from a library or an earlier edit showed a dash in
  the Pad row, which read as missing data. The row now names what it shows —
  Source — and gives the opening's own size, taken from its outline.

Writing the count turned up a worse problem: the English locale carried six
Russian values in the stencil block, and every gate passed because the key sets
agreed and the values were never read. They are fixed, and `i18n-check` now
rejects a Cyrillic value in the English file, so the next one is caught by the
build rather than by a reader.

The stencil aperture module hit the file limit, so the two new helpers moved to
the source module beside the card that shows them.

Default tests 665; locale keys 2350.

## 0.0.391 — The selection filter has its type chips

The filter's per-kind gates existed since the dock was built and had no control:
the only way to stop picking silkscreen was to switch every silkscreen layer off
one by one. A row of chips above the tabs now names each kind with the number of
layers it has, shows which kinds may be picked, and flips one gate per click.

The chip row is a widget in `kind_chips.rs`, taking kinds, flags and counts and
returning the index clicked, so the panel only applies the choice. Two kittest
scenarios cover it: the label carries the count, and a click reports which chip.

The backlog's `Ctrl+F` row was already true — the key focuses this dock's search
field, not the layer filter — and the row is corrected.

Default tests 667; locale keys 2354.

## 0.0.392 — The context menu is not coming, and the backlog says so

The right-click context menu sat in the backlog since the first audit as "still
open from the original scope". It is now recorded as **not doing**: this shell
keeps the command-first rule — pick the objects, confirm with the right button —
and a menu on that button would fire a command before the set is complete, which
is the bug the rule exists to prevent. A modifier would work and nobody would
find it.

The places that described it as pending now say what happened and why: the
backlog paragraph, the "deliberately not UI work" list, and the paragraph in
`shell.md` that documents the right button. The two-finger tap half of that item
turned out to be done already (0.0.183): a touchpad sends it as a right-button
press, and the confirmation reads the press.

Default tests 667; locale keys 2354.

## 0.0.393 — The backlog stops describing work that is done

Five rows in the two backlog files asked for things the code had already shipped:
reopening a panel from its specification (0.0.371–0.373), `panel.json` and
`diff.json` in the parity corpus (0.0.383, 0.0.386), the scene-cache limit in
Preferences (0.0.369), the report table's sticky header and the inverse selection
(0.0.374), and the DFM acceptance pass (0.0.356). A sixth row was half done — the
export dialog remembers the format since 0.0.370 — and one was simply wrong: the
dialogs' Tab order worked, and the only keyboard gap was the report table, fixed
in 0.0.378.

A list that describes other work than the code is worse than no list: the next
audit re-reads it as the plan. Each row now says what shipped and when.

Default tests 667; locale keys 2354.

## 0.0.394 — Picking can be gated by net

The selection filter knew layers, apertures and types; it did not know nets, so
"everything but the ground plane" was impossible. `SelectionFilter.nets_off` adds
the gate, and the Nets tab lists the extracted nets with a Show box each. A net
is not a layer or an aperture: it crosses both, which is why the gate is its own.

The answers are expensive — the connectivity pass, not a lookup — so `NetCache`
computes them once per board revision and the frame refreshes it; picking only
reads. Four places share the gate: the click, the rubber band, the bulk
"select checked apertures" and the properties list, so nothing selects what the
filter has switched off.

An object the connectivity pass could not place in a net stays reachable: a
switched-off net must not take the rest of the board with it, and there is a test
for exactly that.

Default tests 669; locale keys 2355.

## 0.0.395 — The reports window opens again, and a dragged layer draws where it is put

Two bugs from a live session on the board-A board:

- Opening Reports panicked with "Should only be called after `col`". The row
  response, which reports a click anywhere in the row, was asked for before any
  cell existed; egui_extras is explicit about that order and the build has no way
  to see it. The cells are filled first and the response read last.
- Dragging a layer in the table changed the table and not the picture. The
  renderer sorted the stack by layer type on every frame, so the move was undone
  the moment it was drawn. The board order is now the draw order — reversed,
  because the table lists the top of the stack first — and `order_for_render`
  puts a freshly loaded board into the same order, drills between the inner
  layers and the top copper as before. One rule, one place: the table is the
  stack.

Default tests 669; locale keys 2355.

## 0.0.396 — A hole is visible at every zoom

Drill hits vanished when the board was fitted and came back when zoomed in. The
hole was drawn as a dark disc **under** the top copper, and the pad cut a hole of
its own so the disc could be seen through it. That cut is a triangle fan: at a
zoom where the hole is a fraction of a pixel the fan covers nothing, the pad
paints solid, and the hole is gone from the picture while still in the file.

Drill data now paints over the artwork whatever its row says. A disc on top is
antialiased like every other shape, so it is a dim dot at a fit zoom instead of
nothing, and solid once there is room. The layer table keeps the template order,
so `NC Primary` is back at the bottom of the list; the draw order is its own rule
in `draw_order`, with a test for both directions.

Default tests 669; locale keys 2355.

## 0.0.397 — A double click isolates a layer

The layer row's double click toggled visibility, so looking at one layer meant
hiding the other eight one by one, and getting back meant remembering what had
been on. Double click now means "only this one": a visible layer becomes the only
visible layer and the stack before it is remembered, so a second double click puts
it back. Double-clicking a **hidden** row adds it to the visible ones instead of
replacing them, which is how a pair or a group is assembled.

Any other visibility change — the eye on a row, the show-all and hide-all
buttons — forgets the remembered stack: a restore after an unrelated change would
look like a bug. The rule is a pure function in `layer_row.rs` with a test for its
four cases, and the panel only applies its answer.

Default tests 670; locale keys 2355.

## 0.0.398 — Draw trace is reachable from the Tools menu

The only tool that draws copper by hand lived in the DFM mode's own toolbar, so a
technician working in CAM — the mode the job is loaded into — had no way to
reach it without switching stage. The Tools menu now carries "Draw trace" beside
"Draw flash": the command-first order still holds, the tool arms itself, the
points are clicked on the board and the right button confirms.

The group of hand-drawing entries moved into `draw_menu`, which also keeps the
menu function inside the code-shape limit.

Default tests 670; locale keys 2356.

## 0.0.399 — Film compensation is derived, per axis, and honest about what it skips

The pass used one number for every layer and one uniform scale about the artwork
origin, and it reported only how many regions it left alone. It now takes a
`FilmSpec`: an etch factor, the plating the outer layers carry, an optional
explicit growth, a scale per axis in ppm and a datum.

- The growth per layer is derived the way the published tables derive it:
  `(copper thickness + plating) / etch factor`. The copper thickness comes from
  the stackup, so a loaded job needs no number typed in: the board-A board (1 oz
  outer copper, 2 layers) resolves to 14.3 µm per side, which is what AtlasPCB
  and Saturn quote for 1 oz outer copper.
- The scale is separate per axis, in ppm, about the artwork origin or the board
  centre. It moves every layer — the whole film stretches together, and the
  drill data must stay registered to it — while the growth touches copper only.
- What cannot be grown is named: regions, clear features (growing one would cut
  more copper away) and every aperture shape the growth does not know, counted
  by name. On the board-A board that is 74 regions and 154 clear features, which
  used to be silent.

The CLI moved to `cli/film.rs` and grew the matching flags: `--etch-factor`,
`--plating`, `--per-side`, `--scale-x`, `--scale-y`, `--datum`.

Default tests 673; locale keys 2356.

## 0.0.400 — The Etch step has a body: the film window

The step was a bookmark: a chip that showed the current offset and did nothing
else, while the compensation lived in `Tools -> Film compensation`. The chip now
opens that window, and the window carries the spec the pass really uses: etch
factor, plating on the outer layers, a growth taken from the stackup or typed in,
a scale per axis in ppm and the datum it pivots around.

The chip itself reads the growth the window would apply, so "0µm" now becomes
"14µm" on a loaded board without opening anything, and the report under the Apply
button names what the pass could not do: regions, clear features and unknown
aperture shapes.

Default tests 673; locale keys 2382.

## 0.0.401 — A release can be compensated, and says so

`release` took the artwork as drawn. It now takes the pass as a decision:
`--film` turns the compensation on with the stackup defaults, and
`--film-per-side`, `--film-etch-factor`, `--film-plating`, `--film-scale`,
`--film-scale-x`, `--film-scale-y` and `--film-datum` set the numbers.

The pass runs before the gate, so the checks see the plot that will be etched
rather than the artwork it came from — an undercut that closes a gap is a finding
in the same release. The manifest carries a `film` block with the spec, the growth
per layer and what the pass could not do; a release without the pass leaves it
`null` instead of a block of zeroes.

The package arguments moved into `ReleaseOptions`: a release makes the same five
decisions every time and the signature had grown past what one line can carry.

Default tests 674; locale keys 2382.

## 0.0.402 — A project remembers its compensation

The pass rewrites the geometry, so an archive had no trace of it: reopening a
compensated plot showed copper that was wider than drawn and no reason why.

The project now carries a `FilmNote` — the spec of the last pass and how much
growth each copper layer carries, accumulated across passes. The window says
"Already compensated 14.3 µm" before the next pass, the Etch chip reads that
number instead of the estimate, and the note goes into the archive under
`board.film` beside `panel_spec`, so the oracle format stays readable.

The archive gained one entry point, `write_board_with(Extras)`, because a release
and a save now both carry two things beside the board; `write_board` and
`write_board_with_panel` delegate to it.

Default tests 676; locale keys 2384.

## 0.0.403 — Regions grow with the copper

The pass grew apertures and traces and left filled regions at their drawn size,
which on a real board is most of the copper area: on the board-A job that was 74
regions, a quarter of the copper objects.

A region is now grown by its outline: the outward offset of a polygon is the
polygon unioned with a round-capped stroke of its own boundary at double the
growth, so the round joins put the disc at every corner and the union removes the
self-intersections the growth creates in concave ones. That kernel call
(`geom::grow`) uses a finer arc than a trace's stroke, because its radius is the
growth itself, a few micrometres, and the default join would cut the corner
coarsely enough to lose a visible part of the area.

A region with a hole is still left as drawn, and counted: growing the outline
would leave the hole at its drawn size, and the eroded hole is what the physics
needs. The result is unchanged in shape but exact in count: the same pass on the
board-A board now reports every region grown and takes 40 ms instead of 0.

Default tests 682; locale keys 2388; legacy corpus green.

## 0.0.404 — Holes close and clear features shrink

The pass grew copper and left everything that is *not* copper at its drawn size.
That is half the physics: the etchant eats every edge, so a hole in a plane, a
clearance trace or a clear region grows on the board and has to be drawn smaller
in the plot.

`geom::shrink` is that edge pulled in: the band of double the growth centred on
the ring is taken away, which is the growth of the complement without building
one. A region grows its outline and shrinks its holes with it, and a hole
narrower than twice the growth closes; a clear trace loses twice the growth from
its width and disappears when nothing is left; a clear region shrinks the same
way. A clear flash is still left alone — its aperture is shared with the dark
objects on the layer — and counted.

On the board-A job the pass now handles all 154 clear features instead of skipping
them, so nothing on the copper is left at its drawn width.

Default tests 686; locale keys 2392; legacy corpus green.

## 0.0.405 — Clear pads shrink too, and the shape knowledge moves out

A clear flash — a pad-shaped opening cut into copper — was the last copper object
the film pass left at its drawn size, because its aperture is shared with the
dark objects on the layer. It now gets an aperture of its own: the shape shrunk
by the growth, a fresh D-code, and only this object moves to it. A pad smaller
than twice the growth closes and is emptied; a shape the shrink does not know is
counted, not silently kept.

The order matters and is now explicit: clear features read the aperture as drawn,
so they run first, and the growth widens every aperture except the codes the
clear pass has just made.

The shape knowledge — grow, shrink, the name of a shape and what the shrink
answers — moved to `film/aperture.rs`, which also keeps `film.rs` inside the file
limit. A regular polygon shrinks by `2 × amount / cos(π / n)`, since its edges
move in by the amount and its corners by more.

Default tests 688; locale keys 2392.

## 0.0.406 — A region contour keeps its arcs

A region is a ring of samples: the reader turned every `G02`/`G03` inside `G36`
into chords, and the writer could only put chords back. A poured corner drawn as
an arc came out of the round trip as a polyline, which is the one thing a region
loses that a trace does not.

An `ArcEdge` now records what a contour edge went round: the index of the edge
and the circle, kept as a side table on the layer because `GraphicObject` is
`Copy` and a hint is advisory — dropping one costs a polyline, not correctness.
The reader records a hint for each arc it samples, and the writer puts the arc
back when the edge's samples still lie on that circle, the same tolerance a trace
gets. An edit that moves the points drops the hint, and `replace_object` drops it
outright: the points it describes are gone.

The arc is modal, so the edge after one says `G01` again.

Default tests 689; locale keys 2392; legacy corpus byte-identical.

## 0.0.407 — The corpus locks the shape of a region arc, and the arc spans its samples

Two things came out of it.

The hint now says which point ends the arc, not only where it starts: the contour
between its ends is a run of samples that all belong to one `G03`, and the writer
steps over them instead of drawing the first one and leaving the rest as lines.
The fit check looks at every sample in the span, so a hint whose points moved is
still dropped.

The corpus gained `arc-region`: one region with a `G03` edge and one trace drawn
as an arc. Its golden is this build's own export — a regression lock, decided
with the maintainer, for the parts where the Python oracle writes chords and we
write arcs and no byte comparison can say which is right.

Default tests 689; locale keys 2392; legacy corpus 3 fixtures, 4 files
byte-identical.

## 0.0.408 — A paste opening grows on every shape the pads use

The stencil grew four shapes — circle, rectangle, obround, rounded rectangle —
and returned nothing for the rest, which on a real board means a polygon or a
home-plate pad got no paste at all or kept the copper size.

Polygons now grow by their edges (the corners move out by `expansion / cos(π/n)`),
a home plate grows its plate and keeps the cut depth, a donut grows its outer
edge and its wall, a d-pack grows pad by pad and lets the expansion eat the web
between openings, and an explicit outline is offset by the ring kernel — the same
`geom::grow` the film pass uses. Macro, thermal and unsupported shapes still
return nothing, because growing them needs their own geometry.

Default tests 690; locale keys 2392.

## 0.0.409 — A pad drawn as a circle and its hole is one donut

Recognition read one closed ring and nothing else, so the annular pads a macro
draws as two circles — the most common macro in any job — were not recognised at
all and stayed custom.

A two-ring outline is now fitted ring by ring: both have to be circles about the
flash origin, and a donut is what the pair becomes. A macro that draws several
pieces stays unrecognised on purpose: replacing it with one shape would draw
copper where there was none, and there is a test that says so.

A donut's own outline is not two rings (it is drawn as a ring of sector quads),
so the shape itself is not the case this covers; the macro is.

Default tests 692; locale keys 2392.

## 0.0.410 — The reports window fits, filters and locates

The window grew to the full height of the screen and lost its footer: the table
asked for `available_height`, the window followed the table, and Save and Print
ended up below the screen edge. The table now takes a fixed slice — 45% of the
screen, between 140 and 400 points — and scrolls inside it; a rect remembered
from a taller session is dropped rather than clamped, so the default size comes
back.

Three things came with it: a filter field over the rows, a panel on the right
that shows the whole selected row (a wide table clips its later columns), and a
double click that puts the camera on the row's position when its first two cells
are millimetres — the centroid, test-point and drill tables lead with x and y, and
a D-code row, which leads with a name, does nothing instead of jumping somewhere.

Default tests 692; locale keys 2394.

## 0.0.411 — The reports table lines up with its headers again

The side panel added in 0.0.410 put the table inside an `allocate_ui` beside it,
and a table laid out that way draws its header and its rows from different widths:
the header sat on the left, the rows started halfway across.

The panel is gone: the table takes the whole width, and the selected row is a
strip under it with `header: value` pairs. Equal column widths replace
`Column::auto()` for the same reason — auto measures the header pass and the body
pass separately, so the two disagree by their own text widths.

Default tests 692; locale keys 2394.

## 0.0.412 — A coordinate can be typed, and the pointer follows it

The Coords panel only reported where the pointer was. The two numbers are now
entries: click one, type a value, press Enter, and the cursor goes there.

The move is a `ViewportCommand::CursorPosition` — the one portable way to ask for
a pointer warp. Windows and macOS implement it, X11 implements it, and a Wayland
compositor refuses by protocol, so there the crosshair and the Info panel land on
the point while the physical pointer stays put. The camera follows only when the
point is off screen, so typing a coordinate next to the view does not yank it.

The panel shows the value relative to the space origin, so the typed number is a
delta from it, exactly like the readout.

Default tests 692; locale keys 2395.

## 0.0.413 — The pointer fallback: a virtual pointer where Wayland says no

0.0.412 asked for a pointer warp with `ViewportCommand::CursorPosition`, which
Windows, macOS and X11 honour and a Wayland compositor refuses by protocol. A
wlroots-family compositor — niri, sway, Hyprland — offers another door: a virtual
pointer device, which is what `wlrctl` and `ydotool` drive. niri 26.04 advertises
`zwlr_virtual_pointer_manager_v1`, so the door is open there.

The application tries the built-in request, and one frame later asks the pointer
where it is: a refusal is silent, so that is the only evidence. If the point was
asked for and the pointer did not arrive on Wayland, `wlrctl pointer move` runs,
else `ydotool mousemove -a`, else the status line says which helper to install.
The helpers are optional dependencies of a package — a hard one would drag a
Wayland-only tool onto Windows and macOS — and a Flatpak cannot reach them at all,
because a sandbox sees neither the host's PATH nor `/dev/uinput`.

Default tests 694; locale keys 2400.

## 0.0.414 — A typed coordinate centres the view, and the helper takes a displacement

Two corrections to 0.0.412–0.0.413, both found by using the feature.

`wlrctl pointer move` takes a *displacement*, not a position — the manual is
explicit — so a virtual pointer asked to "go to" a coordinate flew off by that
amount, which read as the cursor disappearing and reappearing elsewhere. The
helper now gets the difference between the current pointer and the target, which
also takes the window origin out of the arithmetic entirely; a fractional display
scale multiplies the displacement, because the helper counts pixels.

A typed coordinate now centres the camera on it: an entry asked for is a spot to
look at, and leaving the view still put the target at the edge or off screen.

Default tests 694; locale keys 2400.

## 0.0.415 — The frame budget has headroom: three boards measured offscreen

The frame figure in this log came from a window, and a Wayland compositor paces a
window to the monitor: `view --frames 300` reported 16.671 ms with and without
`--no-vsync`, because the redraw waits for the monitor's frame callback. The
renderer already had the answer — `etcharion bench` renders the same scene into an
offscreen texture and waits for the GPU after every frame.

Measured at 1280×720, release build:

| Board | Objects | Intel HD 520 | NVIDIA 940M |
|---|---:|---:|---:|
| board-A | 3 304 | 2.559 ms | 1.896 ms |
| Gerber_board-C-Universal | 4 592 | 1.661 ms | 1.292 ms |
| tets-odb | 12 462 | 3.114 ms | 2.191 ms |

Against the 16.7 ms budget that is a factor of five and more on the integrated
adapter, and the discrete one is faster everywhere — so the default preference is
right, and there is nothing to optimise on these boards yet. What remains is a
scene heavy enough to matter: the reference 958k-object board is not in this
checkout, so the next step is to measure it rather than to rewrite the pipeline.

Default tests 694; locale keys 2400.

## 0.0.416 — The heavy board is geometry-bound, not fill-bound

`kicad/examples/jetson-agx-thor-baseboard` — 993 714 objects, 199 414 drawn
instances — does not fit the frame budget at 1280×720: 26.266 ms on the 940M and
71.082 ms on the Intel adapter, against 16.7 ms.

The useful part is why. Rendering the same scene at 320×180 costs 25.146 ms and at
1920×1080 28.591 ms: thirty-six times the pixels add fourteen percent. Fill is
free here; the frame is bound by geometry — instances and their vertices, and
whatever it costs to hand them to the GPU. So the optimisation to do is in the
scene and the submission path, and a profile of those is the next step. Guessing
at shaders or fragment work would be wasted.

`openair-max` (35 144 objects, 21 839 instances) measures 4.671 / 3.183 ms, inside
the budget with room.

Default tests 694; locale keys 2400.

## 0.0.417 — The frame split: a third of a millisecond to record, the rest on the GPU

`etcharion bench` measured one number, so a slow frame could be the CPU recording
draw calls or the GPU running them, and there was no way to tell which. The report
now times the two separately and prints the scene's geometry.

On `jetson-agx-thor-baseboard` at 1280×720 the split is not close:

| | Record (CPU) | Wait (GPU) | Frame |
|---|---:|---:|---:|
| NVIDIA 940M | 0.376 ms | 25.775 ms | 26.141 ms |
| Intel HD 520 | 0.267 ms | 70.830 ms | 71.097 ms |

The scene holds 1 038 235 segment instances, 42 926 flash instances and 4 492 611
region and flash triangles, of which the default visibility draws 199 414
instances. Recording a frame of that costs a third of a millisecond, so nothing
in the submission path is worth touching: whatever the frame costs, the GPU
spends it.

Default tests 694; locale keys 2400.

## 0.0.418 — A quad is four vertices, not six

The instanced quad behind every trace and pad was a six-vertex triangle list: the
two corners shared by both triangles were shaded twice. It is now a four-vertex
triangle strip, the same two triangles with a third less vertex work.

On the heavy board at 1280×720 the frame goes from 26.16 to 21.87 ms on the 940M
(38.2 → 45.7 fps) and stays at 70.0 ms on the Intel adapter. The lighter boards
move with it: openair-max 3.173 → 2.971 ms, board-C 1.293 → 1.244, board-A flat.
Rendered pixels are identical — `verify` counts 145 221 on board-A either way.

Two variants were measured first. An indexed quad (four vertices, six indices)
reached 21.14 ms on the 940M but 74.8 ms on Intel, six percent worse than the
list, so it lost on the adapter it did not help. Dropping the per-instance colour
entirely changed the frame by 0.01 ms, which rules out instance bandwidth: the
bound is vertex work, and the strip is the cheapest way to cut it.

Default tests 694; locale keys 2400.

## 0.0.419 — Cutting drill holes out of a pour is indexed instead of quadratic

`Scene::build` on the heavy board took 76.3 s, and 75.3 s of that was 1378 region
objects. For every pour the code asked which drills met its box and then, for each
one, ran a point-in-ring test for all 32 boundary points against the ring — and
recomputed the ring's box per hole, walking tens of thousands of points each time.
A full-board pour meets more than a thousand drills.

The ring is now indexed once: its box, and its sides bucketed by height, so a point
test walks the few sides that can cross its ray. Cutting the holes falls from 75.3 s
to 0.37 s and the whole build from 76.3 s to 41.0 s.

What is left is triangulation: four pours of 82 000 points with 1456 holes each cost
9.8 s apiece in `earcut`, 39 of the remaining 40 seconds. That is the next step —
parallel or sparse, but the cut had to be fixed first.

Default tests 695; locale keys 2400.

## 0.0.420 — Pours are triangulated on four threads, largest first

With the hole cut indexed, the build was 41.0 s, of which 40.0 s was earcut over
1378 pours — and four of them, 82 000 points with 1456 holes each, cost 9.8 s
apiece. They are independent, so they are triangulated on
`available_parallelism` threads, dealt largest first round robin: splitting the
list by position put all four heavy pours in one chunk and bought nothing at all
(41.3 s), the round-robin schedule gives 25.4 s, 1.6x on two physical cores.

The results are collected by job index, so the scene does not depend on
scheduling; the triangle count is unchanged at 4 492 611 and board-A still lights
145 221 pixels.

Default tests 695; locale keys 2400.

## 0.0.421 — Gerber files parse side by side, and the gain is small

A fabrication folder was parsed one file at a time. The files are independent, so
they now run on `available_parallelism` threads, dealt round robin because one
folder carries a few 300 000-object files among thirty small ones, and merged in
path order so the layer list does not depend on scheduling.

Opening the heavy board goes from 4.71 s to 3.99 s — fifteen percent, not the
three quarters the core count suggests. The reason is that the work is not spread
evenly enough: the largest files still dominate, and per-file parsing is the only
parallel dimension we have without splitting a single file. Worth keeping, but
the parse is close to its ceiling this way.

The layer list is byte-identical after the change, checked against the previous
build's output.

Default tests 695; locale keys 2400.

## 0.0.422 — A real IPC-2581B export classifies its layers, and still loses its pads

The sample board arrives in three descriptions of the same copper: Gerber X2, ODB++
and IPC-2581B. Reading all three exposed what the formats do to the same board:

| Format | Scene build | Segments | Shapes | Triangles |
|---|---:|---:|---:|---:|
| Gerber X2 | 0.26 s | 18 991 | 4 911 | 566 049 |
| ODB++ | 3.38 s | 21 829 | 3 254 | 774 192 |
| IPC-2581B | 0.24 s | 20 713 | 0 | 27 669 |

Two findings. The IPC-2581B export named its pads `LayerPad`, not `Pad`, and its
layer functions `SIGNAL`, `LEGEND` and `PASTEMASK` rather than `CONDUCTOR`,
`SILKSCREEN` and `SOLDERPASTE`; both are accepted now, so the copper and silkscreen
layers classify correctly instead of arriving as `Other Inner`.

The pads still do not appear: this file defines no `StandardPrimitive` entries,
only `StandardPrimitiveRef`, and its geometry arrives flattened into 20 713 `Line`
elements. That is the next thing to read properly, and it is the reason the three
formats are not yet comparable by triangle count.

The ODB++ reading of the same board takes 3.38 s for 42 layers, against 0.26 s for
the Gerber set: worth a look once the scene build is the target again.

Default tests 695; locale keys 2400.

## 0.0.423 — A drill hole is a polygon with as many sides as its size deserves

`earcut` is quadratic in the number of points it is handed, and every drill hole in
a pour was a 32-gon regardless of its diameter: a 0.3 mm hole contributed 32 points
whose sides are micrometres long, and a pour with 394 of them handed the
triangulator 14 600 points.

The ring now takes its side count from the hole's diameter — eight sides at 0.3 mm
rising to thirty-two at 6 mm. Eight sides stay within eleven micrometres of the
circle, far below a pixel at any working zoom.

| Board | Scene build | Triangles |
|---|---:|---:|
| sample, ODB++ | 3.38 s → 0.53 s | 774 192 → 652 479 |
| jetson-agx-thor-baseboard | 25.4 s → 15.1 s | 4 492 611 → 3 639 585 |

The heavy board now opens in 19.1 s against 81 s at the start of the session, and
board-A still lights 145 221 pixels.

Default tests 695; locale keys 2400.

## 0.0.424 — A pour is not cut open by drills; the drill layer draws over it

The scene cut every drill out of every pour at build time. The formats say
otherwise: the Gerber copper layer of sample carries 85 regions and two `LPC`
statements that are not drills, the ODB++ top copper has ten surfaces and not one
`H` record, and IPC-2581 keeps its copper solid too. Drill holes in copper are a
compositing choice of ours, not data from the file.

So the pour is now built from its own contours only, and the drill layer draws
above the inner copper as before. A hidden drill layer leaves solid copper —
which is what the file says the copper is.

| Board | Scene build | Triangles |
|---|---:|---:|
| jetson-agx-thor-baseboard | 15.1 s → 3.8 s | 4 492 611 → 3 488 049 |
| sample, ODB++ | 0.53 s → 0.24 s | 652 479 → 641 235 |

The heavy board now opens in 7.8 s against 81 s at the start of the session. The
test that pinned the old behaviour is now
`a_drilled_pour_stays_solid_and_the_drill_shows_through`.

Default tests 695; locale keys 2400.

## 0.0.425 — IPC-2581 pads live outside their layer, and now find it

Altium's IPC-2581B export writes a component's pads as `LayerPad` blocks outside
any `LayerFeature`, naming the layer in a `layerRef` attribute. The parser read the
pad's primitive and location and then looked for the current layer, found none, and
dropped the pad: the sample board came in with 20 713 lines and no pads at all.

Pads without a current layer now go to a per-layer collection keyed by `layerRef`,
merged into the matching layer feature at the end with their aperture codes
renumbered.

| sample, same copper | Segments | Shapes | Triangles |
|---|---:|---:|---:|
| Gerber X2 | 18 991 | 4 911 | 566 049 |
| ODB++ | 21 829 | 3 254 | 641 235 |
| IPC-2581B, before | 20 713 | 0 | 27 669 |
| IPC-2581B, now | 20 713 | 3 023 | 27 669 |

The pads now agree with ODB++ to within seven percent. The triangle count still
does not, and that is the export rather than the reader: this file describes its
copper as 20 713 `Line` elements and 898 `Polygon`s with no `StandardPrimitive`
definitions, so it has no pours to triangulate.

Default tests 695; locale keys 2400.

## 0.0.426 — One board, three formats, one test that says they agree

The three readers can each look right on their own file and still describe
different boards. `three_exports_of_one_board_agree` loads the sample exports —
Gerber X2, ODB++ and IPC-2581B — and holds them against each other: at least two
copper layers in each, more than fifteen thousand objects, and every side of the
board's box within two millimetres of the other two.

```
gerber: 11 layers, 19 786 objects, 2 copper, bounds [90.616, 99.887, 288.426, 199.935]
odb:    18 layers, 26 648 objects, 2 copper, bounds [90.629, 99.900, 288.426, 199.922]
ipc:    12 layers, 25 752 objects, 2 copper, bounds [90.127, 99.935, 288.391, 199.872]
```

The boxes agree to half a millimetre. The layer counts do not, and that is the
formats rather than the readers: ODB++ carries dielectric and documentation layers
that the Gerber set does not, and the IPC export names fewer of them.

The test runs when `ETCHARION_FIXTURE` points at the project output folder and
stays quiet otherwise, because the fixture is a real board and does not belong in
the repository.

Default tests 696; locale keys 2400.

## 0.0.427 — P-CAD ASCII gets a tree to stand on

The sample source is not an Altium file at all: it is `ACCEL_ASCII`, the P-CAD
ASCII export, which Altium opens and can write back. It is 65 810 lines of
S-expressions — a header, a pad-style library, a netlist and the design body — and
it carries what no Gerber set does: net names.

The new `etcharion-pcad` crate reads the text into a tree of atoms and lists. The
tokenizer handles quoted strings with spaces, parentheses, and 8-bit text, which
P-CAD writes: the real file is not valid UTF-8, so it is decoded lossily rather
than rejected.

The real board parses into six top-level records — `asciiHeader`, `library`,
`netlist`, `pcbDesign` — and the test that checks it runs only when
`ETCHARION_PCAD` points at a board.

Mapping the tree onto `Board` is the next step: pad styles to apertures, design
records to pads and tracks, and the netlist to nets.

Default tests 700; locale keys 2400.

## 0.0.428 — P-CAD pad styles become apertures

A P-CAD board keeps its pads as `padStyleDef` records: one drill diameter and a
`padShape` per layer, either numbered (`layerNumRef 1`) or typed (`Signal`,
`Plane`, `NonSignal`). sample has 1978 of them.

The reader turns each into a `Style` with its drill and its shapes, using the same
`ApertureShape` the other formats produce: an ellipse becomes a circle when its two
sizes match and an obround when they do not, a rectangle becomes a rounded
rectangle with no radius, and a thermal relief is drawn as its outer circle.
`shape_on(layer)` answers what a copper layer holds, falling back to the signal
shape when the style names no layer of its own.

Default tests 702; locale keys 2400.

## 0.0.429 — P-CAD layers: eleven names, two of them copper

The `layerDef` records give a layer its name, its stack number and its kind, and
they sit beside the design header as often as inside it, so both levels are walked
in file order.

sample lists 11 layers and exactly 2 signal layers — the same count the Gerber X2
set of the same board produces, which is the first agreement between the source file
and its fabrication output.

The design body itself — 4832 `line` records, 528 `via`s, 312 `pattern` placements,
74 `pcbPoly` polygons and 125 `apertureDef` entries — is the next step.

Default tests 704; locale keys 2400.

## 0.0.430 — P-CAD apertures and vias, and the first net names

The design body's two simplest records are read now: `apertureDef` (a D-code, its
shape and its drill) and `via` (its style, its centre and, crucially, its net).

```
pcad: 125 apertures, 528 vias, 123 nets on vias
```

Both counts match what the file declares, and the vias carry 123 distinct net
names — the thing no Gerber set has. That is what makes the source file worth
reading at all: net-aware DFM without a separate netlist.

Default tests 706; locale keys 2400.

## 0.0.431 — A P-CAD design becomes a board

The reader now assembles what it has into an `etcharion-model` board: 11 layers,
2 of them copper, the aperture dictionary attached to the copper, and every via
flashed on both sides.

```
pcad: board 11 layers, 2 copper, 528 vias on a side, 1056 objects
```

A via's shape comes from its pad style (`D40` finds `D40.PS`), falling back to a
small circle when the style is missing. Traces, placement patterns and polygons are
still to come; with them the file opens as a board and joins the four-way
comparison.

Default tests 708; locale keys 2400.

## 0.0.432 — P-CAD placements: 312 components, 147 of them on the bottom

A `pattern` record names the footprint, the reference designator, the origin, the
rotation and whether the part is flipped, and holds the footprint's own graphics
inside it. Only the placement itself is read here; the nested graphics are skipped.

```
pcad: 312 placed patterns, 147 on the bottom
```

Both numbers match the file's own record count, and the split between sides is what
a bottom-side half of the board should look like.

Default tests 710; locale keys 2400.

## 0.0.433 — P-CAD traces land on the board: 4 832 of them

The board's own copper is not in the footprint graphics where the earlier reading
looked: it is the `layerContents` records that sit directly in `pcbDesign`, one per
layer number, each holding `line` traces with a width and a net name and `pcbPoly`
pours. The footprint's graphics use the same record name, but nested inside
`patternGraphicsDef`, so only the direct children count.

```
pcad: board 11 layers, 2 copper, 4832 traces, 3040 objects on a side, 5892 total
```

The 4832 traces are exactly the number of `line` records in the file. With 528 vias
flashed on both sides, the board now has copper to look at.

Default tests 710; locale keys 2400.

## 0.0.434 — A P-CAD board opens in the application

`cli::load` recognises the `ACCEL_ASCII` banner in a `.pcb` file and reads it with
the new crate. The banner is the only reliable marker: the extension is shared with
every CAD package's binary format, so the bytes decide, not the name.

```
Top        2677 objects  Copper Top
Bottom     3040 objects  Copper Bottom
Board        42 objects  Outline
...
pcad: 4832 segments, 1056 shapes, 48 triangles, 1.004 ms a frame
```

The board renders: 4832 traces, 1056 via flashes (528 vias on two sides), and it
draws in a millisecond. That makes four formats the viewer opens from the same
design: Gerber X2, ODB++, IPC-2581 and the P-CAD source.

Default tests 710; locale keys 2400.

## 0.0.435 — Footprints and pours: the board gets its parts

Two gaps closed. A footprint is a `patternDefExtended` holding one `patternGraphicsDef`
per variant (`Primary`, `HorL`), each with a `multiLayer` pad block and per-layer
`layerContents` of lines and polygons. A placement names the footprint, the variant,
the point, the rotation and whether it is mirrored; the shapes are mirrored, rotated
and translated into place. Pads become flashes whose aperture is the pad style's
shape for that layer.

Pours are the `copperPour*` records in the board's own `layerContents`: each holds
`island` areas with their own outline, drawn as regions.

```
pcad: 8974 objects — 6173 traces, 2706 flashes, 28836 triangles, 1.42 ms a frame
```

Against 5892 objects and 48 triangles before, that is the parts and the copper pours.

Default tests 710; locale keys 2400.

## 0.0.436 — P-CAD pad styles are looked up by their exact name

A pad style reference keeps its bracket suffix: `08E14 [1]` is a style of its own,
and the library holds 1542 such names. The reader was stripping the suffix and then
looking up `08E14`, which often does not exist, so those pads fell back to nothing
and the ones that did draw took a neighbouring style's shape. The exact name is
tried first now, with the stripped one as a fallback.

sample gains 270 flashes (2 706 → 2 976) and its pad shapes come from the style the
board names. Placements also become `Component` records with their reference, side,
position and rotation — 312 of them, which reports and DFM can use.

Silkscreen text is still missing and is not a placement error: P-CAD stores it as
`attr "RefDes" "C4" …` and `text` records with a stroke font reference — 447
designators and 57 notes — not as geometry.

Default tests 710; locale keys 2400.

## 0.0.437 — Cut pads draw under flashes, and draws are dimmer than pads

Two drawing corrections found by comparing formats on screen.

The `gated` pass — pads cut by their drill — ran after the flashes of its layer, so a
cut pad could paint over its neighbours. It runs before them now, and the order inside
a layer is regions, draws, cut pads, flashes.

The trace colour was the file's own draw colour and the pad colour its flash colour,
which are usually the same, so a screenshot could not say which object was which. Draw
is dimmed to three quarters: flashes — pads and vias — read as the brighter layer.

Default tests 710; locale keys 2400.

## 0.0.438 — ODB++ pads: squares and rounded rectangles were being dropped

A layer's features declare their symbols inline as `$<id> <shape>`. Two of the shapes
were not read: `s<side>` — a square pad — and `rect<w>x<h>xr<r>` — a rectangle with a
corner radius, whose third field made the pair parser fail. Both fell out as unknown
symbols, and an unknown symbol means the pad is dropped, which is what showed up on
screen as missing pads.

On sample's top copper the count went from 995 pads with 244 unknown to **1 239
pads and no unknown**, and the bottom from 834/324 to **1 158 and no unknown**. The
board's flashes go from 3 254 to 4 854.

Both readers print their feature counts when `ETCHARION_DEBUG_ODB` is set, which is
how the loss was found.

Default tests 710; locale keys 2400.

## 0.0.439 — IPC-2581: pads turn, and drill holes become discs

Two things the reader ignored, both visible on screen.

`<Xform rotation="180" />` inside a `LayerPad` is the pad's own orientation; it was
only applied to components, so every rotated pad drew axis-aligned. The parser now
tracks whether a pad is open and turns the aperture it builds, which changes a
rectangular pad's orientation without touching its size.

`<Hole>` records — 763 of them on sample — sat in the drill layers' feature sets
and were skipped, so the drill layer had no holes at all. Each is now a circle flash
on its layer, which is what makes a hole read as a hole in the copper above it.

The board goes from 25 752 objects and 3 023 flashes to 26 515 objects and 3 430
flashes; triangles from 27 669 to 123 615 as the pads' turn puts their corners into
the regions.

Default tests 710; locale keys 2400.

## 0.0.440 — The import dialog offers P-CAD ASCII

The dialog listed PADS ASCII, which the loader cannot read, and did not list the
format the loader can: P-CAD ASCII. The list now names `P-CAD ASCII` as a supported
choice; PADS ASCII stays listed but unsupported until a sample arrives.

Automatic detection already reads an `ACCEL_ASCII` file by its banner, so the entry
is a convenience rather than a second path through the loader.

Default tests 710; locale keys 2402.

## 0.0.441 — IPC-2581 pads take their own location, not the part's

`<Location>` inside a `LayerPad` was read after the component and the pin had already
claimed it: the parser let a component's location win, so a pad inside a part either
lost its place or took the part's origin. The pad's location is decided first now.

sample's object count does not change — the pads were already there — but they sit
where the file puts them instead of at the component origin, which is what the
scattered squares on screen were.

Default tests 710; locale keys 2402.

## 0.0.442 — A board can be rendered to a file without a window

Checking what a format looks like meant opening the viewer and describing the screen,
because the session runs on Wayland and no capture tool is installed. The renderer
already draws into a texture, so it can just as well draw into a file:
`etcharion-app shot <board> --size 1400x800 --out picture.ppm` renders the board once,
reads the pixels back and writes a PPM.

A PPM needs no encoder, which keeps the dependency list as it was; a converter turns it
into a PNG when a picture is what one wants to look at. The same path gives a test a
stable image to compare against, which the window cannot: a compositor paces the window
to the monitor.

Default tests 710; locale keys 2402.

## 0.0.443 — IPC-2581 drill layers are drill layers

The `<Hole>` records were read, but they sat on layers the reader had classified as
documents, and only a drill layer cuts the pads above it. A layer whose name holds
"drill" is a drill layer now, whatever its `layerFunction` says, so the holes cut the
copper instead of being filed away.

The image shows the difference: the copper carries its drill openings again.

Default tests 710; locale keys 2402.

## 0.0.444 — One layer at a time can be rendered

Comparing two exports of one board means comparing one layer of each, and the picture
held every layer at once. `shot --only <index>` hides all but one layer, which is what
turned "the pads are missing" into "the pads are there, buried in a solid pour": the IPC
top copper alone shows the same 1 239 pads as the Gerber and ODB++ exports.

Default tests 710; locale keys 2402.

## 0.0.445 — An IPC-2581 pour keeps the cutouts that open it

`<Contour>` holds a `<Polygon>` and the `<Cutout>` elements that open it. The reader took
the polygon and dropped the cutouts, so every pour arrived solid and swallowed the pads
that sit on it: the top copper of sample had its 1 239 pads, but they were visible only
as a shade of red against the plane.

Cutouts now travel with their polygon as its rings, so the pour gets its clearance and
the pads read as pads. 211 cutouts on that board.

Default tests 711; locale keys 2402.

## 0.0.446 — IPC-2581 pads described by their outline are read

728 of sample's 5 639 pads point at a primitive whose `<EntryStandard>` holds a
`<Contour>` instead of a `<Circle>` or `<RectCenter>`; the reader had no branch for it, so
those pads were dropped at the dictionary lookup.

An outline collected inside an entry becomes an `Outline` aperture now, and a pad's
`<Xform>` bakes its angle into the points, because an explicit outline has no rotation
field to carry. The board goes from 26 515 objects to 27 243; the pads appear on top
copper where the exports had them.

Default tests 712; locale keys 2402.

## 0.0.447 — `shot --only` takes a layer name

Comparing two exports layer by layer meant looking the index up in another window and
counting rows. `--only "Top Layer"` now matches a layer by the name in the stack, and an
unknown name fails instead of silently drawing every layer.

Default tests 712; locale keys 2402.

## 0.0.448 — A merged pad keeps its own geometry

IPC-2581 puts a layer's artwork in `LayerFeature` and its pads in `PadStack` elements,
so the reader collected the pads per layer name and appended them to the layer at the
end. An object names its points by index into its own layer's array, and appending the
objects without the array left every pad reading whatever sat at that index: sample's
top copper drew its 1 239 pads at the positions of a few hundred others, which is the
scatter of red pieces a screenshot showed while the paste layer — read in one pass —
looked right.

`Layer::absorb` now moves the side tables with the objects and shifts every offset. The
same file renders as the Gerber export does, pads and vias included.

Default tests 714; locale keys 2402.

## 0.0.449 — Pads draw over traces, whatever shape they are

A flash whose aperture is an outline — the `POLYLINE_*` primitives of an IPC-2581 export
and every non-box pad of the other formats — went to the outline buffer, which the
renderer filled before the traces. A trace reaching such a pad then crossed it and the
pad read as a shape with a scratch through it, which is what the zoomed top copper of
sample showed.

Pads are drawn after the traces and the drill pass now, so a pad covers the copper that
reaches it, as it does in the file and in the Gerber export.

Default tests 714; locale keys 2402.

## 0.0.450 — Flash and draw are two colours, not a shade apart

A layer drew its pads and its traces in one colour, with the traces dimmed a quarter so a
screenshot could tell them apart. On a copper layer with a pour that left almost nothing:
the plane, the traces and the pads sat within a few percent of one another.

The defaults are two hues per slot now — top copper red pads on an amber plane, bottom
copper blue pads on a cyan one — and the renderer no longer dims the draw colour, so what
the layer table shows is what the canvas draws.

Default tests 714; locale keys 2402.

## 0.0.451 — `shot --bounds` puts two exports on one scale

Comparing two exports of one board pixel by pixel needs one camera: each picture fits the
board to its own extents, and half a millimetre of difference moves every edge by twenty
pixels at the zoom the pour needed. `shot --bounds x0,y0,x1,y1` fixes the frame, so the
two pictures can be subtracted and the differences read instead of guessed.

Default tests 714; locale keys 2402.

## 0.0.452 — An IPC-2581 line reads the width of its own descriptor

The width of a trace comes from `<LineDesc lineWidth>`, and the reader only took it when
the descriptor sat inside a dictionary entry for later reference. Exporters also write it
inline, inside the `<Line>` itself, which sample does 20 965 times: every trace of the
board fell back to 0.1 mm, so an 0.254 mm track and an 0.085 mm one drew alike.

A descriptor inside a line now sets that line's width. The bottom copper of the board
matches the Gerber export track for track, widths included.

Default tests 715; locale keys 2402.

## 0.0.453 — A Gerber clear area cuts the copper drawn before it

A Gerber film paints in order, and an object drawn with `%LPC*%` erases what came before.
Exporters use that for a polygon pour: the pour is one region, and the clearance around
every pad and track is a clear region written after it. The reader marked those objects
and the renderer skipped them, so the pour stayed solid, swallowed the tracks and hid the
pads. On sample the top copper showed as a plane with pads floating on it while the
same board's IPC-2581 and ODB++ exports showed a poured, cleared layer.

The reader resolves the polarity now: a clear area is subtracted from the regions drawn
before it, and the clear objects themselves are dropped. Cutting happens in the reader
because the renderer keeps objects by kind rather than in file order, so it cannot paint
an erase at the right moment.

`etcharion-gerber` gains its allowed `geom` edge for the boolean. Top copper of the board
now matches the other two exports; the heavy KiCad board still parses at the same speed.

Default tests 716; locale keys 2402.

## 0.0.454 — IPC-2581 arcs are drawn

A `<Arc>` carries both ends, the centre and a direction, and the reader counted it as a
feature it did not model: sample has 211 of them on its silkscreen, so every rounded
corner of a part outline was missing from the picture.

The arc is sampled into the polyline the renderer strokes, spaced at a twentieth of a
millimetre, and keeps the width of its own `<LineDesc>`. The board goes from 27 243
objects to 27 454.

Default tests 717; locale keys 2402.

## 0.0.455 — Gerber transforms and step-and-repeat are applied

`%LM*%`, `%LR*%` and `%LS*%` — mirror, turn and scale — and `%SR…%` — a repeated block —
were counted as commands the reader did not apply. A panelized Gerber carries `SR` and a
file written for a rotated insertion carries `LR`; both arrived with every copy in the
same place.

The three transforms now apply to the coordinates, and a flash rebuilds its aperture under
the transform: a rectangle or an obround keeps a rotation and two sizes, so turning and
scaling it stays exact. `SR` copies the block at each offset when `%SR*%` closes it. A
macro aperture cannot be rebuilt that way and is counted in `unsupported_commands`
instead of being silently drawn unturned.

Default tests 720; locale keys 2402.

## 0.0.456 — A curved contour step is an arc

`<PolyStepCurve>` closes a contour with an arc — the rounded corner of a plane, the rim of
a pad — and the reader only knew `PolyBegin` and `PolyStepSegment`, so a contour that used
one lost the curve and left a straight cut. The step is sampled from the current point to
the one it names, around the centre it gives, in the direction it asks for.

Default tests 721; locale keys 2402.

## 0.0.457 — A macro pad turns with the board too

`%AM` macros are not a corner case: the export set of sample defines 108 of them and
points 323 `%ADD` codes at them, all Altium's `ROUNDEDRECT` pattern for a rounded pad.
The reader evaluates every one — `unknown_macros` is zero — and draws the result.

The transform added in 0.0.455 refused a macro, because a macro is a list of primitives
rather than one shape. That would have drawn such a pad unturned in a file that also
carried `%LR*%`. The list transforms primitive by primitive now: a circle keeps its
centre and diameter, a rectangle its centre, sizes and rotation, a polygon its points.

Default tests 722; locale keys 2402.

## 0.0.458 — ODB++ arcs and the symbols that were left out

An ODB++ layer writes an arc as `A` with two ends and a centre, and the reader knew only
`P` and `L`: sample has 211 of them on its silkscreen, so the rounded corners of part
outlines were missing, exactly as they were missing from IPC-2581 until 0.0.454.

The sampler now lives in the model — one spacing, one cap on segments, one rounding, so
all three formats produce the same curve — and ODB++ uses it. The symbols `h` (hole),
`donut_r`, `e`/`el` (ellipse) and `oct` are read too; `th` (thermal) stays unknown rather
than guessed from four numbers whose meaning differs between writers.

Top silkscreen of the board now holds 5 111 objects, the same count as the Gerber export.

Default tests 726; locale keys 2402.

## 0.0.459 — Gerber image commands and block apertures

The last two commands the reader counted as unsupported are read. The image commands —
`%IP*%` polarity, `%OF*%` offset, `%SF*%` scale, `%MI*%` mirror, `%AS*%` axis select and
`%IR*%` rotation — fold into the transform that `%LM/%LR/%LS` already used, so a file that
moves its whole image arrives where it says.

`%AB*%` block apertures are a second image inside one D-code: the reader builds the block
in a temporary layer with the same code that reads a file, and a flash of that D-code
replays the block's objects at the point. A block that draws a hundred strokes therefore
stays one aperture, which is what the format means.

`unsupported_commands` is now zero for every file in the corpus, and the only count left
in the reader is a malformed numeric field.

Default tests 729; locale keys 2402.

## 0.0.460 — Gerber reads incremental coordinates and the legacy unit words

`G90`/`G91` switch between absolute and incremental coordinates, and the reader assumed
absolute throughout: a file written in steps drew its second object at the same place as
its first. `G70`/`G71` are the old unit words — a file may state inches there instead of
in `%MO*%`, and the units of every coordinate then change with it.

Both are read. Neither appears in the corpus, which is why the reader had never needed
them; the test drives both through it.

Default tests 730; locale keys 2402.

## 0.0.461 — A routed Excellon arc is stroked as a curve

A routed drill file cuts slots with `G01`, and the reader took only that: a `G02`/`G03`
line follows a circle whose centre is `I`/`J` from the tool's position, and it fell out,
so a curved slot arrived as a straight gap — or as nothing.

The arc is sampled with the model's sampler and each segment is stroked with the tool, the
same way a straight slot is. The corpus has no routed arcs; the test drives a quarter
circle through the reader.

Default tests 731; locale keys 2402.

## 0.0.462 — ODB++ attribute lines are metadata, not skips

A features file marks every object with `&<id> <name> <value>` attribute lines, and the
reader counted each one as a feature it did not know: the silkscreen layer reported 181
skipped lines, all of them names.

Attributes join `F` (a count) and `@` (a net) as metadata. Every layer of the board now
reads with `skipped 0` and `unknown 0`.

Default tests 731; locale keys 2402.

## 0.0.463 — A self-closing IPC-2581 arc is an arc

`<Arc ... />` written without children carries its ends, centre and direction as
attributes, and the reader counted it as a feature it did not model. An arc written either
way is one arc now, and `skipped` no longer moves on this board.

Default tests 732; locale keys 2402.

## 0.0.464 — The four-format test compares copper, not the frame

The parity test compared the bounds of the whole scene, and the P-CAD source draws a frame
the exports do not, so the four formats differed by 5.2 mm in Y and the test failed
whenever it was enabled — it needs `ETCHARION_FIXTURE`, so the gate never saw it.

Copper against copper the four agree: Gerber, ODB++ and IPC-2581 land on
94.851 100.635 267.000 199.461 mm, and P-CAD on 199.566, a tenth of a millimetre out. The
test also runs now, which is the point of a test.

Default tests 732; locale keys 2402.

## 0.0.465 — ODB++ thermal and triangle symbols, and text

Two symbol kinds and one feature kind were left. `th<outer>x<inner>x<gap>x<spoke>` is a
thermal relief: the four numbers become the model's thermal, with the spoke width turned
into an angle at the outer rim. `tri<w>x<h>` is a triangle, which the model draws as a
three-vertex polygon.

`T` is text: a position, a font name, a polarity, an orientation and the string. The size
lives in the `fonts/` section, which this reader does not load, so a name ending in a
number gives the cap height and anything else falls back to a millimetre. The text is
drawn with a stroke font the model now carries — a 4x6 cell, capitals, digits and the
punctuation of a reference designator — so a text feature appears where the file puts it
instead of vanishing.

Default tests 736; locale keys 2402.

## 0.0.466 — Gerber reads the deprecated image offset and the layer name

`%IO*%` is the older spelling of `%OF*%` — an image offset — and it was ignored, so a file
that moved its image arrived displaced. `%LN*%` states the layer's name in the file
itself, which is better than the one an extension suggests, and it now names the layer.

The remaining legacy words, `%IN*%` (image name) and `%PF*%` (plotter film), carry no
geometry and stay ignored; the format page records that.

Default tests 738; locale keys 2402.

## 0.0.467 — A macro that draws one ring becomes an outline

Altium writes a rounded pad as a macro of two rectangles and four circles, and the reader
kept that list. The model can hold a ring as well, and a ring is the better shape: it
transforms as points under `%LM/%LR/%LS` at any angle, it unions with the boolean kernel,
and picking and DFM already understand it.

The parts are unioned with `geom`; when the result is exactly one ring without holes it
replaces the macro with an `Outline`. Seven to ten apertures per file fold this way in the
corpus. Two islands or a hole keep the macro, because an outline is one ring.

The written file stays valid — the writer renders an outline as a one-primitive `AM`
macro — and the legacy byte parity still passes.

Default tests 741; locale keys 2402.

## 0.0.468 — ODB++ draws text with the job's own font

A `T` feature names a font and leaves the shapes in `fonts/standard`, and the reader drew
it with a font of its own. The job's font is read now: `XSIZE`/`YSIZE`/`OFFSET`, then each
`CHAR` … `ECHAR` run of `LINE x1 y1 x2 y2 …` records, 94 glyphs in this job. A text feature
draws those strokes, scaled to its height, with the stroke width the file states.

sample carries no `T` feature — Altium wrote its silkscreen as strokes, which is why the
ODB++ and Gerber silkscreens already agree object for object (5 111 each) and look the
same. The font reading matters for a job that does use text.

The height still comes from the font name, because a `T` record states no size; a name
ending in a number gives it and anything else falls back to a millimetre.

Default tests 744; locale keys 2402.

## 0.0.469 — A P-CAD measure carries its unit

Altium's P-CAD ASCII export writes every measure with a unit: `(pt 100mil 0mil)`,
`(width 6.693mil)`, and in one place `(pt -0.00001 mm 0.0 mm)` with the unit as its own
atom. The reader parsed atoms as bare numbers, so `100mil` failed and became zero: the
whole board collapsed into a 0.6 mm square with a single flash in the middle, which is
what an import of `pcad acii/sample.PCB` looked like.

A measure is read in millimetres whichever way the unit is written; a bare number stays a
count (`padNum`, `layerNum`, `rotation`). That export now reads as 9 183 objects in
197.797 × 100.022 mm, against the native file's 9 244 in the same box.

Default tests 745; locale keys 2402.

## 0.0.470 — P-CAD grows its drill, mask and paste layers

P-CAD keeps no geometry for any of the three: a hole is a diameter on the pad or via style,
and a mask or paste opening is a design rule the ASCII export does not write. The reader
makes them, and the exports of the same board say how close it lands:

| Layer | P-CAD reader | Gerber export |
|---|---:|---:|
| Drill | 762 | 762 (ODB++) |
| Top mask | 1 248 | 1 253 |
| Bottom mask | 1 156 | 1 158 |
| Top paste | 460 | 466 |
| Bottom paste | 384 | 385 |

Two side rules had to be right for that. A style states "not on this layer" with a
zero-size shape, so a pad is asked for the side the placement puts it on — and a flipped
placement asks the style for the other copper side, which also stops surface-mount pads
from being drawn twice. Mask openings come from pads and vias; paste only from a pad whose
style draws on one copper side, the shape of a surface-mounted part.

Default tests 747; locale keys 2402.

## 0.0.471 — P-CAD turns pads with their part and reads the pour outlines

Two geometry faults, both visible at a glance. A placed part states a rotation and the
reader moved the pad's centre but not its shape, so a long pad turned ninety degrees was
drawn across the gap it had been turned out of. The style now turns with the placement,
in quarter turns, and the aperture cache keys on the turn.

Pours were dropped altogether: a `copperPour95` record holds its filled outline as a
`pcbPoly` child, and the reader only looked for `pcbPoly` directly under a layer's
contents. Both are read now, and the outline arrives as a region — 26 more regions on the
top copper of this board, which is what the layer was missing.

Counts against the Gerber export of the same board: top copper 3 413 of 3 410, bottom
3 678 of 3 685.

Default tests 747; locale keys 2402.

## 0.0.472 — A P-CAD pour is filled with clearance

A `copperPour95` record is an outline and a spacing rule, not a filled plane: the tool
computes the fill. The reader took the outline as the copper, so on the first picture the
plane arrived as a solid slab that swallowed every trace it had been poured around — the
board looked wrong in a way that no other export had.

The fill is computed here now: every trace is stroked and every pad grown by the pour's
own spacing, and that set is subtracted from the outline with the boolean kernel. The
clearance set depends only on the spacing, so it is built once per layer; without that the
board took four minutes to open, with it 0.84 s.

`etcharion-pcad` gains its allowed `geom` edge for the kernel.

Default tests 747; locale keys 2402.

## 0.0.473 — A P-CAD pour outline is not copper

The reader added a pour's outline twice: once as a bare region while walking the layer's
contents, and once as a filled region with clearance. The bare one drew first and had no
holes, so the plane came out solid over every trace it had been poured around — the top
side looked like an untouched slab with pads floating on it.

The outline is no longer copper on its own; only the fill is added. The top copper of this
board now reads as the Gerber export does, with the clearance channels between its traces.

Default tests 747; locale keys 2402.

## 0.0.474 — A P-CAD pad carries its own turn

A footprint states a turn on each pad of its own — `(pad … (rotation 270.0))` — beside the
turn of the placement, and the reader used neither. A pad of a rotated part was drawn
axis-aligned across the gap it had been turned out of, which is what made the top side
look wrong in patches.

The two turns add up (reversed for a flipped placement) and the aperture is rebuilt for
the quarter turn. The rounded shape `RndRect` is read as a rounded rectangle with a
quarter of the short side as its radius — the roundness the other exports show — and
`Rect`/`Polygon` as a plain rectangle.

Default tests 747; locale keys 2402.

## 0.0.475 — A flipped P-CAD placement draws on the other side

A footprint's artwork is keyed by layer number, and a part placed on the bottom still
named the top layers, so every part put its outline on the top side: the silkscreen came
out in one layer, top and bottom mixed. A flipped placement now swaps each layer for its
counterpart by name — silk to silk, mask to mask, copper to copper.

Top silk 1 363 → 767 objects, bottom silk 47 → 644, which follows the 165 parts on top and
147 below.

Default tests 747; locale keys 2402.

## 0.0.476 — P-CAD text and reference designators

A P-CAD silkscreen is mostly letters: `(text (pt …) "R21" (textStyleRef "T:H61W10"))` in a
footprint, the design's own captions, and each part's reference designator kept as an
attribute of the placement. None of them were read, so the silk was a set of empty
outlines.

Text is drawn with the model's stroke font at the height and stroke the style names, with
the part's turn, and a reference designator goes on the silk of the side its part sits on.
Top silk 1 000 → 3 427 objects, bottom 734 → 2 920.

The glyph cell is flipped onto the baseline, which also fixes the vertical mirror ODB++
text had.

Default tests 750; locale keys 2402.

## 0.0.476 — P-CAD text and reference designators

A P-CAD silkscreen is mostly letters: `(text (pt …) "R21" (textStyleRef "T:H61W10"))` in a
footprint, the design's own captions, and each part's reference designator kept as an
attribute of the placement. None of them were read, so the silk was a set of empty
outlines.

Text is drawn with the model's stroke font at the height and stroke the style names, with
the part's turn; a reference designator goes on the silk of the side its part sits on. Top
silk 767 → 3 427 objects, bottom 695 → 2 924. The pour fill moves to its own module so the
board builder stays inside the size limit.

Default tests 750; locale keys 2402.

## 0.0.477 — P-CAD text keeps its angle, mirror and justification

KiCad's `pcb_io/pcad/pcad_text.cpp` settles three things a P-CAD text record states and
this reader ignored: the angle is given clockwise against the board, `isFlipped` mirrors
the run (and turns it by `360 - angle`), and `justify` says which corner of the text box
the point names — `UpperRight` hangs the run below and to the left, `Center` centres it.

All three are read and applied. Design captions, footprint texts and reference
designators share one drawing call that takes a `Style`: anchor, angle, cap height, stroke,
mirror, justification.

Default tests 750; locale keys 2402.

## 0.0.478 — The import conventions get a home

Five readers turned the same foreign data into the same model and solved the same problems
again each time. This round names the shared shapes and writes down the checklist:

- `etcharion_model::import` — a measure with a unit (`30mil`, `-0.00001 mm`, a bare number
  in the file's own unit) and a `Placement` (origin, turn, flip) with one rule for every
  shape of a footprint.
- `docs/formats/import-conventions.md` — units, layers and sides, placement, pads, text,
  drill, mask and paste, pours and polarity, the import report, determinism; each rule with
  the incident that produced it and the test that holds it, plus a table of what each
  reader covers today.

P-CAD is the first reader on the shared code: its s-expression numbers go through the
shared measure parser and its placement through `Placement`, so pads, silk, text and the
drill layer move by one rule.

Default tests 754; locale keys 2402.

## 0.0.479 — Auditing the working readers against the checklist

With the conventions written down, the four working readers were read against them again.
Two gaps were worth closing and one was worth recording:

- **IPC-2581 stated its units once.** Only `<CadHeader units>` was read, so a file that
  gives a dictionary its own units — which the standard allows — was read in the header's
  units. Each dictionary's units apply inside it and are restored after.
- **Excellon `R#` was ignored.** A repeat line states that the last hit happens again; it
  is read now, with the count capped so a stray number cannot fill memory.
- **Gerber clear areas are subtracted from regions only**, not from traces and pads that
  were drawn before them; that stays a recorded limit, and the image of every export in the
  corpus agrees with the others, so it is not a visible fault yet.

Everything else on the checklist already held: units per format, layer and side mapping,
aperture and symbol resolution with unknown counters, drill layers, mask and paste from the
file, pours and polarity, and deterministic ordering.

Default tests 757; locale keys 2402.

## 0.0.480 — A clear area over a trace is counted, not silent

Gerber clear polarity is resolved against regions only: a trace or a pad the file erases
stays. That is a limit of the reader, and until now it was invisible — a layer could be
read partly and report nothing.

`ParseStats::clear_over_artwork` counts the traces and pads a clear area covers: a point of
the object lies inside a ring drawn after it. A clearance is drawn *around* what it
protects, so this is exactly the case the file means to remove, and not the normal one.

Every file of sample reports 0, which is why its picture already matched the other three
exports. The count is on the `parse` line and in the format page, so the next file that
needs the full subtraction says so instead of looking fine.

Default tests 758; locale keys 2402.

## 0.0.481 — A calibration tool for P-CAD text, and the rule it found

Text orientation was being guessed at from pictures. `etcharion-app texts <file> [--string S]`
now lists every string a design carries — caption, footprint text, reference designator —
with the angle the file states, its justification, the mirror and flip flags, the anchor in
board millimetres and the box the string covers once drawn. The box is measured by drawing
the string with the same call the reader uses, so the tool cannot disagree with the picture.

The first run settled the rule: P-CAD states a text angle clockwise, so a stated 90° draws
as −90 on the canvas. `sample` at 90° covered `[253.31 156.59 255.85 176.07]` — hanging
below its anchor where the Gerber export has it climbing above; with the sign flipped it
covers `[250.77 176.07 253.31 195.54]`, which is the export's box.

Default tests 761; locale keys 2402.

## 0.0.482 — P-CAD says what it could not model

The last row of the checklist for the last reader. `to_board_reported` returns the board
with a `PcadStats`: pads whose style name is in no style definition, pads whose style has
no shape on the layer they land on, strings whose text style is missing, pours whose fill
the kernel refused.

The app puts them in one status line — `not modelled: 2 pads without a style, 3 pours
unfilled` — and stays silent when the list is empty. Both files of sample report nothing,
which is what the picture shows: every pad found its style, every string its height, every
pour its fill.

Default tests 765; locale keys 2402.

## 0.0.483 — An import can add to the open board

Comparing two exports of one design meant opening one, writing down what the silkscreen
looked like, opening the other and remembering. The import dialog now has a box, "Add to
the open board": the chosen files are read on the worker as before, then merged into the
board on screen instead of replacing it.

A merged layer keeps its own name and colour, so a silk layer of one format and a silk
layer of another lie on top of each other and can be told apart by colour; a name already
taken gets a suffix. Components, library items and the stackup come along, and the document
keeps its name.

The open board travels into the worker as a snapshot, so the merge and the scene rebuild
happen off the interface thread, as every other load does.

Default tests 766; locale keys 2406.

## 0.0.484 — A merged layer gets a colour of its own, and `shot --add`

Merging two exports put two silkscreens of the same side on the board in one colour, which
defeats the comparison the merge exists for. A layer that arrives onto a layer of its own
kind and side now takes a rotated hue: the second silkscreen is green against the first
one's white, the second top copper magenta against red, and so on.

`shot <base> --add <export>` merges further exports into one picture, so the comparison
needs no window: `shot pd-cad --add gerbers` renders the P-CAD board with the Gerber layers
over it, each in its own tint.

Default tests 766; locale keys 2406.

## 0.0.485 — The import box sits where the row ends

The "add to the open board" box moved to the end of the dialog's button row, after
`Import`, so the row reads `Cancel · Import · Add to the open board` and the box does not
push the buttons apart.

`texts` also prints the record's own anchor beside the placed one, which is what told the
next problem apart: a footprint text is stated in the part's frame and a caption in the
board's, and the listing had been calling both "design".

Default tests 766; locale keys 2406.

## 0.0.486 — The add box reads before the buttons

The box decides what `Import` will do, so it sits at the start of the row: `Add to the open
board … Cancel · Import`. Between the two buttons it looked like a third action.

Default tests 766; locale keys 2406.

## 0.0.487 — A footprint's text angle belongs to the part

The calibration tool listed every `text` node in the tree as a design caption, including
the ones inside footprints, and those carry coordinates in the part's frame: the first run
showed captions at `[-0.6 0.8]` millimetres, which no board has. Captions now come from
`pcbDesign/layerContents` only, and footprint texts from the placements.

With the listing honest, the rule fell out of one line: a footprint's text angle is stated
in the part's frame, so it adds to the placement's turn — `(pad … (rotation 270))` on a part
turned 90 reads across the board, which is where the export has it. Design captions stay
absolute.

Silkscreen of both sides now overlie the Gerber export's: `overlay_top.png`, `overlay_bot.png`
(yellow P-CAD, cyan Gerber, white where they agree).

Default tests 765; locale keys 2406.

## 0.0.488 — A designator's angle is stated against the board

The previous entry added a part's turn to the angle of its text. That was wrong, and the
silk of both sides went sideways because of it: every designator on a turned part read at
ninety degrees to where the export draws it.

The rule that holds is the one the conventions page already stated: a text angle is stated
against the board. A varistor placed at 90 whose designator says 270 reads up the board, not
across it — the two do not cancel. The placement still moves the *anchor*, because the
attribute's point is stored in the part's frame, but it does not turn the string.

Checked on both references at once: the Gerber export draws `C23`/`C27` up the board and so
does the made board, and the same holds for the connector names and the board captions.

Default tests 765; locale keys 2406.

## 0.0.489 — The made board says which strings are ours

Photographs of both sides of the finished board change the question. The strings the P-CAD
file has and the export does not — the connector names `8RU1…8RU6`, the diode names
`8VD2`/`8VD3`, `8T1`, `6R5`, `6R6` — are all on the made board. The reader is right to draw
them and the export is the one that lost them, so they stay.

The other half of the comparison needs a caveat now written down: the exports live in
`Imported sample.PrjPcb`, so Gerber, ODB++ and IPC-2581 come from a re-import rather than
from P-CAD itself. Their pads and the board outline lie on top of ours to within a fraction
of a millimetre, but the designators do not: a designator sits a few millimetres from where
the file puts it, on the other side of its part. Text positions and some text angles are
therefore not evidence about this reader.

Two things the photograph settles against the file's own claims:

- the `Value` attribute is visible in 55 places in the file, and no value is printed on the
  board — nothing is drawn for it, on purpose;
- our glyphs are wider than the board's for the same cap height, so a string runs visibly
  longer than the printed one. That is the model's stroke font, shared with ODB++, and is
  the next piece of work rather than a reader fault.

Default tests 765; locale keys 2406.

## 0.0.490 — A caption fits the frame it was drawn for

The stroke font stepped a full cap height per character, which is a tenth too wide. The
P-CAD file says so itself: the frame around `SAP223P` is 15.6 mm long for seven characters at
a 2.54 mm cap height, and the string ran 16.9 mm — out through its own frame.

The step is now 0.875 heights, which is what those frames measure, and a test pins it. The
same string measures 15.0 mm and sits inside the frame, and `8RU5` comes down from 6.6 mm to
5.9, against the 5.8 the export draws.

The font is shared with the ODB++ reader, which draws its text with the same strokes, so
both formats narrow together.

`texts` also stops adding the part's turn to a designator's angle; the listing had kept the
rule the previous commit removed, so it named an angle the renderer no longer drew.

Default tests 765; locale keys 2406.

## 0.0.491 — Read the original, not the export

The design arrives twice. `src/sample.pcb` is the P-CAD 2006 file; the copy under
`Project Outputs/pcad acii` is Altium's re-export of it, and the re-export is lossy in ways
that look exactly like reader bugs: 57 texts become 38, every `(extent w h)` disappears, the
captions lose `justify Center` and shrink from an `H120` face to an `H75` one, 1 978 pad
styles collapse to 40, and the `XP2` designator is gone.

The reader handles both - the original is millimetres with `[n]` style variants - and a test
now pins that dialect: an `H120` caption with a centred anchor must come out centred on that
anchor, at 3.048 mm of cap height. A caption that reads a little low is a dropped `justify`,
not a wrong angle.

`docs/formats/pcad.md` records the two files, the loss table and what `extent` is for.

Default tests 766; locale keys 2406.

## 0.0.492 — A layer can be counted the way a fabrication report counts it

`parse` said "3 410 objects", which cannot tell a missing flash from a polyline
that swallowed five segments. The statistics now carry the four shapes a report
names - `D03` flashes, `D01` runs split into draws and arcs, and `G36` region
blocks - and print them beside the total.

The counters describe what the *file* asked for, while `objects` describes what
the model kept: a reader that joins a run of `D01` into one polyline, or subtracts
a clear pour and unions the remnants, legitimately ends with fewer objects.

That makes the numbers comparable, and on the sample export set they agree with
an independent fabrication tool on every file: flashes 1 239 / 1 158 / 1 233 /
466 / 385, arcs 112 / 18 / 80, regions 111 / 85 / 27 / 15 / 4 / 2. Only `draw`
differs, by granularity - a writer that splits every polyline reports 9 397 for
`GTL` where the file has 2 156 runs.

Default tests 768; locale keys 2406.

## 0.0.493 — A drill drawing is a picture, not drill data

The IPC-2581 reader decided what a layer was by its name: anything with "drill" in
it became a drill layer. Altium writes two such layers and they are different
things - `Drill Guide` with `layerFunction="DRILL"` and `Drill Drawing` with
`layerFunction="DOCUMENT"` - so the 6 630-object drawing was read as holes and
the board reported 7 393 drills where the file has 763.

The declared function now decides, and the name is only a fallback for a layer
that declares nothing. The board reports 763 holes in 7 tools, which is what the
file's `<Hole>` elements say and what an independent fabrication report says; the
drawing stays a graphic layer.

Default tests 769; locale keys 2406.

## 0.0.494 — A rounded rectangle keeps its pad

`rect<w>x<h>xr<r>` is the symbol family a fabrication tool can silently drop: an
independent report on the Altium-exported test board lost 139 of 1 239 top-copper
pads to it. This reader has drawn the shape as a `RoundedRectangle` for a while,
but nothing pinned it, and an "unknown symbol" is exactly the kind of regression
that shows up as a few missing pads rather than an error.

Two tests now hold it: the symbol parses to a rounded rectangle with its radius,
and a features file with such a symbol yields one pad, no unknowns and a
`RoundedRectangle` aperture. On the real job the counters agree with the file -
1 239 pads, 2 156 lines, 0 unknown on the top copper - so the two readers differ
by design, not by loss.

Default tests 770; locale keys 2406.

## 0.0.495 — A glyph steps by its own width

The font stepped every character by the same amount, so a full stop took as much
room as a digit and a minus as much as an `M`. A glyph now steps by its own ink
plus the gap, and its strokes move left to start at the pen, so `.`, `-` and `:`
sit where they are drawn rather than floating inside a cell.

Nothing on this board changes visibly - its designators are letters and digits,
all of which fill the cell - but a version string or a range (`1.0`, `R1-3`) no
longer stretches by a fifth, and ODB++ text, which carries punctuation often,
does.

The step for a full-width glyph is unchanged at 0.875 of the cap height, because
that number is still unverified: the P-CAD file's own `extent` fields work out to
0.687, an Altium-rendered Gerber's font comes to about 0.76, and only a
registered photograph can say which of them the printed board used.

Default tests 770; locale keys 2406.

## 0.0.496 — The step is the one the captions measure

The stroke font stepped 0.875 of its cap height, which made a caption overrun the
frame it was drawn in. The P-CAD file says what the step is, and it says it twice:
two captions of one face are 16.1163 mm for eight characters and 14.0208 for
seven, so one character is their difference, 2.0955 mm at a 3.048 mm cap height.
Solving the pair gives a glyph ink of 0.475 heights and a step of 0.687.

Both captions now come out at the length the file states - 16.09 against 16.1163,
14.00 against 14.0208 - and fit their frames with a margin instead of running
through the ends. A polarity `+` keeps a width of one cap height, because that is
what its own extent says, and a full stop keeps a minimum so it is not swallowed.

The test states the calibration as a measurement, not a constant: it asserts the
step and both caption lengths against the numbers in the file.

Default tests 771; locale keys 2406.

## 0.0.497 — The drawing fits the photograph to half a millimetre

The photograph can be brought into the drawing's frame by fitting the board outline
- exact in both, and closed - with scale, rotation and offset. On the sample top
side the fit lands at 1.276 photo pixels per render pixel, −90.05°, and traces the
outline along its whole length: the left and right edges, the chamfer, the notch.

What the overlay shows:

- the component outlines and the pad rings sit on the printed ones everywhere, so
  the placement and the sizes are right;
- the two board captions now match the print in length as well as position, which
  is the check `0.0.496` could not make on its own;
- the residual is about 0.5 mm and it is not uniform: the photograph was taken at
  an angle, and a similarity transform cannot absorb perspective.

The last point sets the limit of this method: a per-string offset below half a
millimetre is not measurable from this photograph, so it is a check for gross
error - a wrong size, a whole class of strings in the wrong place - and not a
micrometer. A per-region fit, or a scan, would go further.

Default tests 771; locale keys 2406.

## 0.0.498 — A P-CAD style states a line height, not a cap height

The previous entry fitted the font to the captions' `extent` and got their length
right, but it did it by narrowing the step while drawing the capitals at the full
`fontHeight`. The length was correct and the height was a fifth too tall, so every
string stood taller than the Gerber draws it and leaned on its neighbours.

`fontHeight` is a line height: the capitals reach 0.8 of it. Two renderings agree -
the Gerber export draws an `H50W5` designator (1.27 mm of line) about 1.0 mm tall,
and so does the made board. With the cap at 0.8, the pair that fits the file's own
extents is a glyph ink of 0.59 heights and a step of 0.86, which is where the font
now sits.

The captions keep the lengths the file states - 16.09 against 16.1163, 14.00
against 14.0208 - and stand 2.44 mm instead of 3.05. Overlapping strings on the
board drop from 78 pairs to 70, and the text now carries the same weight as the
Gerber's: the two are the same size in an overlay, and differ only in where
Altium chose to put the anchor.

Default tests 771; locale keys 2406.

## 0.0.499 — The glyphs are drawn, not improvised

The font's shapes were a sketch: a `0` carried a diagonal, a `4` was a vertical, a
bar and a stem - which reads as a Cyrillic `Ч` - and a `7` was a corner with a long
leg. On the board that made `4R1` read as `ЧR1` and `4D1` as something else, and
the silk looked wrong even where every measurement was right.

Every letter, digit and mark is redrawn as a single-stroke face: `0` is a ring, `4`
is a diagonal with a bar and a stem, `7` has a diagonal leg, `M` and `W` have their
middle vertices, `S` curves in two steps.

The face is also monospaced again, and deliberately: the P-CAD extents state one
step whatever character is added, so every glyph takes the same room and its shape
is centred in it. `text_width` now measures the ink exactly - from where the first
glyph's strokes start to where the last one ends - so a centred caption lands on
its anchor and not half a side-bearing to the right.

Default tests 771; locale keys 2406.

## 0.0.500 — A designator's offset is already turned

The designator kept landing a few millimetres off, on top of its neighbour. The
cause is that the reader turned the stored offset by the part's turn, and the file
had turned it already: the `L2220_1` pattern states its designator at `(7.25,
0.375)` and the same pattern placed at 90° states `(-0.375, 7.25)`, which is that
offset a quarter turn round. The `0603R_1` parts say the same thing at 0° and 180°:
`v` and `-v`.

So a designator's anchor is the part's origin plus the stored offset, and the
placement supplies the origin only. String labels on the board drop from 70
overlapping pairs to 33, and `4L1`, `4C1`, `4D1`, `4R2`, `4VT1` now sit beside
their parts instead of on top of them.

This also corrects what `0.0.487` assumed: a footprint's text does turn with its
part, but the *offset written for the instance* is not part of the part's frame.

Default tests 771; locale keys 2406.

## 0.0.501 — A placement names one graphics variant, and the file lists them all

`C6`'s designator sat on its own pad. The placement says
`(patternGraphicsNameRef "HorR")`, and its `patternGraphicsRef` then lists the
attributes of *every* variant - `HorL`, `HorR`, `Primary` - so a reader that takes
the last one gets `Primary`'s offset and angle: `(-0.5, 2.5)` with no turn, where
`HorR` states `(3.75, 2.625)`.

The variant the placement names now decides, with the first one as a fallback for
a file that names a variant it does not list. `C6` lands on its printed position,
as do the other parts of that footprint.

Default tests 771; locale keys 2406.

## 0.0.502 — A footprint's arcs are drawn

A footprint states its rounded silk as `(arc (pt) (radius) (startAngle)
(sweepAngle) (width))`, and the reader had no shape for it: the arcs were dropped
without a count, so an oval pad came out as two loose sides and a rounded outline
as a rectangle with cut corners. The top silk of the test board gains 422 objects
and the bottom 314.

The arc is sampled in the file's own y-up frame - the angle runs
counter-clockwise from +X there - and each sample is placed like any other point,
so a turned part's arc turns with it.

Default tests 771; locale keys 2406.

## 0.0.503 — A glyph is measured from an export

Some formats carry text as strokes and some name a font; a reader that has only
a name has to draw the glyphs itself, and until now the font was hand-drawn,
which is why a P-CAD silkscreen never matched the Gerber, IPC-2581 and ODB++
exports of the same board — those three carry the strokes already, so they agree
with each other and we did not.

The new `glyphs` command measures the face from an export instead. It takes a
silkscreen layer and a list of strings with the box each occupies, groups the
strokes of a line into characters by clustering their centres along the reading
axis, and normalizes every character into one cell: across the step, up from the
baseline, in units of the line's own ink height. A line that runs up the board
is turned into the same cell, and a mirrored line - a bottom silkscreen seen
through the board - is reversed and flipped. The sample kept is the one closest
to what the others draw, with the strokes they do not support dropped.

On the test board the top silkscreen yields 30 characters from 183 strings and
the bottom 19 from 154, and the two agree with each other where they overlap:
the extracted strokes of `R` and `3` sit a median of 0.5 px from the export's
ink in a 1000 px crop. Merging the two files gives 31 of the 32 characters the
design uses; `-` has no box height to measure.

Default tests 773; locale keys 2406.

## 0.0.504 — The face is measured, not drawn

The hand-drawn table is gone. `stroke_font` now carries the glyphs measured from
the Gerber export of the test board by `etcharion glyphs` - 31 characters, all
that board's designators, captions and values use, in the exporter's own shapes.

The pen changed with it. A P-CAD style states a stroke of its own, `T:H60W6`
0.152 mm and `T:H120W12` 0.305 mm, and the export draws every string with
0.254 mm whatever its style says, measured on two strings of different styles as
0.255 mm and 0.261 mm. Every string is now drawn with that pen.

What still differs, measured on `3R13` against the export: the ink height agrees
(1.22 mm both), the string is 3.72 mm long against 3.32 mm, and it sits 0.2 mm
high. The advance is fixed at 0.951 of the cap and the exporter's is not: a `3`
and a `1` do not step the same distance, so the face is proportional and the
table still lays it out monospaced.

Default tests 773; locale keys 2406.

## 0.0.505 — A character steps less than its ink is tall

The face keeps two scales, not one: the ink is 0.951 of the cap height and the
step is 0.89 of it. They were the same in the first cut, which drew every string
about a tenth longer than the export does - `3R13` came out 3.72 mm against
3.32 mm - and the export's own steps say why: on `3R13` the gap between two
glyph centres is 0.98 mm at a 1.01 mm cap, and on `C10` 1.16 mm at 1.22 mm,
while the ink of those strings is 0.97 mm and 1.16 mm.

With the step at 0.89 the same string is 3.48 mm against 3.32 mm, and the two
renders of `3R13` line up by eye.

Default tests 773; locale keys 2406.

## 0.0.506 — A footprint's rounded ends are drawn

A P-CAD footprint states a rounded end as `(triplePointArc (pt …) (pt …) (pt …)
(width …))`: the centre and the two points the arc runs between, in that order.
The reader had no shape for it, so a varistor's oval pad came out as two loose
sides and a SO-8's pin-one notch as a plain edge. The top silk of the test board
gains 694 objects and the bottom 429, and the ovals now close.

The sweep is the one that turns counter-clockwise from the first point to the
second, which puts an oval's cap outside the pad and a notch's bite inside it.

Default tests 773; locale keys 2406.

## 0.0.507 — A line's cap is its tallest character

A line was scaled by the median height of its characters, which is right for a
designator of capitals and digits and wrong for a line of mixed case: `Maxicom`
has five small letters and two capitals, so its capitals came out twice their
size and every glyph measured beside them came out wrong. The scale is now the
tallest cell of the line, with a cell twice the median refused as a stroke of
the artwork rather than a character.

`Maxicom` measures 2.245 mm of ink at a 2.74 mm cap where it measured 1.428, and
its `M` is `m` no longer.

Default tests 773; locale keys 2406.

## 0.0.508 — The glyph file reads back as it was written

`glyphs` wrote a `strokes` key it could not read back: the writer opened the
array twice, so every character came back with no strokes and a merge printed an
empty arm for each. Regenerating the face from scratch therefore wiped it, and
the loss was silent because an empty arm draws nothing.

Two guards now hold it. A written table reads back as the same glyphs - the test
`a_table_round_trips` - and a character with no strokes is reported by name when
the Rust table is printed instead of disappearing.

The window a line is found in changed with it: a stroke belongs to a line when
its box reaches the box the file states, not when its middle does. The first
character of a line often starts just outside that box, which cost `0` its left
side and `1` half its height.

Default tests 774; locale keys 2406.

## 0.0.509 — A style names a face

A P-CAD design names a stroke face per text style, and the reference board names
two: `QUALITY` for the styles its designators use, `Quality` for the variants
that a hundred of its strings point at. The text reader now carries the name
with the style, the model has a `Face` for it, and the face is passed down to
the font, which keeps a table per face.

All of the board's silkscreen turns out to be `QUALITY`, so this changes no
pixel yet: the square table stands in for the round one until it is measured.
What it changes is that the tool can now be told which face to measure -
`glyphs --face Quality` - and the two tables can be filled separately.

Default tests 774; locale keys 2406.

## 0.0.510 — Every line is measured on its own

Cutting one line can go wrong where it touches its neighbour, and a wrong cut
used to poison the character it shared with ninety good lines. `glyphs --each
<dir>` measures each line by itself and writes one file per line, so the lines
can be judged and picked one at a time: 178 of the top layer's 183 and 153 of
the bottom's 154 measure.

Scored against the ink the export draws, the lines sort into two groups: most
cover the ink under them (0.9 and up) and the ones near a neighbour or a caption
fall to 0.2-0.5. Voting the instances of a character against their median then
gives nineteen characters that agree with themselves completely - `0`, `2`, `3`,
`4`, `6`, `8`, `A`, `C`, `D`, `H`, `L`, `T`, `U`, `V` - and six that do not yet
(`1`, `5`, `7`, `9`, `P`, `R`).

The table itself is unchanged: a cut that is wrong for every instance of a
character (the walls of a `0` landing in the next cell) still wins a unanimous
vote, so the cut has to be fixed before the table is rebuilt.

Default tests 774; locale keys 2406.

## 0.0.511 — A line is cut where its ink stops

Counting strokes per cell could not decide where a wall belongs: the wall of a
`0` stands on the very line two cells meet on, so half the measured `0`s lost a
side and the table kept the one that had. The cut now comes from the ink: the
line is profiled along its reading axis, and the cuts are looked for around an
even division of it, each pulled to the emptiest place nearby. A stroke then goes
to the cell holding most of its drawing.

Between them the two changes make the characters whole. Of the fifteen `0`s the
top layer draws, five kept every wall, three lost one and four lost both; the
shape most of them share is now written to the table, which is how every other
character is chosen too. `0K1` draws an octagonal `0` where it drew an open one.

A line also starts where its ink starts now, so a centred string is centred by
what it draws and not by the empty step before its first character.

Default tests 774; locale keys 2406.

## 0.0.512 — A string is never printed upside down

A P-CAD design states a string's turn clockwise, and a turn past a right angle
would print it inverted; the exporter turns those back by half a circle. A
designator stated at 270 in the test file is drawn at 90 and reads up the board,
which is what the export draws, while a caption of the same board stated at 90 is
drawn at 90 as it stands. `C10` and `0RU3` now read the same way in both.

A caption is also drawn smaller than its style states: its capitals reach 0.55 of
the height the style gives where a designator reaches 0.95. `Maxicom` measures
2.60 mm against the export's 2.26 where it measured 3.43.

Against the export the top silk now covers 0.48-0.55 of a zone's ink in the worst
zones, against 0.42-0.56 before, and 102 711 of its 110 667.

Default tests 774; locale keys 2406.

## 0.0.513 — Five characters drawn by hand

`5`, `7`, `9`, `P` and `R` could not be cut from the export: on every line that
carries them the cell next to them takes a wall, and the shape most instances
agree on is a broken one - a `P` with no bowl, an `R` with no leg.

They are now traced on the proportions the measured `0` gives: a cell one step
wide and a cap high, with the 167-unit chamfers the exporter uses. That is the
first hand-drawn part of the face since it was measured, and it is marked as such
in the source; the other twenty-six characters stay measured.

Default tests 774; locale keys 2406.

## 0.0.514 — The walls that would not be cut are traced

`H` lost a wall on every line that carries it, and with it `4`, `5`, `7`, `9`,
`P` and `R` were short of a side; `4H1` printed as `4U11`. Seven characters could
not be separated by any cut tried - by centres, by fixed cells, by the ink, by
the shape most instances share - so they are traced on the proportions the
measured `0` gives and the source says which.

`4H1`, `2R7` and `C35` now draw the letters the export draws.

Default tests 774; locale keys 2406.

## 0.0.515 — The polarity mark is drawn, and a caption is its size again

A `+` designator is a string of its own, and the face had no `+`: every polarity
mark on the board drew as nothing, which is why `4H1+` came out as `4H1`. The
mark is a cross one cap high and one step wide, as the export draws it.

The caption share was set too small on a measurement taken from a cropped render:
against a clean one, `SAP223P` is 2.22 mm of ink in the export and 2.11 mm at
0.78 of its style, where 0.55 gave 1.58 mm.

Default tests 774; locale keys 2406.

## 0.0.516 — The six is drawn whole

The measured `6` kept a bowl a third of a cell tall and a stray stroke across the
middle, so `C26` printed a squashed six. It is drawn on the same proportions as
the other seven: a stem down the left, a bowl below the middle, a cell tall.

Default tests 774; locale keys 2406.

## 0.0.517 — The D, the N and the U are drawn whole

Set against the export, three more characters came out wrong: `D` printed as a
stem with a tick, `N` the same, and `U` carried a stray leg that made it read as
an `R` - the silkscreen's `0U1` printed `1R0` where the export prints `1U0`.
They are drawn on the proportions the other traced characters use.

Default tests 774; locale keys 2406.

## 0.0.518 — A designator's box is its ink grown by a pen

A string's ink in the export sits one pen down and, in the string's own frame,
one pen to the left of where this reader put it. The export gives a designator a
box - the ink grown by one pen on every side - and names that box's corner as the
anchor; a caption states its own extent and is placed by that instead, so the
rule is applied to designators alone.

Measured over the whole silkscreen, in 24 zones of the board:

| Layer | Mean IoU before | after |
|---|---|---|
| Top silk | 0.626 | 0.697 |
| Bottom silk | 0.601 | 0.744 |

The worst bottom zone (0.128) is a pair of small marks at the board's edge; the
regular bottom zones went from 0.31-0.41 to 0.47-0.53.

Default tests 774; locale keys 2406.

## 0.0.519 — A caption hangs from the box it states

A caption carries its own box in the file - `SAP223P` states 14.021 by 4.115 mm,
`Maxicom` 15.238 by 4.522 - and the exporter draws it by that box: the capitals
are half its height, they hang from its near edge and the string starts at its
start, not at the middle of its own ink. This reader centred the ink on the
anchor and scaled the style instead, which put a caption up to a millimetre off
and made `Maxicom` a third too tall.

The lower case was measured wrong as well - every letter stood a full cap high
and the `i` carried a dot half a cap above that, so `Maxicom` printed taller than
its own capitals. The letters are read again from the export's `Maxicom`: an
x-height two thirds of the cap, and a capital `M` that the measurement had left
one and a half cells tall.

Mean IoU of the silkscreen against the export, 24 zones: top 0.697 -> 0.710,
bottom 0.744 -> 0.745.

Default tests 774; locale keys 2406.

## 0.0.520 — A footprint's text is placed by its own box and pen

A string inside a footprint states an extent and a stroke width of its own, and
the exporter uses both: the `+` by a designator is a 1.45 mm style drawn with a
0.17 mm pen in a box 1.529 by 1.983 mm, so the mark is 0.82 mm across and stands
a cap away from the digits. This reader drew it a full cap high with the
designator's 0.254 mm pen, which is why the mark touched the number.

Mean IoU of the silkscreen against the export, 24 zones: top 0.710 -> 0.721,
bottom 0.745 -> 0.753.

Default tests 774; locale keys 2406.

## 0.0.521 — The benchmark draws the view the window draws

`bench` called every layer visible while the window opens on the fabrication
layers and leaves mechanical and other documentation to the table, so the
benchmark measured a picture nobody sees. On the heavy board that was no small
difference: the fab drawings of `jetson-agx-thor` are 825 000 of its 1 038 235
segment instances, and they are precisely the layers this view leaves out.

The bench and the window now build their visibility from the same function, and
`--all-layers` shows what the old default did.

At 1280×720, release build, fabricated view:

| Board | Objects | NVIDIA 940M | Intel HD 520 |
|---|---:|---:|---:|
| sample (P-CAD) | 19 947 | 3.194 ms | 3.686 ms |
| jetson-agx-thor-baseboard | 993 714 | 10.051 ms | 19.251 ms |

The heavy board with every layer drawn is 20.324 ms on the discrete adapter, and
12.864 ms at 1920×1080. The budget is 16.7 ms, so the fabricated view of the
heaviest board in the fixtures now fits on the discrete adapter, and the
documentation-heavy view is named as the case that does not.

Default tests 774; locale keys 2406.

## 0.0.522 — A caption's lower case is proportional

The face is monospaced because a designator is: every digit and capital of the
reference board steps the same amount, and the export draws them that way. A
caption's lower case is not: `Maxicom` is 12.121 mm of ink in the export where
this reader drew 13.81, and the whole difference is the letters - an `i` takes a
quarter of the cell, an `o` nine tenths. The shares are measured from that
caption, and a glyph is centred in the cell its share gives it, which leaves the
capitals exactly where they were.

`Maxicom` is now 11.44 mm against the export's 12.12, most of the rest being
that this reader still draws its capitals four per cent smaller.

Default tests 774; locale keys 2406.

## 0.0.523 — The antialiased edge of a trace is half a pixel, not two

A segment's quad was its ink plus two pixels on every side, and the fragment
shader faded the edge over one of them. At a fitted view a 0.254 mm pen is one
and a half pixels wide, so most of the quad was transparent and paid for anyway:
on the integrated adapter that fringe was nine of the heavy board's eighteen
milliseconds. The quad is now the line plus half a pixel on each side and the
fade is half a pixel wide, which keeps the line where it was and halves the
waste.

Measured at 1280×720, fabricated view:

| Board | NVIDIA 940M | Intel HD 520 |
|---|---:|---:|
| sample | 3.146 ms | 3.499 ms |
| jetson-agx-thor | 9.754 ms | 14.925 ms |

The heavy board at 1920×1080 is 12.473 ms on the discrete adapter. Both adapters
are now inside the 16.7 ms budget on the view the window draws.

The silkscreen's mean IoU against the export reads 0.708 (top) and 0.734
(bottom) instead of 0.721 and 0.753: thinner lines forgive less of a reader's
own error, and the lines are now nearer the width their pen states.

The change is an edge and nothing else. Rendered both ways, the same board
differs by 0.05 per cent of its ink at twelve times the fitted zoom, 0.2 per
cent at four times, and at the fitted view the ink above a threshold falls 12
per cent while the integrated coverage falls 1.4 - which is the sub-pixel
fringe compressing, not a shape moving. Positions, widths, pad and via
geometry, triangulation and the scene itself are untouched.

Default tests 774; locale keys 2406.

## 0.0.524 — The wider edge comes back

The half-pixel edge of 0.0.523 is reverted: the drawing matters more than the
last three milliseconds. The quad is again the ink plus two pixels on every side
and the fade is one pixel wide, which puts the fitted view back where it was -
the silk's mean IoU reads 0.722 (top) and 0.753 (bottom) against 0.708 and 0.734
- and puts the integrated adapter back over the budget on the heavy board.

At 1280×720, fabricated view:

| Board | NVIDIA 940M | Intel HD 520 |
|---|---:|---:|
| sample | 3.201 ms | 3.847 ms |
| jetson-agx-thor | 10.057 ms | 18.762 ms |

The discrete adapter keeps its margin; the integrated one is 12 per cent over on
the heaviest board in the fixtures. The heavy board at 1920×1080 is 12.814 ms.

Default tests 774; locale keys 2406.

## 0.0.525 — One icon pack, and a page that lists it

The interface drew two kinds of icon: twenty-six SVG files in two folders and a
subset of a symbol font for the small marks inside buttons. The files are one
flat pack now, named by meaning (`fit`, not `dfm/fit`), compiled into the binary
and asked for through a single `Icon` enum, so a window cannot invent a second
spelling of the same picture.

A user's drawing replaces a bundled one by name: an SVG called `fit.svg` in
`~/.config/etcharion/icons/` is what the `fit` icon draws, with no rebuild. The
pack is read at startup and on demand, the URI carries a generation so egui does
not keep the old texture, and a file whose name this build does not know is left
alone rather than deleted.

Preferences gains an Icons section: every icon with its name, the ones the user
has replaced marked in the accent colour, "Edit a copy" writing the bundled
drawing into the folder and opening it, "Reset" removing the copy, and a count.

Default tests 774; locale keys 2414.

## 0.0.526 — The menu bar carries its icons

`File`, `Edit`, `Tools`, `View` and `Help` are drawn with a page, a pencil, a
wrench, an eye and a question mark, tinted by the theme like every other icon.
They are part of the same pack, so a user can replace any of them by name
(`file.svg` and so on) and the Preferences list shows them with the rest.

The button is built before the menu body: the image borrows the pack while the
body borrows the shell, so the two cannot be alive together.

Default tests 774; locale keys 2414.

## 0.0.527 — Every menu item carries its icon

The menu bar goes back to words; the pictures belong to the items inside. Each
row of File, Edit, Tools, View and Help is drawn as atoms - a fixed 14-pixel icon
column, a gap, the label, the shortcut - so the labels of a menu line up whether
or not an item has a picture, and a submenu opens from the same row.

Twenty-seven drawings join the pack for the items that had none: new, open,
recent, save, import, export, print, quit, find, copy, rotate, mirror, origins,
preferences, about, ruler, plus, report, table, footprint, part, film, cube,
stack, layers, reset and workspaces. They are the same files a user can replace
by name.

Default tests 774; locale keys 2414.

## 0.0.528 — The icon pack says what it did

A review of the pack turned up more ways to lie to the user than ways to draw an
icon. "Edit a copy" truncated whatever was at `<name>.svg`, which could be the
user's own drawing saved a minute earlier; it now refuses to replace a file and
says so. "Reset" unlinked the file on one click and this program has no other
copy, so it asks twice. A failed read of the folder used to clear every
customisation from the picture while the label still counted zero; the read now
builds a fresh map and swaps it in only if it worked, and `reset` re-reads even
when the file was already gone.

A file is used only if it is an SVG: empty files, files over 256 KiB and files
without an `<svg` are reported beside their name instead of counting as a
replacement and drawing egui's warning glyph. The familiar names are built once
per read - the URI, the bytes, the generation - so a menu drawn every frame
costs a clone, and a reload forgets the textures of the old generation instead
of keeping them. `xdg-open` failures surface, `gio open` is tried after it, and
a relative `XDG_CONFIG_HOME` no longer puts the icons folder in the working
directory.

The enum, the order, the file name and the bundled bytes are now written from
one line per icon, so a new icon cannot be added to three lists and forgotten in
the fourth; the settings count is a Fluent message with its two numbers, not a
sentence assembled in Rust.

Tests: the pack has seven, over a folder of its own.

## 0.0.529 — The menus stop lying about what a row does

A review of the menu refactor found the arrow drawn twice on every submenu (the
helper added one and each call site added another), four plain actions wearing a
submenu chevron (Add flash, Add text, Draw trace, Measure), and the compositing
flyout that no longer closed on a click because `SubMenuButton` ignores clicks
where `menu_button` used to close. All three are fixed.

A disabled row kept a full-brightness icon: the picture was tinted when the row
was built, and the button greys its text afterwards. The image now follows the
text colour, so a disabled menu greys both halves.

The View menu mixed icon rows with plain checkboxes and radios, so labels jumped
twenty-one pixels between neighbours; both now indent by the icon column and
line up. The two per-mode icon tables became one `Tool::icon` with no catch-all
per mode, and the Stencil ribbon reads `tools_for` instead of its own copy of
the list, which had already drifted (`Labels` was drawn but missing).

The unused `cube` drawing is gone, so every file in the pack is drawn somewhere.

Default tests 781; locale keys 2429.

## 0.0.530 — The text tool names the angle it draws

Three things `etcharion texts` said were not what the reader draws. `drawn_angle`
was the record's own turn, while the drawing uses `upright`: a caption stated
between 90 and 270 was measured turned by half a circle, and the test could not
see it because a half turn keeps a box's shape. A string on a flipped part was
measured un-mirrored, while the board draws it with the part's flip. And a
record that states a height but no width was anchored by a box of zero length.

Both halves of the rule are now one function - `Anchoring::from_extent` - and the
caption's height comes from it, so a box height without a box cannot exist. The
`TextStyle` fallback is one constructor instead of five copies with two
different pens.

A line that begins with a space used to start half a step away from the width
its caller centres it by; the origin now accounts for the steps of the
characters in front of the first ink. Two placement rules have tests of their
own: the one-pen offset of a designator, and a caption hanging from its box.

Default tests 786; locale keys 2429.

## 0.0.531 — What the review found in the corners

Four readers went over the tree and came back with more dirt than bugs. Fixed
here: the frame history grew a sample per frame for ever, so a viewer left open
overnight carried megabytes of timings into the exit summary; a `dead_code`
allow hid a method that had been in use for months; `envelope_mesh` was a public
3D helper no caller had used since the preview switched to the outline mesh, and
its doc described a preview that no longer exists; the schema test validated
nine reports while `document` knew ten, so the panel report was never checked.

The documentation had drifted further than the code. `benchmarks.md` still
measured the frame budget with `view --frames 300` - the very method the same
file says cannot work - and concluded from an all-layers figure that the heavy
board does not fit, which the fabricated view has since disproved; its parse row
counted 29 Gerber files for a board that has 27 and a drill. The icon pack had no
documentation at all outside this log, `pcad` had no README and no row in the
layout, and the stage table carried a duplicated block of twenty-nine rows, a
duplicated 0.0.525 entry, and a health table that stopped at 0.0.360 without
saying so.

Default tests 783; locale keys 2432.

## 0.0.532 — An icon with no folder still has a name

Every icon in the window drew as a warning triangle. The pack built its URIs
from the list of files it had read, and returned before that when the folder was
missing - which it is on every machine that has never opened Preferences - so
each row fell back to a URI with no extension, egui found no loader for it, and
drew the failure glyph. The URIs are now built whether or not a folder exists,
the reader keeps the previous map when a read fails, and the fallback URI keeps
its `.svg`.

Two tests guard it: every icon of a pack without a folder has a URI ending in
`.svg`, and a bundled icon loads through the real image loaders.

Default tests 785; locale keys 2432.

## 0.0.533 — Every row of a menu draws its own picture

Three complaints, all fair. The Print drawing was a body whose bottom edge was
never closed - `h16v9h-3` stops in mid air - so at fourteen pixels the printer
read as a picture cut in half. It is a closed body with a sheet above it now, and
no longer pretends to be an outline.

The Mirror submenu had no pictures at all, and six rows shared three drawings:
Add polygon, Draw to flash and Draw trace all wore the same polyline, Add text
and Reports the same page, Add flash and Add sample the same plus. The pack gains
eight drawings - a pentagon, a pad flash, a routed trace, a text T, two parts,
arrows growing out of a shape, two bars beside a guide, and the two mirror axes -
and every one of those rows now draws its own.

Default tests 785; locale keys 2432.

## 0.0.534 — Recognise stops wearing the magnifier

The last pair that shared a drawing: Find in the Edit menu and Recognise in the
Tools menu were both a magnifier. Recognise is a shape seen through corner
brackets now - which is what the tool does - and Find keeps the glass.

Default tests 785; locale keys 2432.

## 0.0.535 — A row that opens a list says so

Recent, Mirror, Origins, Add polygon, Show and Compositing opened a list on
hover, and nothing on the row said they would. `SubMenuButton::new` adds the
arrow, but its atoms carry the icon and the label, and `new` takes them away;
`from_button` - what every row here used - keeps them and leaves no arrow. The
row adds the bundled chevron itself now, so the picture and the marker both
stay, on every machine.

Default tests 785; locale keys 2432.

## 0.0.536 — The View menu reads as one structure

Four groups of choices were drawn three different ways: the toolbar width and
the density were highlighted labels with no marker, the overlays were
checkboxes, V-Sync was a checkbox with a tick, and the two groups that did have
a caption - the zoom anchor and the profile - sat under a plain line of text.
A highlighted row beside a checkbox reads as a disabled row, and "Toolbar:"
repeated in all three labels made the menu look like a list of statements.

Every choice is a radio with its circle now, the toolbar and density groups
carry captions like the two below them, and the labels no longer repeat their
own group name. The menu also offers Compact, which Preferences has and the menu
did not: a user on Compact saw no row current.

Default tests 785; locale keys 2434.

## 0.0.537 — The Origins submenu names its six rows

Six rows of the Origins list were plain buttons: the one submenu that had no
pictures at all, right after every other row in the menu got one. The pack gains
six drawings - a framed cross for the space origin, a lattice for the grid, a
film frame, one marked cell of four for the array, a ring with ticks for the
datum and an arrow round a point for the reset - and no two rows of the list
look alike at fourteen pixels.

Default tests 785; locale keys 2434.

## 0.0.538 — Recent lists projects, not everything that was opened

The File menu under Recent listed whatever the shell had read: a P-CAD board,
the Gerbers and ODB++ folders exported from it, five absolute paths side by
side. The list now holds only `.etchio` projects - the one thing this program
saves - and each row reads as a name with its folder underneath, home written
as `~`, the full path on hover. The row is two lines rather than one long one,
which is what made the old list look like a tooltip.

With no project saved yet the row is out of reach instead of opening an empty
box, and `open-empty` goes away with the box it labelled.

Default tests 787; locale keys 2432.

## 0.0.539 — The status line no longer says it twice

Hovering the last command's report - `opened /home/.../board.pcb` - drew the
sentence three times: the row itself, a tooltip above it and a tooltip below it.
A truncated `Label` already shows its full text on hover, and the row added
`on_hover_text` with the same string on top of that. Both calls are gone; the
Save dialog's target row had the same pair and is fixed with it.

Default tests 787; locale keys 2432.

## 0.0.540 — Tooltips stop blinking while the pointer drifts

Hovering between the mode chips made the chip row and its tooltip shimmer. A
tooltip waits for a pointer that is perfectly still (`is_still`, i.e. zero
smoothed velocity) and, while it is not, calls `request_repaint()` every frame.
A resting finger on a touchpad keeps sending sub-pixel moves, so the tooltip
showed and hid in turns and the bar repainted as fast as it could - a ripple
that a screenshot cannot catch.

Waiting out `tooltip_delay` since the last movement instead is what every
desktop does, and it is one style flag.

Default tests 787; locale keys 2432.

## 0.0.541 — A chip no longer changes size under the pointer

The mode row rippled while the pointer rested between two chips. A debug print
of the chips' rectangles showed them flipping every frame: the selected chip was
44 px wide on one frame and 46 px on the next, and everything left of it moved
with it, so the hover came and went - a two-frame feedback loop.

`Style::button_style` computes the frame's inner margin as
`button_padding - widgets[state].bg_stroke.width`, which keeps a button with the
theme's own border the same size in every state. The theme leaves the resting
stroke at `NONE`, so a chip that carries a 1 px border of its own is 18 px of
chrome at rest and 16 px when hovered. Wide enough to shift, narrow the moment
the pointer arrives, and the row oscillates.

The border is painted over the button now - mode chips, the two top-bar badges
that shift the chips when they grow, and the Select/Pan/Measure chips. The same
print then showed one change over 839 frames instead of 824.

No test: a kittest harness with the theme applied keeps the same rectangle for
both the bordered and the plain button, so it cannot catch this; the running app
could.

Default tests 787; locale keys 2432.

## 0.0.542 — The coords panel reads at a glance

The card was three plain rows of text: the coordinates were body-size figures on
the panel background, snapping and units were `selectable_label` rows that read
as disabled items, and the zoom track was a short stub with the percentage
floating at the far edge. The eye had no place to land.

The readout is a field now, with the two figures in 15 px monospace and the axis
letters beside them; that is the number a pad, a drill or a placement is checked
against. Snapping and units are chips with the same look as the mode chips -
filled and bordered means on - and the grid step dims while grid snapping is
off, because a value that cannot act should not look live. The zoom slider takes
the whole row.

Default tests 788; locale keys 2432.

## 0.0.543 — The coordinates and the step read as values

Two proportions were wrong. The unit sat at the far edge of a readout field that
spanned the whole card, so `mm` read as a separate widget rather than the unit
of the figures beside it, and the pair of coordinates huddled at the left of a
half-empty box. The grid step was quiet 11 px text at the same far edge, which
gave no hint that it is a number one drags.

The field is now as wide as the pair it holds and the unit sits right after the
second figure. Each figure owns a fixed 82 px slot: the text changes width
across a `9.9999` / `10.0000` boundary, and a box that hugs its content would
breathe with it while the pointer moves across the board. The step has a field
of its own and the size the coordinates are read at, so it looks like a value
one can change.

Default tests 788; locale keys 2432.

## 0.0.544 — The coords card reads in one line

Three changes from looking at the card as a whole. The grid step shared a row
with the snap chips, a field away from the coordinates it moves; it now stands
beside them, on the same line, where both are read together. The units took a
row of their own at the bottom; they apply to every figure in the card, so they
sit on its header line, right of the title. Zoom moved above snapping: the
figure one drags most is nearer the coordinates it rescales.

On a card dragged narrow there is no room for two fields, and the step takes the
next line instead of running past the edge (`STEP_ROW_MIN`). The label
`panel-units` goes with the row that was removed.

Default tests 788; locale keys 2431.

## 0.0.545 — A mil is a thousandth of an inch

Switching the card to mil showed a millimetre as 0.0394. The factor was
`1 / 25.4`, which converts millimetres to *inches*; a mil is a thousandth of an
inch, so a millimetre is 39.37 of them. The same wrong factor sat in the measure
window and in the parts table, and there the columns were read as mils too.

`unit_scale` is the one place the conversion lives now, with a test that an inch
is a thousand mils. The step field lost its `mm` suffix - the unit is chosen on
the header - and shows the number in that unit, converting to millimetres for
the snap code.

Default tests 789; locale keys 2431.

## 0.0.546 — The card's labels are read without leaning in

The axis letters and the step's label were 10 px - the same size as the quiet row
labels, which made them look like captions rather than names of fields. Both are
12 px now, and the step says what it steps: "Grid step" in English ("Шаг сетки"
already said it in Russian).

The step also lost the empty space that separated it from the coordinates: it
follows the readout at a four-point gap instead of being pushed to the card's
far edge, and on a card too narrow for both fields it takes the next line
(`STEP_ROW_MIN`, 372 points with the larger labels).

Default tests 789; locale keys 2431.

## 0.0.547 — Panel mode has no ribbon

In every other mode the ribbon is where the work happens. The panel assembly
does its work in the left column - size, features, build - and the ribbon above
the board only repeated Build and DFM from the menu, while taking fifty points
of height from the board it was meant to show. The mode draws no ribbon now, and
the stage starts right under the top bar: `visible_rect_with` takes whether the
ribbon is there, and a test pins the fifty-point difference.

Default tests 790; locale keys 2431.

## 0.0.548 — The CAM ribbon is the action row

The CAM ribbon carried the five preparation stages, the Select/Pan/Measure chips
and a short list of tools. With a picture on every action it can be what a
working session touches, in order: new, save, open, import, origins, undo/redo,
move, copy, rotate, mirror, delete, measure, align, oversize, quick part,
reports. Every entry names itself on hover and shows its shortcut.

The stages keep their state and their fifty-point chip row goes: they live under
Tools -> Stages, with the same counts and the same effect (Etch opens the film
window). The status badge that used to sit at the right of the ribbon is gone;
the layer count has a home in the left column, and it was what made the measured
width disagree with the drawn one.

The stage chip widget, the narrow-toolbar tool list and the Select/Pan/Measure
chips are deleted with their tests; two of the three snapshot goldens go with
them.

Default tests 786; locale keys 2429.

## 0.0.549 — A button's border no longer changes its size

The mode chips taught us why a bordered button ripples: `button_style` computes
the frame's inner margin as `button_padding - widgets[state].bg_stroke.width`, so
a border handed to the button is 18 points of chrome at rest and 16 under the
pointer. The chips got a painted border; the rest of the interface still had
twenty buttons with the same `.stroke(...)` - import formats, the command
palette, save, export, print, profile, align, oversize, quick part, text,
recognition, the aperture editor, the DFM run button and the panel build footer.
Each grew by two points the moment the pointer touched it.

All of them go through `bordered_button` now (with `bordered_enabled` and
`bordered_button_sized` for the disabled and fixed-size cases), which paints the
border over the widget and leaves the layout alone.

No new test: a kittest harness keeps the same rectangle for both the painted and
the framed button, so it cannot tell them apart - the running app can.

Default tests 786; locale keys 2429.

## 0.0.550 — The menus read their shortcuts from the table

Every row in File and Edit spelled its keys out: "Ctrl+Z" as a literal, next to a
binding table that is the only thing the keyboard actually obeys. Rebind undo in
the preferences and the menu kept saying Ctrl+Z. The command palette was worse:
it labelled Measure "M", which is Move (the binding is Shift+M).

Both ask `shortcuts::label` now, through `Shell::shortcut_hint`: a row shows the
default or the keys the user chose, and a missing binding draws no hint. The
ribbon icons take the same path, so their tooltips cannot drift either.

Default tests 787; locale keys 2429.

## 0.0.551 — The unit a user chose survives a restart

Millimetres or mils lived in the shell, so every launch started in millimetres
whatever the last session read in. The choice is a layout field now, written when
the chip is clicked rather than only on exit: a session that ends with a closed
window keeps its units too. A layout saved before the field existed reads in
millimetres.

Default tests 788; locale keys 2429.

## 0.0.552 — The CAM ribbon follows a list the user owns

The ribbon was a hard-coded row of calls, so the stage of the roadmap that asks
for a customisable ribbon had nothing to customise. Its entries are a table now -
name, picture, label, shortcut, group - and the layout holds two lists: the order
and the entries switched off. An entry the stored order does not mention is
appended rather than dropped, so a build that gains one shows it; entries are
grouped by a separator only where the group changes, which keeps the default row
looking as designed after a reorder.

Preferences -> Ribbon lists every entry with a checkbox and the two arrows: a row
that is off stays in the list, and Reset puts the ribbon back. The arrows are the
bundled font's, not `↑` from the system face, which drew as a box.

Default tests 792; locale keys 2432.

## 0.0.553 — The filter tabs are chips like the rest

The right column's tabs were `selectable_value`, which highlights a row the way
a list marks a selection. Every other choice in the window - the mode row, snap,
units, the ribbon - is a chip, where a filled box means "this is the one being
shown". The tabs take the same chip, so the interface has one way of saying it.

Default tests 792; locale keys 2432.

## 0.0.554 — The Russian interface speaks one language

The translation had grown a second name for most things. The row under the top
bar was "панель" in Appearance and "лента" in the ribbon section; the parts table
said "детали" and the parts tab "компоненты"; the same object was a "пад", a
"площадка" and a "контактная площадка"; a region was called a polygon and a
polygon a contour; a datasheet name was a "десигнатор", and datum was "базовая
точка" here and "опорная" there. There was also one orthographic split:
"шелкография" beside 86 other words that carry their ё.

The pass settles on one word per thing: лента, деталь, площадка, проводник,
регион, полигон, позиционное обозначение, опорная точка, шёлкография. It also
rewrites the places that were calques or raw material: the help told a user to
drag with "Space+drag" and named the export keys `export-panel`, the palette
footer drew "↑↓" which the interface font renders as boxes, the film estimate
agreed a plural with the wrong noun, and the window help still described the
Select/Pan/Measure chips this ribbon no longer has.

The English side takes the three fixes it had the same way: the cut hint said
"remove a gap" for a tool that makes one, and the column stubs said "job data"
for layer data.

Default tests 792; locale keys 2434.

## 0.0.555 — The status line names what is selected

"Selected: 2" answered the count and left the next question - count of what? - to
the Info panel on the other side of the window. The line now names the object the
pointer picked last, with its D-code when it has one, the way the hover hint
names what is under the pointer: "Selected: 1 · D12 · Pad".

The other half of the backlog row - collapsing the layer list into groups by
type - is rejected rather than built: the list is flat in board order on purpose,
because a heading per type breaks the drag that arranges the stack, and the type
is already a column. The backlog says so now.

Default tests 793; locale keys 2434.

## 0.0.556 — The export starts where the last one went

The format was remembered and the folder was not: a board opened from a shared
drive put its Gerbers beside the project, and the next export of the same board
started there again even after a week of writing into a work folder. The folder
is a layout field now, written when an export starts - after the destination
passes its checks - and used as the base for the next default, with the project's
own folder as the fallback for the first export on a machine.

The path helpers moved to `export_paths.rs`: the file had reached the thousand
line limit the shape check enforces.

Default tests 794; locale keys 2434.

## 0.0.557 — An inch surface keeps the file units

`Surface::consume` converted `OB`/`OS` coordinates with a hardcoded millimetre
factor while `pad`, `line_feature` and `text_feature` used the `scale` the
`UNITS=` line set. An ODB++ job in inches therefore read its pours 25.4 times too
small: a filled plane came out as a speck in the corner. The reader takes the
file's scale now, and a test draws a 0.1-inch square and checks it lands at
2.54 mm.

Found in the workspace review; `crates/odbpp/src/features.rs` had the only copy of
the conversion that did not belong to `features.rs`.

Default tests 795; locale keys 2434.

## 0.0.558 — The ODB++ header counts what the body writes

`write_layer` wrote `F <objects.len()>` and then skipped every flash whose
aperture has no ODB++ symbol - a polygon, a macro, a donut, a thermal. A reader
that trusts the count waits for features that are not in the file.

The body is built first and the header counts what it holds; a feature is counted
when its text grew. A test draws a circle flash and a donut flash and expects
`F 1` and one `P` line.

Default tests 796; locale keys 2434.

## 0.0.559 — A routed slot keeps every segment

The Excellon writer emitted `G00` to the first point and `G01` to the second, and
nothing for the rest: a routed groove of three or more points came out as one
segment, so the file described a different board than the one on screen, and
nothing said a counter was off. It writes one `G01` per point now, inside the
same `M15`/`M16` block.

Default tests 797; locale keys 2434.

## 0.0.560 — A layer with attributes still names its generator

`gerber_text` appended `%TF.GenerationSoftware%` only when the layer carried no
attributes at all. A modern Gerber carries `%TF.FileFunction%`, so the one string
that says which program wrote the file was left out of almost every layer the
program exports.

The generator joins the attribute map like the polarity does, and a layer's own
value wins when it has one. A test exports a layer with a `FileFunction` and
expects both attributes.

Default tests 798; locale keys 2434.

## 0.0.561 — A counter that never counted is gone

`IpcStats::skipped` was printed by the `info` command as "{} skipped" and never
incremented: it described features the build did not model, and the only one it
named - arcs - has been modelled since the self-closing arc test. The field and
the phrase go; a zero that can never be anything else is a claim the reader has
to spend a moment on.

Default tests 798; locale keys 2434.

## 0.0.562 — P-CAD leaves the main branch

The format has a reader and a writer that are not finished - inner layers
collapse to `Bottom`, and no real `.asc` sample has arrived to settle the rest -
so every question about opening one costs more than the format returns. It is
kept whole on `testing_formats`, with `docs/pcad-branch.md` listing every
touchpoint and the removal commit to revert.

Master loses the crate and its 18 tests, the import-dialog row, the `texts`
command, the CLI routing, the i18n key, the format document and the crate's row
in the architecture and agent tables. The stroke font stays: ODB++ and IPC-2581
draw text with it. The three-export fixture test now compares three exports
instead of four.

Default tests 772; locale keys 2433.

## 0.0.563 — Layer bounds read the cached extents

`Extent` was stored already grown by half the stroke, which fit picking and
culling but not `Layer::bounds`: a layer's own box is the geometry, and a trace
is bounded by its polyline. Recomputing the growth at query time lets one fold
serve both.

`Layer::bounds` no longer walks a layer's points. It folds the extent recorded
when each object was added, through `bounds_index` - the index that exists
because `replace_object` appends an extent instead of rewriting one. The panel,
the film pass and every board rule in DFM ask for this box; a million-object
board paid a full point pass for each.

`board.rs` crossed 1000 lines with the new documentation, so it became
`board/mod.rs` and its tests `board/tests.rs` (844 + 174).

Default tests 773; locale keys 2433.

## 0.0.564 — A drill file is written in one pass

The Excellon writer walked the whole layer once per tool, and twice per tool -
flashes, then routes - so a file of forty tools read a hundred thousand objects
eighty times to find the two hundred holes of each.

Objects are bucketed by tool in a single pass now. Coordinates also go straight
into the document: `pair` formatted every coordinate into a fresh `String` and
copied it, which is one allocation per number in a file that is nothing but
numbers.

Default tests 773; locale keys 2433.

## 0.0.565 — Hole spacing asks a tree, not every other hole

`check_hole_spacing` compared every drilled hole with every other one. A via
field of ten thousand holes meant fifty million distance tests per run of the
checklist, and the board that needs the rule most is the one it ran slowest on.

The holes go into an rstar tree and each asks only for the neighbourhood its own
radius plus the widest radius plus the limit reaches. A pair is reported by the
hole that comes first in the file, so the answer does not depend on the order the
tree hands neighbours back.

`copper_layers(board)` was also counted inside the per-object loop of
`check_drills`, twice per hole; it is a property of the board and is asked once.

Default tests 773; locale keys 2433.

## 0.0.566 — The tool table counts holes in one pass

`drill_rows` walked every object of a drill layer once per tool in `apertures`,
and the data dock calls it every frame - twice, once for the rows and once for
the footer count. A file of a hundred tools read its hundred thousand holes a
hundred times per frame.

The counts are collected in one pass into a map keyed by code; the rows then read
their hits and slots from it. The same table, in a single walk.

Default tests 773; locale keys 2433.

## 0.0.567 — One number, not a whole nets table

The data dock prints "N nets" under the nets table, and asked `netlist_report` for
it every frame: a clone of every pin's net name, a `format!` of every reference
and pin, a sorted set per net and a joined string of them - rows that were
dropped on the next line.

`netlist_count` answers with a set of net names. A test pins it to the row count,
so the two cannot drift.

Default tests 774; locale keys 2433.

## 0.0.568 — A count is one pass, waivers or not

`Report::count` asked `is_waived` for every finding, and `is_waived` walked the
waiver list: the cost of the number the dock prints was findings times waivers,
five to seven times a frame. With no waiver - the usual case - it now runs a
single `filter`, and with some it builds the set of waived indices once.

Default tests 774; locale keys 2433.

## 0.0.569 — Frame times are kept in a queue

The frame-time sample the exit summary takes its median from is capped at 2400
entries, and the cap was enforced with `Vec::remove(0)` - a shift of 2400
`Duration`s on every frame past the cap, for ever. A `VecDeque` pushes at the
back and drops at the front in constant time.

Default tests 774; locale keys 2433.

## 0.0.570 — The stencil state leaves the stencil dialog

`windows/stencil_aperture.rs` sat at exactly a thousand lines - the gate's limit,
not a shape anyone chose - so the next edit would have failed `check-style`. The
state went to `windows/stencil_paste.rs`: the five enums, the `PasteShape` label
keys and the thirty-field `StencilPasteUi` with its defaults. The dialog keeps the
`impl Shell` and the aperture-code helper.

The four opening tests build their state with struct-update syntax instead of
assigning fields after `default()`, which is what clippy wants.

Default tests 774; locale keys 2433.

## 0.0.571 — Every coordinate goes straight into its buffer

The Gerber, IPC-2581 and ODB++ writers formatted each vertex into a fresh
`String` — `unit`, `coordinate` and `xy` in the Gerber writer, `mm` at
`ipc2581/lib.rs` and `mm_text` at `odbpp/lib.rs` — and then copied it into the
document. A pour with a hundred thousand corners paid two allocations and a copy
per corner for text that was thrown away immediately.

The helpers now take the destination and `write!` into it: Gerber writes the
millimetre value as `{:.6}` straight from the `f64`, and the two XML/text
writers append `{:.6}` and then pop the trailing zeroes they used to trim with
`trim_end_matches`. The bytes are unchanged, which the round-trip and fixed-point
tests assert without being touched.

`ipc2581/lib.rs` crossed a thousand lines with the change, so its unit tests
moved to `src/tests.rs`, the layout the model crate already uses.

Default tests 774; locale keys 2432.

## 0.0.572 — A contour looks its arcs up once

`contour_with` wrote a region edge by edge, and for every edge it searched the
whole arc list for the hint that started there: a contour of N points did N scans
of the hint table, although each edge can have at most one.

The hints are now collected into a map keyed by edge index before the walk, so
each point costs a lookup. The output is unchanged, and
`a_region_contour_keeps_its_arc` still shows the arc going back out as an arc.

Default tests 774; locale keys 2432.

## 0.0.573 — A block flash borrows its image

A flash of a block aperture copied the whole block - every object with its points
and holes - before walking it and moving each vertex to the flash point. The copy
existed only to keep the borrow checker quiet, since the objects were read once
and dropped, and a block with hundreds of strokes paid for them at every flash.

`replay_block` now borrows the block from the map and moves each object's points
straight into the layer; nothing is written differently, because the moved
geometry was already built from the borrowed source.
`a_block_aperture_replays_its_image_at_the_flash` still compares the replayed
object with the image it came from.

Default tests 774; locale keys 2432.

## 0.0.574 — A hole's ring is built once, and the query reuses its vectors

A flash on a top layer asked which drills it covered, and the answer cost three
allocations and a ring rebuild: the query collected hole indices, copied them
into a second vector, and `push_cut_flash` rebuilt every candidate's outline once
more for each ring of the aperture. The outline of a drill does not depend on the
pad above it, so none of that work had to repeat.

Each `DrillHole` now carries its ring from the moment it is indexed, the query
fills one `HoleQuery` scratch buffer that the scene build keeps for its whole
walk, and the cut path hands the borrowed rings to the triangulator instead of
copies. The triangles are the same: `a_drilled_pad_becomes_a_ring` and
`a_slotted_pad_gets_a_capsule_hole` still find the hole cut out of the pad.

Default tests 774; locale keys 2432.

## 0.0.575 — The mask rule builds an opening once, not twice

`check_mask_trace_clearance` built each mask opening's ring to find its box, then
built the same ring again inside the neighbour loop for every candidate the tree
returned. The ring is a function of the opening object alone, so a busy opening
did the same allocation and outline walk once per neighbour.

The ring computed before the query is now the one handed to
`rings_pair_to_item`. The findings are unchanged, and
`copper_short_of_an_opening_is_a_trace_clearance` plus
`a_pad_inside_its_opening_is_not_a_trace_clearance` still pin both sides of the
rule.

Default tests 774; locale keys 2432.

## 0.0.576 — A layer is rendered when its member is written

`write_project` built every layer's Gerber or Excellon text before the archive
file was even created, so a board of many layers held all of it, as `Vec<u8>`,
until the last member was written. Each text was then copied into the ZIP once
and never read again.

The manifest is still built first, because the archive keeps `project.json` as
its first member and lists every path there. The write loop now renders each
layer's text when it reaches that member and drops it after `write_all`: member
names, their order and their bytes are unchanged, which
`an_edited_board_survives_the_archive` and the manifest-shape test still assert.

Default tests 774; locale keys 2432.

## 0.0.577 — A manifest entry is read once

`read_from` and `read_board_layers` pulled `path`, `name`, `kind` and `side` out
of a manifest entry with the same four fallbacks: the path for a missing name,
`None` for a missing side, and `Other` for a missing kind. The sources loop was
the only one that defaulted a missing kind by the list the entry came from, so
one rule lived in two places and had to be kept in step by hand.

`manifest_entry` now returns a single `Entry` with those fields and takes the
default kind as its argument, so each loop states only what it alone decides.
Nothing else moved: an entry without a path is still skipped, a missing member
still reports `MissingMember`, and the layer name, kind and side are restored
exactly as before.

Default tests 774; locale keys 2432.

## 0.0.578 — A recognised aperture changes the layer in place

`apply` cloned every touched layer twice into a working pair — one copy kept as
the undo snapshot and one edited — and then cloned the edited copy a third time
to put it back into the board, because the history kept the original. A scan
over twenty layers paid sixty full layer copies, points and objects included,
for two states that a command can only keep.

Each touched layer is now copied once for the undo record and changed through
`board.layers` where it lives; the finished layer is cloned once for the
history's "after" side, which is what redo replays. The before and after states
are the same two copies the old code produced, and
`a_scan_finds_the_same_code_on_every_layer_and_one_undo_reverts_both` still
finds the same apertures and one undo step.

Default tests 774; locale keys 2432.

## 0.0.579 — One attribute set per run of primitives

`bind_attributes` cloned the pending `%TO` map for every primitive, because the
layer's interner takes the map by reference and the parser only held it by value.
A layer with pad attributes over a region paid one map clone per object, and the
interner then walked its whole set list to find the set it had just stored.

The parser now keeps the id `intern_attributes` returned for the current run and
reuses it until `%TO` or `%TD` changes the map; the map itself is never cloned.
The layer's set list therefore holds one entry per distinct attribute set, and
every object in a run carries the same code, which
`a_run_of_primitives_shares_one_attribute_set` asserts along with the `.N` and
`.P` values.

The same edit split `crates/gerber/src/parser.rs`, which the change pushed past
1000 lines: byte scanning and unit rounding moved to `parser/scan.rs`, and the
`%TO`/`%TD` branch became its own method.

Default tests 775; locale keys 2432.

## 0.0.580 — Attribute keys are compared without allocating

`attr()` looked for an attribute by building a `String` from every key it
inspected — `local_bytes` split the name at the namespace prefix and `to_owned`
it — only to compare the result with the wanted name and drop it. An IPC-2581
document carries dozens of attributes on every `Pad`, `Line` and `Polygon`, and
most of them are rejected by that comparison, so the reader allocated once per
rejected attribute.

`key_is` now borrows the key, takes the part after the last `:` and compares it
with the wanted name, so a rejected attribute costs no allocation. The match is
the same as before: an unprefixed key still matches itself, and a prefixed one
matches on its local part, which `an_attribute_key_ignores_a_namespace_prefix`
pins down.

Default tests 776; locale keys 2432.

## 0.0.581 — A diff key borrows the geometry it compares

The object key that turns a layer into a multiset owned its geometry: every
point of every object was copied into a `Vec<(i64, i64)>`, and every hole ring
into a second, nested `Vec` — twice per board, once for each revision. Aperture
comparison formatted each shape with `{:?}` and compared the text, because the
key map was built from strings.

The key now holds `&[Point]` and a `Vec` of borrowed rings, so a comparison
reads the layer's own points, and the aperture map holds `&ApertureShape` and
compares shapes directly. Ordering is written out by hand, field by field and
point by point, in the order the derived implementation had it, so identical
objects still collapse and different ones still count as a removal plus an
addition. The report prints only counts and codes, so its text is unchanged;
`a_changed_aperture_shape_is_reported_changed` and
`a_hole_is_part_of_an_objects_identity` pin the two comparisons that no longer
go through a string.

Default tests 778; locale keys 2432.

## 0.0.582 — The checklist search reads text built with its report

`filtered_findings` formatted each finding's rule, layer and message into a
fresh `String` and lowercased it on every call, and the issue list calls it once
per visible row: a board with two hundred findings paid two hundred formats per
row, per frame, to answer the same query.

The report now arrives with a lowercased line per finding, built by
`finding_search_text` inside `set_dfm` and dropped with the report it belongs
to. `filtered_findings` lowercases only the needle and looks for it in that
line, which holds the same three fields in the same order, so the same rows
pass the same query as before — `a_mixed_case_query_matches_rule_layer_and_message`
checks a mixed-case needle against all three fields.

Default tests 780; locale keys 2432.

## 0.0.583 — A layer row carries its own search text

Both the layer panel and the layer picker in the tables panel lowercased every
row's name on every frame, and the picker also spelled and lowercased each row's
type there, so a twenty-layer board paid forty string allocations per frame to
answer a filter that usually reads the same thing.

`LayerRow` now stores `name_lower` and `ty_lower`, filled by `LayerRow::new` at
the two places that build a row, and both searches read those fields. The rename
field refreshes the stored name as it is typed, so a half-typed name is not
filtered by the old one. The match is the same: the needle is still lowercased
once, so a mixed-case query finds the same rows,
`a_row_carries_the_lowercase_name_and_type_the_search_uses` included.

Default tests 781; locale keys 2432.

## 0.0.584 — A point run folds to a box one way

`Extent::of` in the model crate held the only integer min/max fold, but DFM and
two edit commands copied it: `bounds_of` in `dfm/lib.rs`, `ring_bounds` in
`dfm/shape.rs`, the region centre in `draw_to_flash` and the cut's diagonal.
The model crate now exposes `Extent::of` and a `BBox::of_points` that returns
`None` for an empty run; every site calls one of them, and DFM keeps its
empty-input behaviour through that check. Layer bounds still read the cached
extents, which already removed the sixth copy.

Default tests 781; locale keys 2432.

## 0.0.585 — One way to lay an object's rings on the board

A flash's aperture outline was placed at its position, and a region or trace
point run turned into a ring, in three separate functions: `object_rings` in
ops, `object_ring` in DFM and `rings` in the netlist, with slightly different
handling of short runs. `Layer::object_rings` in the model crate now returns the
positioned rings for a flash and the point run as one ring otherwise, and the
three call sites keep only their own rule: ops filters regions shorter than
three points, the netlist drops non-flash runs shorter than two, and DFM takes
the first ring.

Default tests 781; locale keys 2432.

## 0.0.586 — One allocator for the next free D-code

Six operations each carried their own "next free D-code" arithmetic: apply
aperture, footprint placement, draw to flash, oversize, the film clear pass and
the stencil builder, with two different empty-table defaults and one table
built from the aperture count. `Layer::alloc_aperture` in the model crate now
inserts the shape one code above the highest in use and returns that code; the
map-only form serves the oversize pass, which keeps its table on the side until
the command succeeds. The sites that reuse an identical aperture still search
first, and the via path keeps its own numbering because a drill layer's tool
codes start at one.

Default tests 782; locale keys 2432.

## 0.0.587 — Undo and redo replay a commit one way

`undo` and `redo` were the same forty-five lines twice: each walked the commit's
layers, properties, library, components, object changes, structural bases and
object records, and each knew that undo restores `before` and puts back
`removed` while redo restores `after` and appends `added`. The shape of a commit
was therefore written in two places, and a new field had to be added to both.
`History::travel` pops one commit and calls one `replay` with a direction, which
walks the records backwards or forwards and picks the state; the panel case
keeps its early return, so a panel still rebuilds from its source instead of
holding a second copy. The undo stack is a `VecDeque` now, so dropping the
oldest step is a `pop_front` instead of shifting every remaining commit.

Default tests 782; locale keys 2432.

## 0.0.588 — Delete and mirror are the plural forms with one target

`delete` and `delete_many` carried the same snapshot-and-clear loop, one with a
single layer index and one with a target list, and `mirror` repeated the point
reflection that `mirror_many` already applies to a list. Each singular command
now maps its layer and object indices to targets and calls the plural one, so
the clear geometry, the recorded snapshots and the undo label live once.
Undo of either still restores the same snapshots, which the ops tests exercise
through both entry points.

Default tests 782; locale keys 2432.

## 0.0.589 — Stencil and film grow a shape one way

`stencil::grow` and `film::aperture::grow` carried the same arithmetic twice:
add twice the offset to a width, a height and a tolerance-checked diameter,
keep the rotation, and grow a polygon by its edges rather than its corners. The
two copies had already drifted — the stencil knew the compound shapes and the
film pass did not. `growth::grow` now holds the per-shape arithmetic for every
shape, and each caller keeps only its own rule: stencil resets a rectangle to
plain corners because the rounding belongs to the copper, and film accepts only
a shape with a plain width and height. `growth::is_simple` names that second
rule once. The stencil and film tests compare the shapes, so neither pass can
drift again without failing.

Default tests 782; locale keys 2432.

## 0.0.590 — The drill rules walk one hole iterator

Each of the four drill rules opened the same preamble: skip non-drill layers,
look up the object's aperture, keep only a circular one, then take its first
point. The lookup order differed — two rules asked for the point first — but the
set of judged holes did not, and a change to what counts as a hole had to be
made four times. `drill_holes` now yields a layer index, the layer name, the
centre and the diameter of every hole, and the four rules consume it.
`check_hole_spacing` still compares holes within one layer, so it groups the
stream back by layer index before it builds a tree. Findings are unchanged,
which the DFM tests check by comparing whole reports.

Default tests 782; locale keys 2432.

## 0.0.591 — A loaded board is built one way in the CLI

Seven places in the CLI spelled out the whole `Loaded` record — the board, its
name, the summary line, the source records, the panel specification, the film
note and the two parser counters — although most formats fill only the first
three, and only a project archive and the merge path carry the rest.
`Loaded::new` now takes the common shape and `with_sources`, `with_archive` and
`with_counts` add what a format actually has, so a new field is defaulted once
instead of seven times. The summary format strings are unchanged, so `info` and
`load` print the same bytes.

Default tests 782; locale keys 2432.

## 0.0.592 — The dead millimetre type is gone

`Mm` was exported from the model crate as the UI and renderer boundary, but no
crate used it: every boundary already carried plain `f64` millimetres taken from
`Nm::to_mm` or straight from a camera. The wrapper therefore added a conversion
pair nobody called and a second way to name millimetres in a codebase whose
canonical length is the nanometre. It is deleted from `units.rs` and from the
model's re-exports, and `docs/geometry.md` no longer lists it; `Nm::from_mm` and
`Nm::to_mm` remain the only pair.

Default tests 782; locale keys 2432.

## 0.0.593 — The interface asks the units pair for millimetres

Every panel and dialog that shows a length carried its own `/ 1e6`, and every
field that writes one carried its own `* 1e6` and a round. The model crate
already had `Nm::to_mm` and `Nm::from_mm`, so sixty-six divisions and
twenty-three roundings now call them. The sites left alone keep a meaning the
pair does not have: seventy-seven divide an `f32` coordinate or a fractional
nanometre length, where the old arithmetic rounds in `f32` or works on a value
that was never an integer. The UI tests pass unchanged, and the displayed
strings come from the same `f64` division and the same half-away-from-zero
rounding as before.

Default tests 782; locale keys 2432.

## 0.0.594 — The parsers read and write lengths through one pair

Eight helpers converted millimetres by hand: the Gerber writer's `mm` and the
arc sampler, `round_mm` in the scanner, the Excellon reader's `mm_to_nm` and the
writer's `length` and coordinate pair, ODB++'s `mm_to_nm` and `push_mm_text`,
and IPC-2581's `push_mm`. Each helper keeps its name and its signature, and its
body now calls `Nm::to_mm` or `Nm::from_mm`. The two rounding helpers already
rounded halves away from zero, which is what `from_mm` does, so the parsers
accept and emit the same nanometres and the same bytes.

Default tests 782; locale keys 2432.

## 0.0.609 — The panel settings and the panel result are separate files

`crates/ui/src/panels/panel_mode.rs` was 938 lines and held both the three
settings steps and the result step that summarizes them. The steps, their badge
and row widgets and the build footer now live in `panel_mode/settings.rs`; the
result step, its warning rows and the panel map in `panel_mode/result.rs`.
`panel_mode.rs` keeps `PanelBuild`, `PanelSteps`, `PANEL_HEIGHT` and
`panelize_panel`, which still calls both halves in the same order. Bodies moved
unchanged and the five methods the entry point calls gained only `pub(super)`.

Default tests 782; locale keys 2432.

## 0.0.608 — The Gerber parser is split by the concern it handles

`crates/gerber/src/parser.rs` was 939 lines and one `impl Parser` held the
whole reader. The format header, macros and aperture definitions now live in
`parser/apertures.rs`, the `%TO` attribute commands and the set they bind to in
`parser/attributes.rs`, and the object state machine — normal commands,
flashes, contours, the arc sampler and the transform state — in
`parser/objects.rs`. `parser.rs` keeps `parse`, the `Parser` state, the
`extended_command` dispatcher and the two arc helpers. The methods moved
unchanged and gained only `pub(super)` where the dispatcher calls them.

Default tests 782; locale keys 2432.

## 0.0.607 — The canvas keeps its pointer arithmetic and its painting apart

`crates/ui/src/canvas.rs` was 975 lines and mixed snapping, picking, selection
gestures and the drawing they feed. The pointer half is `canvas/pick.rs`: the
`Cursor` and `PickCycle` state, `snap_point`, `pick_hits`, the selection and
move gestures, the wheel input and the zoom anchor, with the pick tests beside
them. The painting half is `canvas/paint.rs`: the 3D pass, the label anchors,
the overlay rebuild, the HUD and the board callback. `canvas()` stays in
`canvas.rs` as the frame entry point, and the names other modules reach through
`crate::canvas` are re-exported there. Bodies moved unchanged; the five methods
called across the new seam gained only `pub(super)`.

Default tests 782; locale keys 2432.

## 0.0.606 — The ODB++ writer is a sibling of the reader

`crates/odbpp/src/lib.rs` was 989 lines and held both directions of the format.
The `write_*` functions, `features_text`, `odb_type`, `symbol_text` and
`push_mm_text` now live in `writer.rs`, and `lib.rs` re-exports `write` from
there so the public path is unchanged. The parser entry points, `Parsed`,
`OdbStats`, `OdbError` and the reader helpers stay where they were, and the
writer-only feature-count test moved with them. The two round-trip tests follow
the writer and gain just the reader import they used to get from the crate
root; their bodies are unchanged.

Default tests 782; locale keys 2432.

## 0.0.605 — The legacy corpus runner is a file per job

`xtask/src/legacy.rs` was 991 lines and did both sides of the corpus: it read
the committed reports, compared the exported bytes and, under `--regen`, wrote
the corpus back from the oracle. `legacy()` and the per-fixture loop stay in
`legacy.rs`; `legacy/files.rs` holds the byte and shape comparison with its
`Verdict`, `legacy/reports.rs` the `info`, `dfm`, `panel` and `diff` comparisons
with their projections and `legacy/regen.rs` the rewrite of `export/` and
`report/`. Bodies moved unchanged; the four functions `conformance.rs` reaches
through `crate::legacy` keep their names and paths through a re-export.

Default tests 782; locale keys 2432.

## 0.0.604 — The DFM rule tests are a file per rule family

`crates/dfm/src/tests.rs` was 997 lines and every rule family's tests were in
one list. The drill, mask, copper, silkscreen, assembly and board tests now live
in `tests/drill.rs`, `tests/mask.rs`, `tests/copper.rs`, `tests/silkscreen.rs`,
`tests/assembly.rs` and `tests/board.rs`, one module declaration each. The
fixtures — `profile`, `close_pair`, `pad_and_drill`, `mask_and_copper`,
`component_board`, `pour_and_trace` and `two_pours` — stay in `tests.rs` and are
reached through the same `use super::*` glob. No test body changed: the file has
forty `#[test]` functions before and after, and the gate runs all of them.

Default tests 782; locale keys 2432.

## 0.0.603 — An object's geometry is copied and written back in one place

The panel copied every source object into every instance, the film scale moved
every point, and the film growth and clear passes copied the points while the
width changed. Each of the four walks built an `ObjectSpec`, collected the
points and the holes into three fresh vectors and called `add_object` or
`replace_object` per object. `ObjectScratch`, `rewrite_object` and
`append_object` in `ops/shapes.rs` now clear and refill one pair of buffers and
do the write in one place, and the panel reuses the buffers across every
instance. The specs, the points and the hole order are unchanged, which the
panel and film tests confirm by comparing the resulting geometry.

Default tests 782; locale keys 2432.

## 0.0.602 — The row tooltips are formatted once instead of once per row

The object field grid asked the localiser for its copy hint on every row, so a
section with fifteen fields formatted the same sentence fifteen times per
frame, twice per frame while the Info panel and the inspector were both open.
The status card's goto hint and the read-only panel chip's source-edit hint
were likewise formatted inside the widget that draws them. Each sentence is now
built once — per section for the grid, per frame for the two chips — and the
row or the response is handed the finished string. The key, the language and
the tooltip text are unchanged in every state.

Default tests 782; locale keys 2432.

## 0.0.601 — The shell's fields are grouped by the surface that reads them

`Shell::new` was 134 lines and the last entry in the style baseline, because
the struct literal alone was 114 lines of single fields. The frame's timing,
counters and fitted viewport, the open menus, tabs and palette, and the drafts
of the manufacturing editors now live in `FrameState`, `MenuState` and
`EditorState` in `shell_state.rs`, each with its own `Default`, so the
constructor passes the GPU's report once and then names three groups. The
accesses across the interface moved to `self.frame`, `self.menus` and
`self.editors`; the constructor is 92 lines, the window comes up with the same
theme, the same tooltip text and the same geometry, and the baseline is empty.

Default tests 782; locale keys 2432.

## 0.0.615 — The layer type names and guesses are a sibling of the ranks

`crates/model/src/layer_type.rs` was 919 lines and held the string side of the
vocabulary beside the per-type tables. `from_file_function`, `from_name`,
`from_gerber_extension`, the border and inner-copper name helpers, `Display` and
`FromStr` now live in `crates/model/src/layer_type/classify.rs`. `layer_type.rs`
keeps the enum, `ALL`, `kind`, `side`, `default_for` and `render_rank`, which the
renderer and the stackup read. The method and trait bodies are unchanged, and
the module doc's two links now name the traits by path because their imports left
with the impls.

Default tests 782; locale keys 2432.

## 0.0.614 — The shortcut table is a file of its own

`crates/ui/src/shortcuts.rs` was 921 lines and began with 390 lines of data: the
`Shortcut` enum, the `Binding` row and `BINDINGS`. Those now live in
`crates/ui/src/shortcuts/bindings.rs` and are re-exported under the same names, so
`preferences.rs`, the reference window and the tests still see
`shortcuts::BINDINGS`. `shortcuts.rs` keeps the pressed-key bitfield, the key
specs, the override text, the conflict scan and `Shell`'s handling. The bodies are
unchanged, and `bit` and `works_while_typing` gained only `pub(super)`.

Default tests 782; locale keys 2432.

## 0.0.613 — The Excellon header and coordinates are a sibling of the reader

`crates/excellon/src/lib.rs` was 931 lines and held the format header, the
coordinate fields and the hit-and-slot state machine of `parse`. The `Header`,
its line reader, the unit and plating attributes, the tool splitter, the
coordinate field and the scaling now live in `crates/excellon/src/reader.rs`.
`lib.rs` keeps `Parsed`, `DrillStats`, `ExcellonError`, `is_excellon`,
`looks_like_excellon`, `parse` and the routing helpers. `writer.rs` is untouched
and the moved bodies are unchanged; the header fields and the eight helpers
`parse` calls gained only `pub(super)`.

Default tests 782; locale keys 2432.

## 0.0.612 — The edit tests are a file per operation

`crates/ops/src/edit/tests.rs` was 930 lines with one fixture and thirty-three
tests over the whole command set. The tests now live in `tests/transform.rs`,
`tests/layers.rs`, `tests/shapes.rs`, `tests/flash.rs` and `tests/oversize.rs`,
grouped by the operation they change, and the board they all start from is
`tests/support.rs`. `tests.rs` is the six module declarations. The test bodies,
their names and their assertions are unchanged; only the imports moved to the
file that uses them.

Default tests 782; locale keys 2432.

## 0.0.611 — The history replay is a sibling of the edit commands

`crates/ops/src/edit.rs` was 936 lines and kept writing a commit's state back
into the board next to the commands that record it. The `Direction` enum with
its three orderings, `replay` and `apply_layer` now live in `edit/replay.rs`.
`edit.rs` keeps the snapshot and commit types, the bounded history, the undo and
redo travel and the public commands, and three `pub(super)` names are all that
changed. `apply_meta` stays beside the history because `edit/layer.rs` calls it
too, and the bodies are unchanged.

Default tests 782; locale keys 2432.

## 0.0.610 — The board pass keeps its buffers and its per-frame uploads apart

`crates/render/src/board_gpu.rs` was 936 lines and mixed four jobs inside one
impl block. The vertex layouts, the three shader sources, the chunked triangle
upload and the pipeline builders now live in `board_gpu/buffers.rs`, and the four
setters that rebuild a buffer when their key changes in `board_gpu/frame.rs`.
`board_gpu.rs` keeps `Camera`, the `BoardGpu` fields, the constructor, the
accessors, the draw call and `CLEAR`. The bodies and doc comments are unchanged;
the moved types and the one helper the parent calls gained only `pub(super)`.

Default tests 782; locale keys 2432.

## 0.0.600 — The functions at the size limit lose their obvious blocks

`cargo xtask check-style --report` still listed seven of the nine files from the
review, and two more, `shell_update` and `panel_mode`, sat below its top fifteen
but were still at 115 lines. Each had one block that reads on its own: the
confirmation gesture and the pointer state in `canvas`, the armed-tool click
dispatch in `picking`, the focused-table keys in `reports`, the nudges in
`shortcuts`, the footer in `import`, the layer header in `export`, the type combo
in `layers`, the fiducials in `panel_map` and the tool windows in
`draw_windows`. Nothing is new code: the blocks moved, their call sits where the
block was, and the order of the checks and of the drawing is unchanged. The
style baseline is still one entry.

Default tests 782; locale keys 2432.

## 0.0.599 — The export dialog's cards and the file tests are their own files

`crates/ui/src/windows/export.rs` was 985 lines and `crates/ui/src/files.rs`
964, the second one mostly tests. The format cards, their painter, the layer
groups, the tri-state checkbox and the selection and path helpers now live in
`windows/export/cards.rs`, with `pub(super)` names and the same drawing order.
The file helpers stay in `files.rs` and its tests moved to `files/tests.rs`, one
module declaration replacing 135 lines. The card tests still run from
`export_tests.rs`.

Default tests 782; locale keys 2432.

## 0.0.598 — The inspection and render commands are a file per output

`crates/app/src/cli/inspect.rs` and `render.rs` were 994 and 993 lines. The
commands stay where they were and the helpers moved beside them: `inspect/report`
holds the `info` document with its bounds helpers and the two CSV writers,
`inspect/testpoints` the argument struct and the IPC-356, CSV, JSON and table
outputs. On the render side `render/view` takes the view arguments, the export
and print hooks and the deferred startup, `render/pick` the pick arguments and
the hit printer, and `render/edit` the edit arguments and the target and undo
helpers. Bodies moved unchanged; `bom_csv` and `positions_csv` are still
`cli::` paths through a re-export.

Default tests 782; locale keys 2432.

## 0.0.597 — The Gerber writer is a file per concern

`crates/gerber/src/writer.rs` stood at 992 lines, eight short of the file limit.
It is 126 lines now and holds only the module docs, `DEFAULT_APERTURE_NM` and
`gerber_text`. Four siblings take the rest without a rewritten line: `aperture`
the `Registry` and the `ADD` and outline-macro definitions, `attributes` the
`TO` blocks and their reset, `format` the millimetre, `X`/`Y` and distance
helpers, and `objects` the flash, trace, arc, polygon and region emitters with
their contours. Visibility is `pub(super)` and the tests moved to
`writer/tests.rs`. One signature and one emitted byte are unchanged.

Default tests 782; locale keys 2432.

## 0.0.596 — Three doc comments point at what they describe

`crates/app/src/cli/load.rs` had a `///` block for the `.etchio` reader sitting
on `prepare_board` and one that mixed the `load_many` contract into
`side_by_side`. Each block now precedes the item it names: the archive comment is
on `load_project`, the "one path or several files" paragraph is on `load_many`,
and `side_by_side` keeps only the paragraph about how it spreads the work. The
third offender from the review was the P-CAD banner comment above the aperture
tints; it left the file together with the format, so nothing was left to move.
The wording is unchanged.

Default tests 782; locale keys 2432.

## 0.0.595 — The core crates take their millimetres from one pair

The model, ops, DFM, netlist, diff, project and render crates and the CLI still
divided an integer nanometre length by a million in 160 places to format a
finding, a table row or a JSON field. Each site now calls `Nm::to_mm`, so a
report and its console output are formatted from one conversion. Four kinds of
site keep their own arithmetic because they are not that conversion: `f32`
coordinates in the print and drawing paths, distances that are a square root or
a partial length in nanometres, the film's parts-per-million scale, and the mask
area, which multiplies by the two factors in a different order and would round
differently.

Default tests 782; locale keys 2432.

## 0.0.616 — The layer and shape names come from one vocabulary

The layer kind, layer side and aperture shape were each translated by a local
match: four copies of the kind keys, three of the side keys and six of the shape
keys, spread over the Info panel, the filter chips, the property editors, the
export cards, the quick-part dialog, the recognition report, the aperture
library and the editor's family list. `object_info` now owns `kind_key`,
`side_key` and `shape_key`, and the callers keep only the differences they show
today: the Info panel calls the four compound families unsupported, the
recognition report names them, and the library gives them its own nouns. The
editor's `ShapeChoice` gained one `key` method for its own list. Every key string
and every row is the one the window showed before.

Default tests 782; locale keys 2432.

## 0.0.617 — The dialog footers and table headers are drawn in one place

The quick-part, text, align and oversize dialogs each laid out the same footer:
twelve pixels, a separator, six pixels, the right-aligned bordered primary action
and the wide Cancel beside it. The drill, findings and layer tables each laid out
the same header: uppercased tertiary captions split left and right over a
separator. `widgets` now holds `dialog_footer` and `column_header`, and each call
site passes only what differs: the primary's caption and width, or the caption
lists and the one gap before the layer name. The spacing, font size, colours,
button order and separator are the ones the four dialogs and three tables showed
before.

Default tests 782; locale keys 2432.

## 0.0.618 — The length fields share one millimetre drag value

The connect width, the cut position and gap, the profile length and the via pad
and drill each built a millimetre `DragValue` with three decimals and a ` mm`
suffix; only their accepted range and the cut position's drag speed differed.
`widgets::mm_drag` now builds the value and takes those two differences as
arguments. The digits, the suffix, the range and the value written back to the
board are unchanged at all six sites.

Default tests 782; locale keys 2432.

## 0.0.619 — The net cache knows which board it answered for

The cache of object-to-net answers was keyed by the board's revision alone, and
every board starts counting at zero. A freshly loaded board and the panel built
from a source therefore looked like "revision 0, already answered": the Nets tab
and the net picking gate kept the previous board's nets and sizes until the next
edit. The key now carries the shared board's address as well, which tells two
boards apart while they exist, and a load, a document switch and a panel build
ask for fresh answers in the frame that installs them. A test loads two boards at
revision zero and checks that the second one replaces the answers of the first.

Default tests 783; locale keys 2432.

## 0.0.620 — A layer edit refreshes the row the search reads

Renaming a layer, or changing its kind or side, updated the board but not the
layer panel: the row kept the old name and the lowercased text the layer search
matches, so typing the new spelling found nothing until some other edit rebuilt
the rows. The apply path now rebuilds the scene and the rows exactly as the
object property edits already do. The rebuild is inside a method on the shell,
which needs a window and a GPU to exist, so the row builder is covered by the
existing layer-row test and the call itself by the gate rather than by a new
one.

Default tests 783; locale keys 2432.

## 0.0.621 — The four dialogs apply with the general key

The Connect, Cut, Net and Via dialogs borrowed `dfm-waive-apply`, the Apply of
the DFM waiver, because the general key was easy to miss. Nothing looked wrong,
since both keys read "Apply" in English and "Применить" in Russian, but the
waiver's key belongs to a waiver and a change to it would silently rewrite four
dialogs that are not waivers. They now use `action-apply`. A test reads the four
sources and both locales and fails if a dialog takes the waiver's key back or if
the two keys stop saying the same thing.

Default tests 785; locale keys 2432.

## 0.0.622 — The exit summary counts the board the last rebuild saw

The frame kept two object counts that were always the same number. Opening a
file and changing documents wrote both, but a rebuild after an edit wrote only
one, so the summary printed on exit went back to the count of the board as it was
loaded and ignored everything added or deleted since. The duplicate field is
gone: the status line, the fit limit and the exit summary now read the single
count that `rebuild`, the load path and the document switch write. There is no
second number left that could drift.

Default tests 785; locale keys 2432.

## 0.0.623 — Undoing a layer move or deletion restores the stack

Replay treated every recorded layer as a replacement whenever its index was still
in range. Deleting a middle layer or moving one therefore lost a layer on undo:
the restored layer overwrote whatever now occupied that slot, and a move also
recorded its destination as an empty record so redo dropped the moved layer. A
layer record now says whether it is an insertion, a removal or a replacement,
and the move records both ends of the swap. The new tests delete the middle of
three layers and swap the first for the last, then check undo and redo against
the full stack.

Default tests 786; locale keys 2432.

## 0.0.624 — An undone cut restores the region's bounds

Undo restored the cut object by appending a fresh extent for it, but the replay
then truncated the extent arena to the number of surviving objects, so the
restored record pointed past the end. The layer reported no bounds for it and
the object could not be picked or painted even though its points were intact.
The extent arena now truncates only past the highest index a surviving object
still references, which keeps old extents from growing without bound while
protecting the record a restoration appended. The cut test checks the layer's
pre-cut box, the bounds of every object after undo, and that redo still gives
the two pieces.

Default tests 786; locale keys 2432.

## 0.0.625 — The shared D-code allocator starts at 10

The one allocator returned one above the table's highest code, so a table holding
only the low codes Gerber reserves for operations handed out 3 to 10 instead of
the first free drawing code. The layer's own "create a code" path still kept a
separate `>= 10` floor, so the two allocators the deduplication meant to unify
disagreed on the same table. The shared allocator now starts at 10 and the
leftover floor at the call site is gone; the test covers an empty table, one
with only 1 and 2, and one with 10 and 12.

Default tests 787; locale keys 2432.

## 0.0.626 — A rewritten object's holes come from the stack

`ObjectScratch` kept the points and the holes but handed the model call a fresh
`Vec<&[Point]>` on every object, so the panel walk and both film walks still
allocated once per primitive — the one thing the scratch was added to avoid. The
view now fills a fixed array of hole slices and only an object with more than
eight holes falls back to a vector, so an ordinary object is written with no
heap traffic at all. The points, the hole order and the specs passed to the
model are untouched, which the existing panel and film tests compare.

Default tests 787; locale keys 2432.

## 0.0.627 — The clear shrink reuses the pass's own buffers

`shrink_clear` built a fresh `ObjectScratch` inside its per-object helper, so a
film's clear features each paid for a set of vectors that the previous object had
already sized — the growth and scale walks had hoisted exactly that scratch out
of their loops. The scratch is now created once in the shrink walk and passed
down, which is the same set of buffers the other two walks keep. The shrunk
geometry, the aperture codes and the summary counters are unchanged, and the
film tests compare the resulting layers.

Default tests 787; locale keys 2432.

## 0.0.628 — Element names are borrowed instead of built

Every `Start` and `End` event built a `String` for the element name with the
namespace prefix stripped, so an IPC-2581 file paid two allocations per element
— a million-pad file paid two million before reading a single attribute. The
name now borrows the reader's own buffer, since the local part is a suffix of the
qualified name, and the match arms compare it against the same literals as
before. The reader's own `QName` supplies the suffix, which keeps the stripped
name identical for every valid element.

Default tests 787; locale keys 2432.

## 0.0.629 — The pad debug flag is read once per parse

`end_pad` asked the environment for `ETCHARION_DEBUG_IPC` on every pad it closed,
so a million-pad package paid a million lookups into the process environment for
a flag that cannot change mid-file. The parse now reads the variable once when it
starts and keeps the answer on the parser state. The messages themselves stay,
word for word, behind the same variable, and a parse with the variable unset
still writes nothing.

Default tests 787; locale keys 2432.

## 0.0.630 — The picking guard is asked once

`PickIndex::query`, `pick`, `pick_all` and `nearest_snap` each spelled out the
same three skips before touching a candidate: a hidden layer, a layer index past
the end of the board, and an object index past the end of its layer. One
`PickIndex::resolve` now answers all three and hands back the layer and the
object, so the four queries keep only their own test — the kind filter, the exact
hit test, or the snap distance. A hidden layer, an out-of-range layer and an
out-of-range object still drop the candidate with no hit, and the rank and
tolerance comparisons are untouched.

Default tests 787; locale keys 2432.

## 0.0.631 — The undo snapshot is fetched in one place

`transform_targets`, `duplicate`, `delete_many`, `set_object`, `set_net`,
`draw_to_flash`, both cuts and the oversize measurements each opened with the
same two steps: fetch the layer, then capture the object, answering a missing
layer and a missing object with different errors. `capture_in` now performs both
and returns the layer with the snapshot, so each call site keeps only its own
`?` and its own record. The undo labels, the recorded geometry and the two error
variants are unchanged at every site.

Default tests 787; locale keys 2432.

## 0.0.632 — The segment uploads go through the one buffer helper

The overlay setter in `board_gpu/frame.rs` and `upload_segments` in `grid.rs` each
built their vertex buffer by hand — a descriptor with the vertex and copy
usages, then a write into it — although `buffers::upload` does exactly that for
the scene buffers and the region chunks. Both now call it with their own label,
so the overlay and the label, grid and cursor buffers keep the same usage, the
same size and the same labels as before. The empty case still yields no buffer,
because the helper returns `None` for empty bytes.

Default tests 787; locale keys 2432.

## 0.0.633 — A new history field defaults in one place

`Commit::layers`, `library`, `layer_meta` and `panel` each wrote out the nine
fields they do not set — six empty vectors and three absences — while
`components` already took the rest from `Commit::default()`. All five now
use the struct-update form, and the width commit drops the three empty vectors it
repeated for no reason, so the next history field is added to the struct and to
its `Default` and nowhere else. Every constructor still produces the same commit:
same label, same recorded changes, same empty tail.

Default tests 787; locale keys 2432.

## 0.0.634 — The layer search reuses the row's lowercased name

`left_height` lowercased the name of every layer on every frame, although
`LayerRow` has carried `name_lower` and `ty_lower` for exactly the search the
table runs. The estimate now lowercases the needle once and compares it with the
stored field, so a nine-layer stack costs one lowercase per frame instead of
nine. The aperture-count loop and the row constructor were also written twice —
in the left column and in `widgets::layer_rows` — and both now call
`LayerRow::for_layer`, so the count and the search fields of a new field are
filled in one place. The rows, the counts and the height are the same as before.

Default tests 789; locale keys 2432.

## 0.0.635 — The nets table keeps the pin report it prints

The nets table called `etcharion_ops::netlist_report` on every frame the tab was open, and that report builds a `reference.pin` string for every pin and joins the references of every net, only for the panel to print the same rows again. The shell now keeps the report beside the object-to-net answers, keyed by the board's identity and revision, and the panel prints the cached rows. The footer count reads the same rows instead of calling `netlist_count`, so the number under the table and the table itself cannot disagree. `refresh_nets` rebuilds it for a load, a document switch and a panel build, which are the calls that already refresh the answers the picker uses.

Default tests 790; locale keys 2432.

## 0.0.636 — The checklist folds its findings once per report

`widgets::group_findings` walked every included finding on each frame, cloning each rule name and rescanning the groups it had built so far, although the folded checklist can only change when a report is installed, the severity filter moves or the search is typed. The shell now keeps the groups in a cache keyed by the report's epoch, the severity filter and the search text as typed, so a new report, a changed filter or any new search rebuilds it and nothing else does. The rows, their order and their counts are exactly what the fresh fold produced, and a test pins the reuse and each of the three rebuilds.

Default tests 791; locale keys 2432.

## 0.0.637 — The aperture list formats its rows once per board

The apertures tab built a code map from every layer on each frame, formatted `D{code}`, formatted the same code again lowercased for the search, and asked the localiser for every aperture name, only to throw the map away at the end of the frame. The shell now keeps one row per D-code — the two code strings, the name and its lowercase, the shape, the use count and the layer count — and the panel filters and draws those rows. The cache is keyed by the board's identity and revision together with the interface language: a loaded board and a panel both start at revision zero, and a language switch renames the shapes without touching the board. The rows, their order and their numbers are what the map produced before.

Default tests 792; locale keys 2432.

## 0.0.638 — The waiver check reads the board's key, not two rebuilt strings

`sync_waivers` runs once per frame, and to decide that nothing had changed it took the part of the window title after the dash, built a string from it, hashed every layer name into a hexadecimal signature and compared both with the ones from last frame. The condition it guards can only move with the board, so the test is now the board's identity and revision, the same key the net caches use, and the title and the signature are computed only when that key moves. A rename reaches the key because the rename writes through the mutable board access, which bumps the revision; a test now pins that, since a rename that did not bump it would silently keep the old waivers. The waivers resolved for a board, and the report they are applied to, are the same as before.

Default tests 792; locale keys 2432.

## 0.0.639 — Three fields that were written and never read are gone

`FrameState` carried `fps` and `rebuild_ms` and `MenuState` carried `cam_stage`, and a search of the workspace finds only writes to all three: the frame loop smoothed a rate into `fps`, `rebuild` timed itself into `rebuild_ms`, and the stages menu stored the index it had already acted on. None of them was printed, drawn or asserted on, so the fields and the code that fed them are gone, including the per-frame smoothing that existed only for the unread average. The exit summary still prints the median frame time and its rate, computed from the samples the frame times already kept. Nothing the window draws changed.

Default tests 792; locale keys 2432.

## 0.0.640 — The panel title's comment sits on the panel title

Two doc comments in `shell.rs` had lost their owners when the functions under them were extracted. The one describing the table height sat on `panel_frame`, which is a frame, not a table, and the function it describes is no longer in this file, so the comment is gone. The one describing an uppercase panel title with a right-aligned count sat on `shortcut_hint` and belongs on `panel_header`, which still does exactly that. Both comments keep their original wording, moved or deleted, and no code changed.

Default tests 792; locale keys 2432.

## 0.0.641 — The four plain dialog footers are one helper

The cut, connect, net and via dialogs each wrote the same footer by hand: a separator, Cancel on the left and a right-to-left Apply, reading the same two keys and closing the same way. The bordered footer has had `dialog_footer` for a while, so the plain one joins it as `widgets::plain_dialog_footer`, which returns the two clicks and lets each caller keep what they mean. The order, the spacing, the button sizes and the keys are what the four copies drew, and the test that pins the general Apply key now checks the helper and that each dialog calls it. Nothing the four dialogs look like or do has changed.

Default tests 792; locale keys 2432.

## 0.0.642 — Every aperture shape reaches the ODB++ export

The writer used to drop the flash of any shape without a hand-written symbol,
and it wrote a rounded rectangle as a plain rectangle. The symbol table now
covers the circle, the square-cornered unrotated rectangle, the rounded
rectangle with its radius, the obround, the unrotated eight-vertex polygon, the
square donut and the four-spoke thermal; every other shape is written as one
closed surface per ring from its outline, offset by the flash position. The
feature count is the number of records in the body, surfaces included. The
round-trip suite writes one flash for every variant, reopens the job and
compares the reopened bounds with the aperture's own within a micrometre.

Default tests 795; locale keys 2432.

## 0.0.643 — The criterion set after the perf queue

`cargo xtask bench` on the i5-6200U (4 threads), release profile, 2026-11-17,
criterion's default sample. Medians, with criterion's own 2026-10-29 baseline in
the previous column:

- `dfm/run/4k-pads` 77.1 ms (was 84.3 ms) — the hole rule asks a tree now.
- `gerber/write/20k-flashes` 4.50 ms (was 7.43 ms, −39 %).
- `excellon/write/20k-hits` 10.75 ms (was 15.01 ms, −28 %).
- `gerber/parse/20k-flashes` 5.05 ms (was 4.91 ms, +2.9 %, inside the 10 ms
  budget; the parse path was not touched).
- `excellon/parse/20k-hits` 4.94 ms (was 5.03 ms).

The full table is in `docs/benchmarks.md`. Numbers for the per-frame UI caches
are not here: those are a window measurement and the offscreen bench does not
render the dock.

Default tests 795; locale keys 2432.

## 0.0.644 — ODB++ keeps the copper the reader can see

A live round trip of sample's top copper exported 3392 of 3407 objects with
the shape fixes: the fifteen regions were the only kind still missing. Regions
now become one `S` surface each, body first and every hole as another contour,
with `S N` for clear; the writer also writes every polyline segment, a hinted
arc as an `A` record, every clear flag, and a synthetic round symbol for a line
that has no symbol or has zero width. The board now writes 3407 of 3407
objects: 1236 flashes become 1093 pads and 143 region contours, 15 regions stay
regions, and 2156 traces stay traces. Polygons and unhinted arcs reopen as one
trace per edge because this reader has no stroked-polygon primitive; that is
documented and tested rather than left to be discovered.

Default tests 797; locale keys 2432.

## 0.0.644 — A board opens fitted, not as a thumbnail

The first frames of a window arrive before the compositor has sized it, and an
empty scene reported its bounds as a one-millimetre box - a placeholder that kept
a division from zero. The automatic fit ran on the first frame, took the
placeholder for a real board and the eighty-pixel stage for a real stage, and
produced a scale of 0.44 px/mm. Nothing fitted again until the window was
resized, so a board could sit in the middle of the canvas as a thumbnail while
the zoom read 100%.

An empty scene now reports no box at all, and a fit is refused until both the
board and the stage are measurable (240x160 points). Holding the pending flag
instead of clearing it means the fit happens on the first frame where it can be
right. The zoom label reads the new scale against the old fit for one frame
after a load, so that fit is cleared too.

Default tests 800; locale keys 2432.

## 0.0.645 — A bottom part is a bottom part

The ODB++ component record is `CMP <package> <x> <y> <rotation> <mirror>
<reference> <part>`, and the parser read the fifth field as the side. It is the
mirror flag. A CAD export writes a bottom part as rotation 180 with `N`, so every
part of a real job came through on the top: 165 top and 147 bottom were shown as
312 "Top parts", and the layer list drew no "Bottom parts" row at all because it
only appears when a component is on that side.

The file the record lives in decides the side - `comp_+_bot` holds the bottom
ones - and the mirror flag is geometry. A test parses a bottom record and expects
the bottom, and it fails on the old field.

Default tests 801; locale keys 2432.

## 0.0.646 — The parts table names the side

A table sorted by designator mixes the two sides: `0C1` and `0C2` can be on
opposite faces, and nothing in the row said which. The Parts table has a Side
column between Angle and Name now, with the same words the layer list uses, so
the bottom parts the ODB++ reader had been losing are visible as bottom parts
rather than merely counted under a second heading.

Default tests 801; locale keys 2432.

## 0.0.647 — A centroid is the middle of the pads

A component's `position` is the placement origin, and an ODB++ `CMP` record puts
pin 1 or the package anchor there - the place the machine drops the part, not the
place its body sits. The centroid overlay drew its crosshair on that point, and
the pick-and-place table (`positions`) wrote those coordinates as a centroid, so
a machine would have placed every part by its corner pad.

`Component::centroid` is the centre of the box of the pins, or the position for a
part without pins. The overlay, the focus action and the centroid report use it.
Tests cover a four-pin part written at a corner and the report row that follows.

Default tests 804; locale keys 2432.

## 0.0.648 — The parts table keeps its width

Typing a component name in the Parts table widened the dock with every letter and made the typing stutter. Each cell was laid out with `Ui::add_sized`, which justifies the widget to the available width rather than the requested one, so a `TextEdit` took its default 280 points inside a 100-point column; the column, the grid and the content-sized dock followed, and the whole 312-row list relayed out on each keystroke.

The cells are now allocated at an exact width and the widget is placed inside that box, so a long value stays in its column, and the table region scrolls in both directions under its stable `data-scroll` id instead of growing. The header and the rows are still one grid, so they move sideways together. A widget test pins the 100-point name cell against a long value.

Default tests 805; locale keys 2432.

## 0.0.649 — The parts table builds the rows on screen

The Parts table built all 312 rows on every frame, so every keystroke in a name cell relayed out the whole list and the dock felt sticky. The table now asks which rows the clip band shows and builds those plus two on each side, with two spacers keeping the content as tall as the whole list so the scroll bar and offset still describe 312 rows.

The row range is a pure function of the band, the pitch and the count, tested at its edges: an empty list builds nothing, a list shorter than the viewport is built whole, the end of a long list is reached, a band above the list builds nothing, and a filtered list shorter than the offset shows its rows instead of an empty stretch. A search also puts the table back at the top when the query changes. Every cell is a fixed box of the same height, so a row built on its own lines up with the header and a taller cell cannot move the column after it; a widget test pins that and the name cell's width.

Default tests 812; locale keys 2432.

## 0.0.650 — The layer and net tables keep their columns

The Parts table was not the only one that could push the dock out: a layer whose file name ran long, or a net whose reference list did, widened its row by the same route. Both tables draw their name and cell widths from fixed boxes now, the dock's own horizontal scroll takes whatever does not fit, and a hover shows the whole layer name, net or reference list that the column truncates.

The cell box itself is the one the earlier widget test pins, and the width a column keeps is a constant next to the table that uses it.

Default tests 812; locale keys 2432.

## 0.0.648 — A part's frame is the box of its pads

The frame drawn around a part was the box of its pin points plus a fixed
margin. A pin is a point at the centre of its pad, so a two-pad resistor got a
sliver through the middle of two 3.5 mm pads, a quad flat pack got a rectangle
inside its pin field, and every footprint looked different - which is what the
owner saw and asked about.

ODB++ states a pin by its position and the pads are flashes at exactly those
positions, so the reader now gathers each component's pads and stores their box
as the `outline` property, the same one a part created in the editor carries. The
viewer already draws that box, so the frame hugs the copper.

Default tests 813; locale keys 2432.

## 0.0.649 — The datum dialog can take the board's corner

None of the three formats carries a datum: Gerber and ODB++ state coordinates in
whatever space the CAD used, IPC-2581 does the same, and Altium's
`misc/attrlist` in a real job declares `.design_origin = 0, 0` while the board
sits a hundred and sixty millimetres away from it. The yellow marker therefore
sat in empty space, exactly at the file's zero.

The datum dialog could already move the origin to a picked point, but the pick
was the cursor or a typed pair. It has a Board corner button now: the lower-left
corner of the outline layer, or of the whole drawing when the job has no outline,
with X and Y reset to zero, so one Apply datums the job where an operator expects
it. Exports keep their absolute coordinates; only the readout and the grid follow
the datum.

Default tests 813; locale keys 2434.

## 0.0.650 — An imported job opens datumed at its outline

The datum was manual: open a job, open the Datum dialog, pick the corner, apply.
CAM350 datums the drawing itself, and the owner asked why we do not. Nothing in
Gerber, ODB++ or IPC-2581 states a datum, so there is no file field to honour;
the convention is the board's own corner.

A parsed board is now datumed when it is installed: the lower-left of the outline
layer, or of the whole drawing when a job has no outline. A project archive keeps
the origins it saved, and an origin that is already non-zero is left alone, so a
deliberate datum is never overwritten. Exports still write absolute coordinates -
the datum moves the readout, the grid and the marker, not the geometry.

Default tests 815; locale keys 2434.

## 0.0.651 — A layer name gives way, the swatches keep the edge

A layer whose file name ran long pushed its two colour swatches out of the
panel: in a narrow stack they were gone, and in a wide one they drifted after a
name column that grew with the text. The row now splits its width before it
draws: the name gets what the dot, the type picker, the object count and the
swatches leave, and the fixed group is placed from the right so the swatches
keep the row's edge at every panel width. The type picker keeps its 112 points
where there is room and shrinks to a minimum of 36 only when the panel cannot
hold both columns, so nothing overlaps at the 240-point side-panel floor. The
name truncates with the label's ellipsis inside its exact cell and names the
whole value on hover; the dot, grip, picker, swatches and rename field keep
their order and their clicks.

The split is a pure function tested with the object column on and off, at the
narrowest and the widest side panel, and with the name taking everything left
over; a widget test pins that a long name and an empty one both stay in their
cell.

Default tests 820; locale keys 2434.

## 0.0.652 — a pad a nanometre from its pin still frames the part

The frames of the inductors on the owner's sample job were a narrow strip
between the pads while resistors and quad flat packs came out right. Those pads
are flashes, but a feature coordinate is truncated as it is read and a pin's is
rounded: a pad written at `184.2499998` and its pin at `184.250000` land in
neighbouring micrometre buckets, so `4L1` and `8L1` found no pad at all.

A pin that finds no flash now takes the smallest small copper object whose box
contains it - a flash, a surface or a closed ring, and nothing wider than 10 mm
a side, so a pour or a plane can never become a pad. Strokes are left out: the
box of a lead line through a pin is a sliver, the very frame this replaces. The
candidate list is built in the same pass over the copper layers and only walked
for the pins that missed, and the flash lookup is unchanged.

On the job `4L1` and `8L1` now carry 5.0 mm pads and `3R5` 3.5 mm, `8R1` is
byte-identical, and 71 parts gained an outline while none lost or shrank one.

Default tests 822; locale keys 2434.

## 0.0.653 — The wheel belongs to the panel under the pointer

The owner plugged a mouse in, scrolled a panel after zooming the canvas, and
the list stopped moving while the board behind it did. The canvas asked
`response.hovered()` whether the pointer was over it, and egui answers that with
the widget it is currently dragging, not with the rectangle under the pointer:
once the canvas owned a gesture, it owned the wheel over every panel until the
button came up. A device unplugged mid-gesture never sends that release, so the
gesture outlived the hardware.

The canvas and the 3D orbit now ask `ui.rect_contains_pointer`, which reads the
layer stack itself, so a panel or a window on top of the canvas takes the wheel
and the canvas keeps it only where the board is visible. The drag flag is held
against the buttons: no button down, no pan, and the move preview and the rubber
band are dropped on the next frame. A wheel notch decides over a stale pointer
delta in both profiles, and Control+wheel still zooms.

Default tests 826; locale keys 2434.

## 0.0.654 — a Ctrl+wheel keeps its Control to itself

The owner zoomed the board once with Control and the wheel, and from then on a
wheel over a panel did nothing: the list stayed put and the canvas behind it did
not move either. egui decides whether a wheel gesture is a zoom from
`WheelState::modifiers`, the modifiers captured at the start of the scroll, and
clears that snapshot only for `Smoothing`, never for `InTouch` - the state a
gesture that opens with a `Start` phase sits in, which is what a touchpad and a
smooth-scrolling mouse report. One Control bit was `|=`-ed into it and stayed
there, so every later notch was a zoom: `smooth_scroll_delta` was zero and no
`ScrollArea` ever received a delta.

The app now turns egui's scroll-zoom classification off once at startup
(`InputOptions::zoom_modifier` = `NONE`), and the canvas reads Control+wheel from
the ordinary scroll in both profiles, the same rule the mouse zoom used. The UI
scale is untouched: `set_zoom_factor` is written only when the preference
differs from the context, so it was never the fight. A gesture that opens with
`Start` now delivers its later notches to the panels instead of swallowing them
as a zoom.

Default tests 828; locale keys 2434.

## 0.0.655 — a pad centred on the pin frames the part

The owner found three parts on sample whose frame stopped after one pad: `6C2`
and `8C2` covered the left pad and the gap, `4H1` the left pad only, on the top
side while the bottom side came out right. Pads were looked up by the micrometre
bucket of their centre, and these pads sit one nanometre from their pins across
a bucket edge - `202.49799988` in the file, `202.498000` on the pin - so no pin
found a flash at all. The fallback then took the smallest small copper box that
contained the pin, and a 0.45 mm hole pad a fraction of a millimetre away, or a
1.0×1.27 neighbour, is a smaller box than the 1.27×1.8 pad: the frame ended in
the gap.

A pad is now filed under the bucket of its centre and the nine buckets around a
pin are read against a one-micrometre slop, so a centre either side of a bucket
edge still matches. A pad centred on the pin owns it whatever its size, in both
directions; only a pin with no pad at its centre falls back to the smallest
small copper object whose box contains it, so a surface pad still frames a part.

On the job `6C2` is now x 198.307…203.133, y 134.975…136.775, `8C2`
x 224.432…229.258, y 134.975…136.775 and `4H1` x 264.775…267.330,
y 186.113…187.113, all the box of their pads. Both directions are pinned by a
test: a 0.45 mm pad half a millimetre off the pin never joins the frame, and a
pad a nanometre off in the next bucket beats the neighbour that contains the
pin. All 312 parts keep an outline.

Default tests 830; locale keys 2434.

## 0.0.656 — numbered exports are read by their content

The owner's board-A panel export arrived with eleven files and only six
layers: CAM350 numbers its output `G1`, `GRB_6` and `drl1`, and the extension
table knew none of them. A folder import now probes the first 512 bytes of every
file and keeps what opens as Gerber (`G04`, `%FS`, or a leading Gerber command)
or Excellon (`M48`, `METRIC`/`INCH`, `%`, `T…C…`); a NUL byte or invalid UTF-8
means binary and the file is skipped. A real Gerber keeps its content even when
it is named `.nc` or `.drl1`, so sniffing never turns artwork into a drill, and
the layer kind still comes from `%TF.FileFunction` first and the name after it,
which makes `.brd` the outline.

On the folder, `info` now reports ten artwork layers and a drill: `top`, `bot`,
`int1` and `int2` copper, `Mtop` and `Mbot` mask, `border` the outline,
`Layer_9`, `Layer_10` and `ScribeRez` the other three, and the `.drl1` drill with
5 tools and 5668 hits. The six layers that were already imported are unchanged.

Default tests 836; locale keys 2434.

## 0.0.657 — the Origins list stays open when the pointer enters it

The owner's ribbon Origins button opened its list beside the button and lost it
as soon as the pointer left the button, so a row could not be chosen at all. The
list was an egui `SubMenuButton`, which only works inside a menu: it measures
the pointer against the enclosing menu's rectangle, and outside a menu that
rectangle is the whole window, so the pointer crossing the gap counted as
hovering another entry and closed the list.

The ribbon now opens the list through a `Popup` with its own open state
(`widgets::side_menu`): it opens on hover or click, stays open while the pointer
is over the button or over the list with four points of slack across the gap,
lands clicks on the rows, and closes only when the pointer leaves both. A list
opened from the keyboard waits for a click outside or Escape instead of following
a parked mouse. The placement, rows, shortcuts and order are unchanged, and the
menu bar's own Origins submenu keeps `SubMenuButton`: inside a menu its rectangle
is the menu, and it was never broken.

`the_side_menu_stays_open_while_the_pointer_crosses_into_it` drives an
`egui_kittest` harness: it hovers the button, walks the pointer to the row in
eight steps, asserts the row is still there at every step, and then clicks it.
The gap and the diagonal move are both covered without a window or a GPU.

Default tests 837; locale keys 2434.

## 0.0.658 — an armed origin names itself in the status line

The owner armed an origin from the ribbon — Space, Grid, Film box or Panel
array — and the status line kept saying "Nothing selected", as it does with
nothing armed. Every other armed tool names itself, so the arm looked like it had
not taken, and the only feedback was the click that moved the datum.

`origins_ui::origin_armed_text` now feeds the status line with one message
(`origin-armed`) and the origin's own name substituted: `Grid origin: click a
point on the board · Esc cancels`. The selection, the hover hint and the file
path stay where they are, the way they do for Polygon and Cut. Escape now drops
the armed origin too, which is what the line promises and what every armed tool
already did; before this it stayed armed. The Origins menu reads the same naming
key, so the four rows and the line cannot drift apart.

`an_armed_origin_is_named_and_its_gesture_given` pins the English wording.

Default tests 838; locale keys 2436.

## 0.0.659 — the space origin holds its size at every zoom

The owner followed the yellow cross at the space origin through a zoom and found
it wrong at both ends: on the fitted board it covered more than a pad, and with
a pad filling the screen it thinned into the copper and nearly vanished.

The marker's geometry was measured against the board camera rather than the
display, so its weight belonged to the board: nothing about it was expressed in
points, and its 0.6-pixel stroke had no halo to separate it from bare copper.
It is now built from points through `pixels_per_point`, an eight-point arm and
an eight-point radius — a sixteen-pixel ring with the cross reaching its edge —
and a wider dark halo is drawn under the two-point yellow core. The position,
the colour and the grid buffer it shares with the board pass are unchanged, and
the other markers keep their sizes.

Three tests pin the marker: the cross spans the same number of points at 0.5,
10 and 500 px/mm, it grows with the display scale and not with the zoom, and the
halo is drawn wider than the core and before it.

Default tests 841; locale keys 2436.

## 0.0.661 — every position on screen is read from the space origin

The owner moved the space origin with the Datum tool and found the Coords
readout following it while the Info panel's `At` row and the Parts table's
COORD X/Y still printed the absolute file coordinates. Two zeroes were on screen
at once, and the figures agreed with neither the board nor each other.

Every displayed position now goes through one helper,
`ui::oriented::relative`, which subtracts `board.origins.space()` before the
mm/mil scale is applied: the pointer readout, the Info panel's `At` row and
component position, and the Parts table rows. A point left of or below the
origin prints negative, with its sign, rather than being clamped. Exports,
saved projects and the via and datum dialogs keep the file's absolute numbers,
because those are the coordinates a file is written and typed in.

Three tests pin the helper: `(13.5, 25)` against an origin at `(10, 20)` reads
`(3.5, 5)`, a point left of the origin stays negative, and the mil scale
follows the shift.

Default tests 844; locale keys 2436.

## 0.0.665 — the panelizer scribes a V-cut

A V-cut panel scored the board border but carried no layer a fabricator could
read as a scribe: the reference board-A panel has a `ScribeRez` with lines
down the gap centres and along the frame. `ops::panelize` now adds a `V-Cut`
layer of kind `Other`, placed above copper, for `FrameAttachment::VCut`: one
line down the centre of every inter-instance gap in both directions plus the
four field-boundary lines, all running from panel edge to edge. The stroke is
the source profile's line width, or 0.1 mm when the source has no profile.

On the 20 x 10 mm fixture with a 3 mm gap and 5 mm rails the panel is
53 x 33 mm and the layer has exactly 6 lines: vertical at 5.0, 26.5 and
48.0 mm; horizontal at 5.0, 16.5 and 28.0 mm; every coordinate on the instance
grid. A `.etchio` round trip keeps the name and the `Other` kind, the ODB++
matrix row names the layer `V-Cut` and its `OTHER` type reads back as `Other`,
and the Gerber file is named after the layer. Mixed and tab attachments keep
their existing seams; the mouse-bite layer is the next item.

Default tests 846; locale keys 2436.

## 0.0.666 — the film's growth maths leaves the job assembly

`crates/ops/src/film.rs` was 901 lines: the spec, the note and the summary sat
beside the pass that scales the whole film and the pass that grows copper. The
copper growth and the clear-feature shrink are now `film/growth.rs` —
`grow_copper`, the aperture table, the dark objects, the regions, the clear
features and the two helpers that read thickness and plating — while `film.rs`
keeps `compensate`, the per-axis scale about the datum, `film_growth` and the
types. The bodies moved unchanged and gained only `pub(super)` where
`compensate` and `film_growth` call them.

`film.rs` is 626 lines and `film/growth.rs` 290, both under the file gate with
room for the next pass. The twelve compensation tests were not touched.

Default tests 846; locale keys 2436.

## 0.0.667 — the aperture library file is a sibling of the queries

`crates/ops/src/library.rs` was 900 lines: the authoring and query functions sat
beside the document the aperture file writes and the reader it accepts. The file
format — marker, version, the document, `parse_aperture_items`, the ZIP and JSON
readers and writers, and `ApertureFileError` — is now `library/store.rs`;
`library.rs` keeps the item helpers, the footprint placement,
`import_library_report` and the dispatchers that pick ZIP or JSON by the
extension. `library.rs` re-exports the public store items, so
`ops::export_apertures_zip` and its siblings still resolve, and `is_archive`
stayed with the dispatchers that use it.

`library.rs` is 733 lines and `library/store.rs` 188. Neither existing payload
test nor the archive round trip was touched.

Default tests 846; locale keys 2436.

## 0.0.668 — the layer and its arena move out of the board module

`crates/model/src/board/mod.rs` was 936 lines: the layer kind and side, the
aperture vocabulary, the layer with its arena methods and the board stack all
sat in one file. `board/layer.rs` now holds the `Layer` struct and its
`impl Layer` — the arena, the holes, the attributes, the arc hints, the bounds
and `alloc_aperture` — while `board/mod.rs` keeps the enums, `ApertureShape` and
`Aperture`, `ObjectSpec`, `HoleRange`, `Board` and `order_for_render`. The
bodies moved unchanged; nothing gained public visibility.

`board/mod.rs` re-exports `Layer`, so `etcharion_model::Layer`,
`board::Layer` and every `use crate::board::Layer` resolve as before, and the
layer tests in `board/tests.rs` were not touched. `board/mod.rs` is 446 lines
and `board/layer.rs` 514.

Default tests 846; locale keys 2436.

## 0.0.670 — the panelizer perforates its tabs

A tabs or mixed panel routed its border and left bridges, but the bridges
carried two rows of bites just inside the board edges and there was no layer a
fabricator could read as the tab drawing. `panelize` now puts the bridges on a
`Mouse-bite` layer of kind `Other` above copper, with one row of `tab_holes`
holes per bridge on the tab's centre line — the middle of the gap or the rail —
at the `mouse_bite_mm` diameter, spread evenly across the tab width. The same
flashes go on `Mouse-bite_Drill` of kind `Drill`, so the Excellon writer exports
them as hits exactly as it does a via.

On the 20 x 10 mm fixture, a 2 x 2 panel with `tabs_per_edge = 2`,
`tab_mm = 3.0`, `tab_holes = 5` and `mouse_bite_mm = 0.5` has 4 tabs on each
seam and 24 in all, every one 3.0 mm wide and centred on the seam; the 120
holes are 0.5 mm and lie on the tab centre lines, and the drill export has 120
hits. V-cut panels keep their scribe untouched, and a `.etchio` round trip
keeps both layer names.

Default tests 849; locale keys 2436.

## 0.0.671 — a polygon reopens as a region, not a fan of traces

An ODB++ export of a `Polygon` wrote one line feature per edge, so the job came
back with the same copper and the wrong kind: a closed contour had become a
chain of traces, and no consumer could tell it had been one shape. The writer
now emits the polygon's ring as one closed surface — `S P 1`, `OB`/`OS`, `OE`,
`SE` — which is the primitive the reader already turns into a `Region`. A clear
polygon says `S N` like a clear region, and the `F` count counts it once.

A polygon no longer names a line symbol, so its stroke width is not part of the
round trip; the surface is the ring. An arc with a usable `ArcSpec` already
wrote an `A` record and still reopens as an `Arc`; an arc without one keeps the
sampled polyline, because the reader samples `A` and the samples are the only
truth left. The new test writes a four-point polygon and reads back one region
whose outline matches the ring within a micrometre, and writes a hinted arc and
reads back one `Arc`.

Default tests 851; locale keys 2432.

## 0.0.672 — the panel's break lines draw like any other layer

The panelizer put the V-cut scribe and the mouse-bite bridges on `Other` layers
above copper, but the layer shell opened every `Other` layer hidden and the
rows drew in the same grey as an imported document: the assembly was there and
did not read. Both layers now take `LayerColors::PANEL`, the outline palette set
the panel map already paints its marks in, and `rebuild_layers` keeps every
non-mechanical layer visible on first sight. Mechanical documents still open
off, and a toggle by name still wins.

The layer table needed no new code: it lists every board layer, so a `Mouse-bite`
row with kind `Other` was already there, and the DFM rules already filter to
`LayerKind::Copper`. A new test puts an `Other` trace between the two traces of
the copper pair and asserts the measured spacing is still 50 µm, so the panel
drawings cannot join clearance.

Default tests 853; locale keys 2432.

## 0.0.673 — a bare launch opens the interface, not a banner and an exit

`./etcharion-app` printed the title, the subtitle and the language line, then
exited: the window could only be reached by naming a board on the command line,
and nothing said so. The first word is now resolved by `command_of`, a pure
function whose empty case is `Ui(None)`; that case prints the same banner and
then runs the viewer `view` runs. `parse_view_args` treats the path as optional
and `startup` answers `Startup::Empty` without one, so the window opens on the
scene a failed load already leaves: no layers, no pick index, no fit, the origin
marker and the open dialog. `--help`, `version`, every subcommand and
`view <path>` keep their arguments and exit codes.

An empty board had no bounds to fit, and the camera was fitted to the
placeholder anyway, which opened at millions of pixels per millimetre behind a
useless zoom slider; `camera::initial` holds the origin at a fixed scale until a
board gives it an extent, which also covers a load that fails before anything is
read. One test pins the decision and two pin the camera.

Default tests 856; locale keys 2432.

## 0.0.675 — recolouring a layer writes a colour, not a board

Dragging the flash or draw swatch in the layer panel had become heavy on a real
board: every frame of the drag wrote the colour through `SharedBoard::DerefMut`,
which bumped the revision, so the next frame rebuilt the nets, the pin report,
the aperture rows, the waiver signature, the table rows and the checklist text,
and dropped the 3D artwork. The canvas path then called `BoardGpu::new` for the
whole board: three pipelines and their shader modules, plus a full upload of
every segment, shape and region, for one hue that `Scene::recolour` had already
patched.

A colour is now an appearance edit in the ops history: `set_layer_colors` takes
the layers it painted and records one `Commit::colours`, and `History` folds the
frames of one picker press into the step it opened, so a drag is one undo step
and one undo restores both hues. `SharedBoard::recolour_layers` writes through
`Arc::make_mut` without moving the revision, repaints the 3D artwork in place,
and leaves every cache keyed by the revision valid. The shell keeps
`BoardBuffers`, the vertex-buffer handles of the pass, and rewrites only the
recoloured layer's slices with `queue.write_buffer`: no scene build, no pipeline,
no pick index, no DFM run.

Default tests 860; locale keys 2432.

No window timing is claimed for this entry: the round trip runs through the egui
paint callback, so the milliseconds are not measurable without a window and were
not measured. The CPU side alone — `Scene::recolour` over one layer's ranges — is
measurable headless, but it is the part that was already cheap; the removed work
is the triangulation, the pipeline build and the cache passes, which the tests
pin as not happening rather than as a number.

## 0.0.676 — a quick part records its component, not the list

The owner creates parts one after another from picked pads, and after a few
hundred the editor answered taps slowly: every placement had pushed a `Commit`
holding the component list **twice**, so N parts cost O(N²) components copied and
kept, and a click that opened the Parts table editor copied the growing list once
more. The confirmation on the last part also appeared not to take, and the
flashes that had been picked seemed to vanish with it.

A part now records a delta: `ComponentEdit::Added` with the index the component
took, and a table edit records `ComponentEdit::Changed` with the one component
before and after. Undo removes the appended entry and redo inserts it back at
the same index, so the list order survives; a designator or angle rename puts
the one component back. There is no whole-list variant left because nothing in
the history replaces the list — a format import writes `board.components`
directly and starts a fresh history.

The history test creates 500 parts on a two-pad board and asserts the undo stack
holds 500 component entries, one per part, not two full lists per step — about
250 000 entries over the run under the old commit, against 500 now. The same
walk keeps both pads: every flash that was on the layer before the two-part
sequence is still there with the same record and the same points, and undo of a
part removes only the component. The picked flashes were never lost — the part
commit never touched a layer, and the pads keep their index and points through
undo and redo; what disappeared on Apply was the selection overlay that had
framed the picks, and the new part's rectangle draws only while its side's part
view and the part-centroid toggle are on.

Default tests 865; locale keys 2432. The 500-part loop takes 12.9 ms in the
unoptimised test profile on the i5-6200U; the number is the debug figure, not a
release claim.

## 0.0.677 — the summary names the border, and debris names what crosses it

`info` printed one `bounds:` line, the union of every layer, and the owner could
not tell it apart from the outline the measure tool read as 191.800 × 172.000 mm
on the 2×2 panel. The board now answers with `Board::outline_bounds`, the union
of the outline layers' centre lines, and both `info` and the load summary print
it as `border: 191.800 × 172.000 mm` beside the unchanged `bounds:`; `info
--json` carries the same box as `border_mm` and the schema lists it. The
distinction is deliberate: `bounds` includes strokes and aperture extents,
`border` is the drawn edge, so a 0.01 mm frame line does not grow the size an
operator measures. `debris --outside-border` groups the objects whose drawn
bounds cross that edge by layer and kind, with the largest overshoot and one
position; on the 2×2 it reports only `ScribeRez`, four traces 0.090 mm past the
border, because their 0.3 mm aperture is drawn on centre lines inset 0.06 mm
from the edge. That is the V-cut scribe feature, not a misread border: the
centre lines are inside, and no code changes for it.

Default tests 868; locale keys 2432.

## 0.0.698 — The first production cycle

The owner wrote a component-placement program for the installation machine using
only this application: the parts were placed and checked in the viewer, the
positions exported from it, and the machine's program built from that file. Every
coordinate matched, 100%, with no manual correction — the first end-to-end
production use of the tool.

What the result says about the parts that were changed for it: a quick part's
centroid is the middle of its pads (not the placement origin), the datum the
operator sets governs every readout and every report, the CSV names the datum and
the document it came from, and the pad frames are the pads rather than their
bounding box. Those four were all wrong within the last week and all four are in
the path this file went through.

Default tests 941; locale keys 2432.

## 0.0.757 — The defaults are a touchpad and a quiet HUD

`Layout::default()` opened with the mouse profile and the camera HUD on, so a
fresh install started with a pointer rule written for a mouse and a diagnostics
panel over the board. Both are now what a laptop user expects: the touchpad
profile and the HUD off. The saved file wins as before, so an existing layout
keeps its own choice; the owner's was reset to these two values by hand.

Default tests 1139; locale keys 2534.

## Test and build health

| Stage | Tests | Crates | Internal edges | Locale keys |
|---|---:|---:|---:|---:|
| 0.0.1 | 41 | 18 | 68 | 18 |
| 0.0.2 | 46 | 18 | 68 | 21 |
| 0.0.3 | 52 | 18 | 69 | 27 |
| 0.0.4–0.0.5 | 81 | 18 | 71 | 35 |
| 0.0.6 | 90 | 18 | 73 | 35 |
| 0.0.7 | 98 | 18 | 74 | 36 |
| 0.0.8 | 103 | 18 | 74 | 36 |
| 0.0.9 | 108 | 18 | 74 | 37 |
| 0.0.10 | 114 | 18 | 75 | 37 |
| 0.0.11 | 120 | 18 | 75 | 37 |
| 0.0.12 | 124 | 18 | 76 | 37 |
| 0.0.13 | 127 | 18 | 75 | 47 |
| 0.0.14–0.0.18 | 131 | 18 | 75 | 144 |
| 0.0.19 | 134 | 18 | 75 | 152 |
| 0.0.20 | 134 | 18 | 75 | 180 |
| 0.0.21 | 134 | 18 | 75 | 242 |
| 0.0.22 | 136 | 18 | 75 | 256 |
| 0.0.23 | 138 | 18 | 75 | 286 |
| 0.0.24 | 138 | 18 | 75 | 354 |
| 0.0.25 | 138 | 18 | 75 | 372 |
| 0.0.26 | 138 | 18 | 75 | 372 |
| 0.0.27 | 142 | 18 | 76 | 372 |
| 0.0.28 | 142 | 18 | 76 | 376 |
| 0.0.29 | 144 | 18 | 76 | 394 |
| 0.0.30 | 145 | 18 | 76 | 394 |
| 0.0.31 | 149 | 18 | 76 | 394 |
| 0.0.32 | 149 | 18 | 76 | 404 |
| 0.0.33 | 151 | 18 | 76 | 404 |
| 0.0.34 | 151 | 18 | 76 | 414 |
| 0.0.35 | 156 | 18 | 76 | 414 |
| 0.0.36 | 160 | 18 | 76 | 414 |
| 0.0.37 | 162 | 18 | 76 | 414 |
| 0.0.38 | 165 | 18 | 76 | 414 |
| 0.0.39 | 167 | 18 | 76 | 414 |
| 0.0.40 | 171 | 18 | 76 | 414 |
| 0.0.41 | 173 | 18 | 76 | 414 |
| 0.0.42 | 176 | 18 | 76 | 414 |
| 0.0.43 | 176 | 18 | 76 | 414 |
| 0.0.44 | 176 | 18 | 76 | 414 |
| 0.0.45 | 176 | 18 | 76 | 414 |
| 0.0.46 | 181 | 18 | 76 | 414 |
| 0.0.47 | 181 | 18 | 76 | 420 |
| 0.0.48 | 182 | 18 | 76 | 420 |
| 0.0.49 | 183 | 18 | 76 | 420 |
| 0.0.50 | 184 | 18 | 76 | 420 |
| 0.0.51 | 185 | 18 | 76 | 420 |
| 0.0.52 | 185 | 18 | 76 | 420 |
| 0.0.53 | 185 | 18 | 76 | 426 |
| 0.0.54 | 185 | 16 | 39 | 426 |
| 0.0.55 | 188 | 16 | 39 | 426 |
| 0.0.56 | 188 | 16 | 39 | 426 |
| 0.0.57 | 188 | 16 | 39 | 426 |
| 0.0.58 | 188 | 16 | 39 | 426 |
| 0.0.59 | 188 | 16 | 39 | 426 |
| 0.0.60 | 188 | 16 | 39 | 426 |
| 0.0.61 | 189 | 16 | 39 | 426 |
| 0.0.62 | 205 | 16 | 39 | 426 |
| 0.0.63 | 205 | 16 | 39 | 426 |
| 0.0.64 | 209 | 16 | 39 | 428 |
| 0.0.65 | 212 | 16 | 39 | 428 |
| 0.0.66 | 217 | 16 | 39 | 448 |
| 0.0.67 | 223 | 16 | 39 | 448 |
| 0.0.68 | 224 | 16 | 39 | 448 |
| 0.0.69 | 226 | 16 | 39 | 448 |
| 0.0.70 | 231 | 16 | 39 | 448 |
| 0.0.71 | 236 | 16 | 39 | 448 |
| 0.0.72 | 241 | 16 | 39 | 482 |
| 0.0.73 | 244 | 16 | 39 | 482 |
| 0.0.74 | 247 | 16 | 39 | 482 |
| 0.0.75 | 248 | 16 | 39 | 482 |
| 0.0.76 | 253 | 16 | 39 | 482 |
| 0.0.77 | 260 | 16 | 39 | 482 |
| 0.0.78 | 266 | 16 | 39 | 500 |
| 0.0.79 | 276 | 16 | 39 | 500 |
| (geometry) | 282 | 16 | 39 | 500 |
| 0.0.80 | 298 | 16 | 39 | 500 |
| 0.0.81 | 307 | 16 | 39 | 500 |
| 0.0.82 | 309 | 16 | 39 | 502 |
| 0.0.83 | 312 | 16 | 39 | 502 |
| 0.0.84 | 314 | 16 | 39 | 508 |
| 0.0.85 | 316 | 16 | 39 | 528 |
| 0.0.86 | 316 | 16 | 39 | 536 |
| 0.0.87 | 318 | 16 | 39 | 538 |
| 0.0.88 | 318 | 16 | 39 | 538 |
| 0.0.89 | 323 | 16 | 39 | 586 |
| 0.0.90 | 331 | 16 | 39 | 586 |
| 0.0.91 | 332 | 16 | 39 | 586 |
| 0.0.92 | 332 | 16 | 39 | 586 |
| 0.0.93 | 333 | 16 | 39 | 590 |
| 0.0.94 | 333 | 16 | 39 | 590 |
| 0.0.95 | 338 | 16 | 39 | 592 |
| 0.0.96 | 339 | 16 | 39 | 592 |
| 0.0.97 | 341 | 16 | 39 | 624 |
| 0.0.98 | 344 | 16 | 39 | 624 |
| 0.0.99 | 344 | 16 | 39 | 636 |
| 0.0.100 | 344 | 16 | 39 | 640 |
| 0.0.101 | 344 | 16 | 39 | 666 |
| 0.0.102 | 344 | 16 | 39 | 666 |
| 0.0.103 | 346 | 16 | 39 | 672 |
| 0.0.104 | 346 | 16 | 39 | 676 |
| 0.0.105 | 346 | 16 | 39 | 676 |
| 0.0.106 | 346 | 16 | 39 | 676 |
| 0.0.107 | 346 | 16 | 39 | 676 |
| 0.0.108 | 346 | 16 | 39 | 676 |
| 0.0.109 | 346 | 16 | 39 | 676 |
| 0.0.110 | 348 | 16 | 39 | 690 |
| 0.0.111 | 348 | 16 | 39 | 690 |
| 0.0.112 | 348 | 16 | 39 | 690 |
| 0.0.113 | 348 | 16 | 39 | 694 |
| 0.0.114 | 350 | 16 | 39 | 696 |
| 0.0.115 | 350 | 16 | 39 | 698 |
| 0.0.117 | 350 | 16 | 39 | 698 |
| 0.0.118 | 350 | 16 | 39 | 698 |
| 0.0.119 | 350 | 16 | 39 | 698 |
| 0.0.120 | 352 | 16 | 39 | 710 |
| 0.0.121 | 357 | 16 | 39 | 710 |
| 0.0.122 | 359 | 16 | 39 | 710 |
| 0.0.123 | 362 | 16 | 39 | 710 |
| 0.0.124 | 364 | 16 | 39 | 710 |
| 0.0.125 | 364 | 16 | 39 | 710 |
| 0.0.126 | 365 | 16 | 39 | 710 |
| 0.0.127 | 368 | 16 | 39 | 710 |
| 0.0.128 | 371 | 16 | 39 | 720 |
| 0.0.129 | 371 | 16 | 39 | 720 |
| 0.0.130 | 371 | 16 | 39 | 720 |
| 0.0.131 | 372 | 16 | 39 | 720 |
| 0.0.132 | 372 | 16 | 39 | 726 |
| 0.0.133 | 372 | 16 | 39 | 728 |
| 0.0.134 | 372 | 16 | 39 | 728 |
| 0.0.135 | 372 | 16 | 39 | 728 |
| 0.0.136 | 373 | 16 | 39 | 736 |
| 0.0.137 | 373 | 16 | 39 | 744 |
| 0.0.138 | 373 | 16 | 39 | 746 |
| 0.0.139 | 374 | 15 | 39 | 750 |
| 0.0.140 | 376 | 15 | 39 | 750 |
| 0.0.141 | 377 | 15 | 39 | 750 |
| 0.0.142 | 377 | 15 | 39 | 750 |
| 0.0.143 | 377 | 15 | 39 | 750 |
| 0.0.144 | 377 | 15 | 39 | 750 |
| 0.0.145 | 377 | 15 | 39 | 750 |
| 0.0.146 | 378 | 15 | 39 | 750 |
| 0.0.147 | 378 | 15 | 39 | 750 |
| 0.0.148 | 378 | 15 | 39 | 750 |
| 0.0.149 | 378 | 15 | 39 | 750 |
| 0.0.150 | 378 | 15 | 39 | 750 |
| 0.0.151 | 378 | 15 | 39 | 754 |
| 0.0.152 | 378 | 15 | 39 | 754 |
| 0.0.153 | 378 | 15 | 39 | 754 |
| 0.0.154 | 378 | 15 | 39 | 754 |
| 0.0.155 | 378 | 15 | 39 | 754 |
| 0.0.156 | 378 | 15 | 39 | 754 |
| 0.0.157 | 379 | 15 | 39 | 754 |
| 0.0.158 | 379 | 15 | 39 | 754 |
| 0.0.159 | 380 | 15 | 39 | 754 |
| 0.0.160 | 380 | 15 | 39 | 764 |
| 0.0.161 | 381 | 15 | 39 | 772 |
| 0.0.162 | 381 | 15 | 39 | 772 |
| 0.0.163 | 381 | 16 | 39 | 772 |
| 0.0.164 | 381 | 16 | 39 | 780 |
| 0.0.165 | 381 | 16 | 39 | 780 |
| 0.0.166 | 382 | 16 | 39 | 782 |
| 0.0.167 | 382 | 16 | 39 | 784 |
| 0.0.168 | 382 | 16 | 39 | 788 |
| 0.0.169 | 382 | 16 | 39 | 788 |
| 0.0.170 | 383 | 16 | 39 | 814 |
| 0.0.171 | 385 | 16 | 39 | 842 |
| 0.0.172 | 385 | 16 | 39 | 842 |
| 0.0.173 | 385 | 16 | 39 | 848 |
| 0.0.174 | 385 | 16 | 39 | 848 |
| 0.0.175 | 386 | 16 | 39 | 850 |
| 0.0.176 | 387 | 16 | 39 | 852 |
| 0.0.177 | 388 | 16 | 39 | 852 |
| 0.0.178 | 389 | 16 | 39 | 852 |
| 0.0.179 | 390 | 16 | 39 | 862 |
| 0.0.180 | 390 | 16 | 39 | 862 |
| 0.0.181 | 393 | 16 | 39 | 876 |
| 0.0.182 | 394 | 16 | 39 | 886 |
| 0.0.183 | 394 | 16 | 39 | 886 |
| 0.0.184 | 394 | 16 | 39 | 886 |
| 0.0.185 | 396 | 16 | 39 | 886 |
| 0.0.186 | 396 | 16 | 39 | 886 |
| 0.0.187 | 398 | 16 | 39 | 908 |
| 0.0.188 | 398 | 16 | 39 | 908 |
| 0.0.189 | 402 | 16 | 39 | 928 |
| 0.0.190 | 408 | 16 | 39 | 936 |
| 0.0.191 | 416 | 16 | 39 | 964 |
| 0.0.192 | 418 | 16 | 39 | 982 |
| 0.0.193 | 419 | 16 | 39 | 980 |
| 0.0.194 | 420 | 16 | 39 | 984 |
| 0.0.195 | 425 | 16 | 39 | 998 |
| 0.0.196 | 426 | 16 | 39 | 998 |
| 0.0.197 | 427 | 16 | 39 | 1010 |
| 0.0.198 | 428 | 16 | 39 | 1010 |
| 0.0.199 | 428 | 16 | 39 | 1010 |
| 0.0.200 | 429 | 16 | 39 | 1012 |
| 0.0.201 | 429 | 16 | 39 | 1012 |
| 0.0.202 | 430 | 16 | 39 | 1016 |
| 0.0.203 | 435 | 16 | 39 | 1050 |
| 0.0.204 | 435 | 16 | 39 | 1050 |
| 0.0.205 | 435 | 16 | 39 | 1050 |
| 0.0.206 | 434 | 16 | 39 | 1050 |
| 0.0.207 | 434 | 16 | 39 | 1078 |
| 0.0.208 | 437 | 16 | 39 | 1098 |
| 0.0.209 | 437 | 16 | 39 | 1098 |
| 0.0.210 | 438 | 16 | 39 | 1110 |
| 0.0.211 | 440 | 16 | 39 | 1136 |
| 0.0.212 | 440 | 16 | 39 | 1138 |
| 0.0.213 | 440 | 16 | 39 | 1140 |
| 0.0.214 | 444 | 16 | 39 | 1140 |
| 0.0.215 | 446 | 16 | 39 | 1146 |
| 0.0.216 | 449 | 16 | 39 | 1146 |
| 0.0.217 | 450 | 16 | 39 | 1146 |
| 0.0.218 | 453 | 16 | 39 | 1176 |
| 0.0.219 | 453 | 16 | 39 | 1176 |
| 0.0.220 | 452 | 16 | 39 | 1166 |
| 0.0.221 | 456 | 16 | 39 | 1166 |
| 0.0.222 | 461 | 16 | 39 | 1240 |
| 0.0.223 | 474 | 16 | 39 | 1274 |
| 0.0.224 | 477 | 16 | 39 | 1274 |
| 0.0.225 | 478 | 16 | 39 | 1286 |
| 0.0.226 | 481 | 16 | 39 | 1320 |
| 0.0.227 | 481 | 16 | 39 | 1322 |
| 0.0.228 | 481 | 16 | 39 | 1336 |
| 0.0.229 | 484 | 16 | 39 | 1362 |
| 0.0.230 | 485 | 16 | 39 | 1384 |
| 0.0.231 | 487 | 16 | 39 | 1400 |
| 0.0.232 | 487 | 16 | 39 | 1440 |
| 0.0.233 | 489 | 16 | 39 | 1440 |
| 0.0.234 | 489 | 16 | 39 | 1440 |
| 0.0.235 | 492 | 16 | 39 | 1440 |
| 0.0.236 | 492 | 16 | 39 | 1440 |
| 0.0.237 | 493 | 16 | 39 | 1452 |
| 0.0.238 | 493 | 16 | 39 | 1452 |
| 0.0.239 | 495 | 16 | 39 | 1456 |
| 0.0.240 | 495 | 16 | 39 | 1462 |
| 0.0.241 | 495 | 16 | 39 | 1470 |
| 0.0.242 | 496 | 16 | 39 | 1470 |
| 0.0.243 | 496 | 16 | 39 | 1476 |
| 0.0.244 | 500 | 16 | 39 | 1476 |
| 0.0.245 | 500 | 16 | 39 | 1478 |
| 0.0.246 | 502 | 16 | 39 | 1486 |
| 0.0.247 | 504 | 16 | 39 | 1486 |
| 0.0.248 | 506 | 16 | 39 | 1486 |
| 0.0.249 | 509 | 16 | 39 | 1486 |
| 0.0.250 | 509 | 16 | 39 | 1486 |
| 0.0.251 | 509 | 16 | 39 | 1486 |
| 0.0.252 | 512 | 16 | 39 | 1486 |
| 0.0.253 | 512 | 16 | 39 | 1500 |
| 0.0.254 | 512 | 16 | 39 | 1504 |
| 0.0.255 | 513 | 16 | 39 | 1504 |
| 0.0.256 | 514 | 16 | 39 | 1504 |
| 0.0.257 | 514 | 16 | 39 | 1504 |
| 0.0.258 | 515 | 16 | 39 | 1528 |
| 0.0.259 | 516 | 16 | 39 | 1532 |
| 0.0.260 | 516 | 16 | 39 | 1532 |
| 0.0.261 | 526 | 16 | 39 | 1580 |
| 0.0.262 | 529 | 16 | 39 | 1590 |
| 0.0.263 | 529 | 16 | 39 | 1590 |
| 0.0.264 | 529 | 16 | 39 | 1588 |
| 0.0.265 | 529 | 16 | 39 | 1588 |
| 0.0.266 | 529 | 16 | 39 | 1594 |
| 0.0.267 | 532 | 16 | 39 | 1598 |
| 0.0.268 | 532 | 16 | 39 | 1598 |
| 0.0.269 | 532 | 16 | 39 | 1602 |
| 0.0.270 | 532 | 16 | 39 | 1608 |
| 0.0.271 | 535 | 16 | 39 | 1632 |
| 0.0.272 | 536 | 16 | 39 | 1644 |
| 0.0.273 | 537 | 16 | 39 | 1644 |
| 0.0.274 | 538 | 16 | 39 | 1644 |
| 0.0.275 | 540 | 16 | 39 | 1644 |
| 0.0.276 | 540 | 16 | 39 | 1644 |
| 0.0.277 | 541 | 16 | 39 | 1650 |
| 0.0.278 | 543 | 16 | 39 | 1660 |
| 0.0.279 | 544 | 16 | 39 | 1660 |
| 0.0.280 | 544 | 16 | 39 | 1660 |
| 0.0.281 | 544 | 16 | 39 | 1660 |
| 0.0.282 | 545 | 16 | 39 | 1668 |
| 0.0.283 | 547 | 16 | 39 | 1674 |
| 0.0.284 | 547 | 16 | 39 | 1674 |
| 0.0.285 | 547 | 16 | 39 | 1674 |
| 0.0.286 | 548 | 16 | 39 | 1674 |
| 0.0.287 | 549 | 16 | 39 | 1674 |
| 0.0.288 | 549 | 16 | 39 | 1678 |
| 0.0.289 | 549 | 16 | 39 | 1684 |
| 0.0.290 | 549 | 16 | 39 | 1684 |
| 0.0.291 | 549 | 16 | 39 | 1684 |
| 0.0.292 | 549 | 16 | 39 | 1684 |
| 0.0.293 | 549 | 16 | 39 | 1684 |
| 0.0.294 | 550 | 16 | 39 | 1688 |
| 0.0.295 | 550 | 16 | 39 | 1688 |
| 0.0.296 | 550 | 16 | 39 | 1750 |
| 0.0.297 | 550 | 16 | 39 | 1750 |
| 0.0.298 | 550 | 16 | 39 | 1750 |
| 0.0.299 | 550 | 16 | 39 | 1750 |
| 0.0.300 | 551 | 16 | 39 | 1792 |
| 0.0.301 | 551 | 16 | 39 | 1792 |
| 0.0.302 | 551 | 16 | 39 | 1792 |
| 0.0.303 | 551 | 16 | 39 | 1792 |
| 0.0.304 | 551 | 16 | 39 | 1798 |
| 0.0.305 | 551 | 16 | 39 | 1806 |
| 0.0.306 | 551 | 16 | 39 | 1808 |
| 0.0.307 | 551 | 16 | 39 | 1808 |
| 0.0.308 | 553 | 16 | 39 | 1870 |
| 0.0.309 | 557 | 16 | 39 | 1868 |
| 0.0.310 | 557 | 16 | 39 | 1868 |
| 0.0.311 | 559 | 16 | 39 | 1868 |
| 0.0.312 | 560 | 16 | 39 | 1872 |
| 0.0.313 | 560 | 16 | 39 | 1880 |
| 0.0.314 | 564 | 16 | 39 | 1880 |
| 0.0.315 | 562 | 16 | 39 | 1880 |
| 0.0.316 | 565 | 16 | 39 | 1900 |
| 0.0.317 | 565 | 16 | 39 | 1904 |
| 0.0.318 | 568 | 16 | 39 | 1914 |
| 0.0.319 | 572 | 16 | 39 | 1922 |
| 0.0.320 | 576 | 16 | 39 | 1958 |
| 0.0.321 | 578 | 16 | 39 | 1960 |
| 0.0.322 | 580 | 16 | 39 | 1960 |
| 0.0.323 | 584 | 16 | 39 | 1966 |
| 0.0.324 | 586 | 16 | 39 | 1970 |
| 0.0.325 | 591 | 16 | 39 | 1970 |
| 0.0.326 | 593 | 16 | 39 | 1970 |
| 0.0.327 | 603 | 16 | 39 | 2012 |
| 0.0.328 | 610 | 16 | 39 | 2114 |
| 0.0.329 | 611 | 16 | 39 | 2324 |
| 0.0.330 | 611 | 16 | 39 | 2352 |
| 0.0.331 | 612 | 16 | 39 | 2354 |
| 0.0.332 | 612 | 16 | 39 | 2354 |
| 0.0.333 | 614 | 16 | 39 | 2354 |
| 0.0.334 | 615 | 16 | 39 | 2354 |
| 0.0.335 | 615 | 16 | 39 | 2354 |
| 0.0.336 | 616 | 16 | 39 | 2354 |
| 0.0.337 | 617 | 16 | 39 | 2354 |
| 0.0.338 | 619 | 16 | 39 | 2358 |
| 0.0.339 | 621 | 16 | 39 | 2360 |
| 0.0.340 | 621 | 16 | 39 | 2360 |
| 0.0.341 | 623 | 16 | 39 | 2290 |
| 0.0.342 | 623 | 16 | 39 | 2290 |
| 0.0.343 | 623 | 16 | 39 | 2290 |
| 0.0.344 | 623 | 16 | 39 | 2290 |
| 0.0.345 | 623 | 16 | 39 | 2290 |
| 0.0.346 | 623 | 16 | 39 | 2290 |
| 0.0.347 | 623 | 16 | 39 | 2290 |
| 0.0.348 | 623 | 16 | 39 | 2290 |
| 0.0.349 | 623 | 16 | 39 | 2290 |
| 0.0.350 | 623 | 16 | 39 | 2290 |
| 0.0.351 | 623 | 16 | 39 | 2290 |
| 0.0.352 | 623 | 16 | 39 | 2290 |
| 0.0.353 | 623 | 16 | 39 | 2290 |
| 0.0.354 | 624 | 16 | 39 | 2290 |
| 0.0.355 | 624 | 16 | 39 | 2290 |
| 0.0.356 | 624 | 16 | 39 | 2290 |
| 0.0.357 | 624 | 16 | 39 | 2290 |
| 0.0.358 | 624 | 16 | 39 | 2290 |
| 0.0.359 | 626 | 16 | 39 | 2308 |
| 0.0.360 | 626 | 16 | 39 | 2308 |

The table stops at 0.0.360: later stages are counted by their entries above. The
two figures a stage reports are the tests the default run passes and the messages
in the two Fluent resources together, which are the numbers `cargo test
--workspace` and `cargo xtask i18n-check` print; some entries between 0.0.503 and
0.0.530 counted `#[test]` attributes instead and are a few higher than a run.

The 0.0.81 figure is the default `cargo test --workspace` run. The three widget
snapshots add three more under `--features snapshots`.

## 0.0.678 — the part frame turns with the part

The owner placed a part at an angle and got a large upright rectangle around a
diamond of pads: the frame was the axis-aligned box of the pads, so its sides
followed the board axes rather than the part. `part_corners` now un-rotates the
corners of that box about the component position by the placement angle, takes
the box in the part's own frame and turns its four corners back, so a part at
45° draws a diamond and a part at 90° draws the 0° frame turned a quarter turn.
Zero degrees returns the old corners unchanged; the box centre and the centroid
remain the same point, so the crosshair has not moved. `part_bounds` stays the
axis-aligned box that hover and focus read, and the oriented frame lives beside
it in `part_corners`.

Default tests 872; locale keys 2432. No window timing is claimed: the change is
arithmetic on eight corners per part in the existing overlay pass, and the tests
pin the corners at 0°, 45° and 90°, the swapped extents of the quarter turn and
the frame centre against the centroid.

## 0.0.679 — a diamond pair gets a frame along its pads

`C247` and `C268` have pads drawn as squares turned 45°, and their frame was the
upright box around both diamonds: the part's own rotation is zero, so the angle
had to come from somewhere else. `part_corners` now asks three places in order —
the placement angle when it is not zero, the pad aperture's rotation (read
through the layer's aperture map, with the flash under each pin found in the pick
index), then the line through the two pads of a two-pad part — and measures the
pads in the part's own frame with their un-rotated size before turning the box
back. A 1 mm diamond pair at the corners of a 2 mm square therefore comes out as
a 3.83 × 1 mm rectangle whose long side runs between the pads and whose corners
are the diamonds' outer vertices, not as the 2.8 mm square around them. Zero
degrees still returns the old axis-aligned corners, a part with upright pads
keeps them even when the pads sit on a diagonal, and the frame centre stays on
the centroid.

Default tests 876; locale keys 2432. No window timing is claimed: the change adds
one pick-index lookup per pin when the overlay is rebuilt and arithmetic on four
corners per pad, and the tests pin the diamond rectangle's four coordinates, the
unchanged upright corners, the frame centre against the centroid and the 45°
axis of a two-pad line.

## 0.0.680 — a part frame is the pads, edge to edge

The owner's frame carried a 0.4 mm margin around the pad box and the rotated path
turned two 1 mm diamonds into a 3.83 × 1 mm band, so the line sat off the copper
at every angle. `local_box` now measures each pad's own oriented rectangle — its
own rotation against the frame's — and takes the union, and the axis-aligned path
asks the same function instead of adding the margin, so 0° and 90° lose it as
well: two 1 mm pads 2 mm apart give exactly 3 × 1, and a quarter turn later
1 × 3, with the sides on the pads' outer edges at ±1.5 and ±0.5. A diamond pair
2 mm apart gives a square of 1 + √2 ≈ 2.41 mm on the 45° axis whose left and
right corners are the diamonds' outer vertices at ±1.707, 2 + √2 apart; the
2.83 mm square would stand on each diamond's √2 bounding box and reach past those
vertices, outside the pads. Only a pin with no aperture behind it keeps the
margin, because a bare point has no width to draw on, and a stored `outline`
still stands in when no aperture answered at all.

Default tests 879; locale keys 2432. No window timing is claimed: the change is
the same one pick-index lookup per pin and arithmetic on four reaches per pad in
the existing overlay rebuild, and the tests pin the corners of the 0° and 90°
pairs, the diamond square's vertices and side, the upright pads on a diagonal,
the pin-only margin and the frame centre against the centroid.

## 0.0.681 — the pads answer before the stored box, and a 4-gon is a square

`C247`, `C268` and `DA202` still drew a square because their pads are four-sided
polygons: the aperture says `p1.06x4x0`, whose first vertex points along `+x`, so
the copper is a diamond — but the frame read the vertex diameter as a side and
the vertex angle as the shape's angle, and the union of the two came out as the
1.908 × 1.908 box the ODB reader also records as `outline`. `PadShape` now reads
a 4-gon as the square it is, side `diameter / √2` turned 45°, so the frame turns
onto the pads. `local_box` also uses exactly one source: the aperture pads when
any pin has one (a bare pin only holds the frame out to itself, no margin), the
stored `outline` exactly and only when no pad answered, and the 0.4 mm margin
last, for a part whose pins are all points. `C247`'s pair therefore becomes a
1.95 × 0.75 mm rectangle on the diagonal whose four corners are the diamonds'
outer vertices, and `part_bounds` reports the same union.

Default tests 882; locale keys 2432. No window timing is claimed: the change is
one branch in the aperture reader and the same one pick-index lookup per pin in
the existing overlay rebuild; the tests pin the corners of a polygon diamond
pair at `C247`'s coordinates, a stored box that loses to the pads, an outline
that is used exactly with no margin, and the unchanged pin-only margin.

## 0.0.682 — the frame the viewer draws, printable as numbers

`etcharion parts <path> --frames` prints the reference, the centroid and the four
corners of every part's frame, in the order the overlay draws them, and
`--json --frames` prints the same frames as a report with its own schema
(`schema part-frames`). The arithmetic moved out of `parts_view` into
`ui::part_frame::part_frame`, which the shell now calls: it takes the board, the
component index and, when the caller has one, the pick index, so the drift this
command exists to catch cannot come from two copies of the maths. The command has
no index, so its pads are found by a walk over the copper flashes using the same
containment rule the index answers with, and a test pins that both paths return
the same corners.

On `board-A/project.etchio`:

    C247  centre 31.610, 77.730  frame 31.61,75.82  33.52,77.73  31.61,79.64  29.70,77.73
    C268  centre 34.800, 77.730  frame 32.89,77.73  34.80,75.82  36.71,77.73  34.80,79.64
    DA202  centre 21.520, 41.570  frame 18.55,38.60  24.49,38.60  24.49,44.54  18.55,44.54

These are not the 1.95 × 0.75 mm frames the synthetic `C247` fixture predicts,
and the difference is the board, not the printer: every pad under those pins is
an `ApertureShape::Outline`, and `PadShape` reads only rectangle, obround and
polygon apertures. No pad answers, so the stored `outline` property is used
exactly and turned by the pin line: `C247` and `C268` come out as 2.70 mm squares
on the diagonal, `DA202` as a 5.94 mm upright square across its four pin corners.
The viewer draws the same frames these lines print.

Default tests 885; locale keys 2432. No window timing is claimed: the shell adds
one small layer-visibility vector per part to the existing overlay rebuild, and
the scan the command uses runs once per pin outside the frame loop.

## 0.0.683 — a pad outline answers as the smallest rectangle around its points

`PadShape` now reads `ApertureShape::Outline`, which is what every pad under
`C247`, `C268` and `DA202` actually is: the parser folds a Gerber outline macro
into a ring of points, and a ring states no width, height or angle of its own.
The answer is the minimum-area bounding rectangle of that ring — the convex
hull's edge directions are the only candidates, and the least of them is the pad
— so a diamond reports a square at 45° with its own side rather than the box
around its vertices. The pad lookup moved out of `part_frame` into
`ui::pad_shapes` beside that arithmetic, and the frame module keeps the frame.
A regular polygon is measured the same way on its sampled ring, which also fixes
the five- and six-sided cases the old `diameter × diameter` answer was wrong
for, and a home plate states its rectangle outright. A macro that survives the
parser's fold stays on the stored box: it has several islands or a hole, and no
single rectangle describes it.

On `board-A/project.etchio`:

    C247  centre 31.610, 77.730  frame 31.15,76.78  32.56,78.19  32.07,78.68  30.66,77.27
    C268  centre 34.800, 77.730  frame 33.85,78.19  35.26,76.78  35.75,77.27  34.34,78.68
    DA202  centre 21.520, 41.570  frame 18.48,42.99  22.93,38.53  24.56,40.15  20.10,44.61

`C247` and `C268` are now 1.998 × 0.700 mm bands on the diagonal. Their pads are
0.799 × 0.700 outlines, not the 0.75 mm square the synthetic fixture assumes, so
the band is those pads edge to edge and the predicted 1.95 × 0.75 is 0.05 out on
both numbers. `DA202` is a 6.30 × 2.30 mm rectangle 45° off upright, along its
four 1.5 × 0.35 pads, instead of the 5.94 mm upright square around them.

Default tests 890; locale keys 2432. No window timing is claimed: one convex hull
and one pass over its edges per pad in the existing overlay rebuild, on a ring of
at most a hundred points.

## 0.0.684 — a report is read from the datum, the artwork is not

The owner's panel `project.etchio` carries a space origin at absolute
`(0, 9.999824)` mm, the rail's inner edge. The window and the Parts table on
screen already read coordinates from it, but the command-line reports did not:
for `C138` the CSV wrote `82.0500` and `parts --frames` drew the centroid at
`82.050`, while the table beside them showed `72.050`. The same `+10.000` ran
down every row of the export, because the datum is the rail.

The rule is the operator's: they choose the origin, and every number they read is
measured from it. `Origins::read` now states that shift once, in the model, and
`positions_csv`, the `parts` line, `parts --frames` (its JSON too) and
`centroid_report` all use it, so a CSV row, the table and the crosshair state one
coordinate. The positions CSV gained a first line naming the datum in absolute
millimetres and the unit, because a machine cannot see the window:

    # datum: space origin absolute X 0.0000 Y 9.9998 mm; X_mm and Y_mm are mm from it
    C138,,,Top,10.9200,72.0502,0.0,2,0

Fabrication files are untouched: `gerber_text` and `excellon_text` keep writing
absolute coordinates, and a test renders the same board under two datums and gets
byte-identical Gerber and Excellon. Another test puts a part in the second row of
a 2 × 2 panel with a 10 mm rail under a datum at the rail and reads 86.000, not
76.000: the rail is the datum once, not a second shift.

Default tests 896; locale keys 2432. No timing is claimed: the change is one
integer subtraction per reported point, and the export path itself is unchanged.

## 0.0.685 — a quick part appends a component, not a geometry revision

Pressing Apply in the quick-part dialog froze the window for 3–4 s. The append
itself was innocent, but it went through `DerefMut`, which moves the board
revision — the key of every per-board cache. The next frame therefore threw away
the net answers and extracted connectivity over all 38 063 objects again, while
the parts overlay and the Parts table had never needed anything but
`board.components`.

Measured on `board-A/project.etchio`
with a temporary `Instant` trace under `ETCHARION_APPLY_TRACE`, debug trace build
(the release figure is the prebuilt `target/release/etcharion-app netlist` on
the same file):

| Step | Before | After |
|---|---:|---:|
| `ops::quick_part` | 0.11 ms | 0.07 ms |
| `rebuild`: scene, `BoardGpu::new`, upload, `PickIndex::build` | 0 (not called) | 0 (not called) |
| net cache (`netlist::extract`) | 27 485 ms debug, 2 376 ms release | **0 — key unchanged** |
| net report | 0.0 ms (quick-part pins carry no net) | 0.0 ms |
| DFM run | 0 (not triggered by an append) | 0 |
| waiver key and resolve | 0.1 ms | 0.1 ms |
| aperture rows, checklist text | 0 (dock and report closed) | 0 |
| part overlay | 0.1 ms | 0.0 ms |
| Apply, end to end | ~27 485 ms debug / ~2.4 s release | **0.2 ms** |

The append now goes through `SharedBoard::edit_components`, which touches only
`board.components` and leaves the revision alone; the 3D artwork is copper and
stays valid too. Undo and redo still travel through the board and move the
revision, so a removal cannot leave a cache that describes a pad no longer there.
The structural test asserts the component count and history depth grow while the
revision does not move, and that undo clears the part.

Default tests 897; locale keys 2432. The debug trace is an upper bound: the
release extract it removes is the 2 376 ms measured above on the same project.

## 0.0.686 — a part reference is drawn without a wall of text

`View → Show → Part references` labels every component on a visible side with
its designator, beside the centroid crosshair that `View → Show → Part
centroids` already draws. The switch is `layout.show_part_references`, off by
default and persisted next to the other Show rows: a board of 300 parts covered
in text is noise, while the centroids stay on. `Shift+L` toggles it from the
binding table, beside `L` for the D-codes.

The label follows the same machinery as pin numbers and net names:
`view_labels::part_references` is a pure builder over the viewport box with the
same `MAX_LABELS` cap, the painter skips it below `LABEL_ZOOM` and on a side
whose `show_top_parts` / `show_bottom_parts` is off, and the plate reuses the
pin-number font size and halo. A part with an empty reference contributes
nothing, and a part with no pins labels its placement position, because that is
the model's centroid. Tests cover the builder's side and empty-reference rules,
the cap, and the default plus a layout round trip.

Command: `cargo test --workspace` (debug, default features). No fixture and no
timing: the work is one pass over the components the overlay already walks.
Default tests 901; locale keys 2436.

## 0.0.687 — a part is deleted without touching its pads

The owner could create a part but not remove it: the only way back was undoing
the placement, and `crates/ops/src/edit/replay.rs` removed a component only
while replaying that undo. A selected part now has a real delete command:
`Delete` or `Backspace` removes it, and a right-click on its Parts row offers
`Delete part`.

The command records `ComponentEdit::Removed { index, component }` and shrinks
`board.components` by one. Nothing else moves: the flashes the part was built
from stay on their layer with the same record and points, no aperture or colour
changes, and in the shell the delete goes through
`SharedBoard::edit_components`, so the board revision and every per-board cache
(nets, aperture rows, checklist, waivers) stay where they were. Undo reinserts
the same component at the same index, with its reference, position, pins and
properties, and redo removes it again; a delete of an index past the end is a
no-op rather than a panic, so a row that went stale between drawing and clicking
changes nothing.

The key dispatch lives in `Shell::apply_file_shortcuts`, which needs a window,
so it has no direct test; `shortcuts_tests` already pins `Delete` and
`Backspace` to `Shortcut::Delete`. The component seam, the ops commit, the
undo/redo round trip, the untouched flash and the stale index are tested without
a window through `windows::parts::delete_part`.

Command: `cargo test --workspace` (debug, default features). No fixture and no
timing: the work is one removal from a vector and one history entry.
Default tests 906; locale keys 2438.

## 0.0.689 — the Info panel states the board and its drawing

The owner expected the sizes the `info` command prints to be in the Info
selected panel, and only the CLI had them. The empty summary now ends with a
`Board` row and, when it differs, a `Drawing` row: the first is the outline's
centre-line box, the second is everything drawn with strokes and apertures
counted. The union is no longer folded in `crates/app` — `Board::drawing_bounds`
holds it beside the existing `outline_bounds`, and both `info` and the panel
call the model, so a change to the fold reaches the two readers at once.

A board without an outline shows only its drawing, an empty board shows neither,
and a drawing that prints the same pair of numbers as the outline stays one row.
The values follow the mm / mil switch and use the panel's three decimals in
either unit. On `project.etchio` the rows read `191.800 × 172.000 mm` and
`191.980 × 172.180 mm`, matching `border:` and `bounds:` in `info`.

The model helper is tested with an outline smaller than its drawing, without an
outline and on an empty board; the row builder has a test for the two sizes, the
drawing-only board, the empty board and the mil readout, and `info` keeps its
two lines through the shared helper.

Command: `cargo test --workspace` (debug, default features). No fixture and no
timing: the sizes are one fold over the layers the panel already had.
Default tests 914; locale keys 2440.

## 0.0.690 — a search draws the dock's tab, not every table

The owner typed a designator on the Parts tab and read five sections: Layers,
Apertures, Drill, Parts and Nets, each under its own heading, four of them
empty. The search had been written as one list over everything, which was true
when the dock was one page; once it gained tabs, the fan-out buried the answer.
`panels::sections::sections_for(tab, has_query)` now names the tables a frame
draws, and the answer is one tab with a query and one tab without, so
`data_panel` draws the tab in front and no headings.

Findings keep their own text and their own search, so their table is drawn
exactly as before and no filtering was added to them. A table that the query
empties says `Nothing matches the search` in its own section instead of
borrowing another tab's rows, and the footer's parts case counts components
instead of falling through to the layer count.

The plan is a pure function tested for all six tabs with and without a query;
the tables themselves need a `Shell` and keep the tests they had.

Command: `cargo test --workspace` (debug, default features). No fixture and no
timing: the dock draws one table instead of five and the plan is a match on the
tab. Default tests 916; locale keys 2446.

## 0.0.691 — Ctrl+F searches, and a bare F fits

The owner pressed `Ctrl+F` and the board fitted, sometimes instead of the
search and sometimes beside it. `KeySpec::matches` compared the derived
`Modifiers::command` flag and nothing else: a frame that reported `ctrl`
without it left the plain `F` binding matching and `Ctrl+F` not. The matcher
now reads the platform command key (`ctrl`, or `mac_cmd` on macOS), treats
every modifier the spec does not name as blocking, and keeps Shift free only
for the `+`, `=` and `−` keys. `Ctrl+F` is `Shortcut::Find` — the active
mode's search field, the DFM search or the Selection Filter — not the palette;
`F` alone still fits.

The tests press bare `F` and `Ctrl+F` in both directions, a frame that reports
`ctrl` without `command`, `Shift+L` against `L`, `Ctrl+Shift+Z` against `Undo`,
a held key after Ctrl is released, and Super alone. `capture` records Ctrl
through the same helper, so a re-recorded binding resolves back.

Command: `cargo test --workspace` (debug, default features). No fixture and no
timing: the matcher is a few boolean comparisons and the tests open no window.
Default tests 922; locale keys 2446.

## 0.0.692 — leaving a name cell no longer freezes the dock

The owner reported that after a name cell lost focus the search field stalled
before it took the click, and that the search field and the editable cells were
too small to hit. The commit was light in name only: `commit_part_name`, and its
designator and angle siblings, wrote through `DerefMut`, which moves the board
revision — the key of the scene, the pick index, the aperture rows and both net
caches — so the frame after the commit re-extracted the connectivity. A
temporary probe on a 30 002-object board timed the name write at 9 µs, the
extract that followed at 27.8 s in debug and the pin report at 0.7 ms; the same
write through `SharedBoard::edit_component` takes 2 µs and leaves the net cache
at 0.4 µs and the pin report at 0.1 µs, and the structural test pins the
revision across the edit.

The rows are 24 points tall instead of the theme's 18: `ROW_HEIGHT` is the floor
both for the row and for the control height of the cell, a `TextEdit` takes the
cell's height through `table_rows::text_edit`, and the band's pitch follows at
26. The dock's search row is allocated whole at the row height with the field
filling it, so a click anywhere on the row focuses the field instead of only the
glyphs. The Parts table moved to `panels/parts_table.rs`, which keeps the dock
and the table under 1000 lines each.

Rows were expected to appear only after a click on a cell: they do not. The
table is drawn by the same frame that sets `menus.table_tab` or the query,
`frame_end` asks for a repaint every frame, and no body is drawn inside a
focused widget's scope; with the commit fixed nothing freezes the frame between
the click and the paint.

Command: `cargo test --workspace` (debug, default features). The probe board was
built in the test process and removed before the commit, so no fixture is
needed. Default tests 928; locale keys 2446.

## 0.0.693 — the job cards belong to the stage, not the window's corner

The owner's screenshot showed `Writing 0 s` pinned to the top-right of the
window and covering Info selected. `writing_card` anchored its area at
`RIGHT_TOP` with a fixed offset, so the card followed the window instead of the
board. Both job cards now sit at the bottom centre of the stage:
`layout::card_rect` is pure rect arithmetic — the bottom margin is fixed first,
the card is centred, and a stage narrower than the card plus its margins slides
it to the left margin — while `card_size` reads the area's last measured size,
so egui's invisible sizing frame costs no flicker. The loading card had the same
screen-relative placement and moved with it, and both draw in the background
order, which lies over the canvas and under every panel, window and menu.

Command: `cargo test --workspace` (debug, default features). No fixture and no
timing: the helper is rect arithmetic and the tests open no window. Default
tests 931; locale keys 2446.

## 0.0.694 — the fields centre their line and a selected row is a band

The owner's two notes on the 24-point rows: the value in the search box and in a
`Reference` / `Name` cell hung from the top of the field, and a one-point orange
line sat under the table header where the selected row's highlight should be.
The line was egui's focus ring around the focused field — `TextEdit` strokes the
frame in `visuals.selection.stroke`, one point wide — but a field that fills a
24-point row keeps its 18-point line at the top, so the ring's upper edge was a
bar under the header and the lower half an empty strip. There was no row band at
all: `component_selection` is set from the board too, and the table marked it
nowhere.

`text_edit` now sets `vertical_align`, so the value and the hint are atoms on the
frame's centre line; `row_band` paints the selected row's own box edge to edge
with the soft fill and a one-point accent line, and `banded_edit` gives the
designator and name fields a transparent surface so the band reads as one strip.
A click anywhere on a row selects its part, so the band answers the same click
the board does.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests draw a field and a band in an offscreen `egui::Context` and read the shapes
back, so the centre line, the frame's fill and stroke and the band's height are
numbers, not pictures. Default tests 939; locale keys 2446.

## 0.0.695 — a centroid report belongs to one document and one point

The owner compared `C142` in the Parts table and the Reports → Part centroids
tab with the CSV the dialog's Save wrote and read `13.230, 64.580` beside
`45.75, 2.84` mm. The second pair is `C142` of `board-B/project.etchio`, not
of the open `board-A` job. The report window kept the rows of the board it
was built from when a project was opened or the source and panel documents were
switched, while the Parts table followed the live board; a save could therefore
pair one board's rows with another board's table. The Parts table, the
inspector, `positions`, `positions_csv` and `parts` also printed
`component.position`, the placement origin, while `centroid_report` and
`parts --frames` printed `component.centroid()`, the middle of the pads.

Now `build_report` is the one builder the dialog's Run and Save share, Save
rebuilds a report whose document is not the active one, and an open report is
refreshed by `install_loaded`, `switch_document` and `build_panel`.
`Report::datum` carries the space origin into the CSV as
`# datum: …; document: source|panel`, and every part readout uses the centroid
from the space origin. On `board-A/project.etchio` the four readouts agree:
the dialog table `13.230, 64.580`, the saved CSV `13.230, 64.580`,
`positions` `13.230, 64.580` and `parts` `13.230, 64.580` mm; on
`board-B/project.etchio` all four read `45.750, 2.840` mm.

Command: `cargo test --workspace` (debug, default features). No fixture: the
document test builds a one-part board and its panel instance in the test
process. Default tests 939; locale keys 2446.

## 0.0.697 — the pointer stays where the compositor put it

The owner started the programme and the mouse cursor twitched twice before any
click. The only code that moves the pointer is `Shell::goto`, reached from the
Coords card's two coordinate fields: it sends `ViewportCommand::CursorPosition`
and leaves a `warp_pending` for `settle_warp` to check one frame later. Nothing
in it told a command the owner typed apart from a field reached during startup,
a project load or the first fit, so the window system could be asked to move the
pointer while the board was still arriving.

`Cursor::warp_armed` is now the gate. A button or the wheel arms it, a typed
coordinate arms it because that is the command the warp exists for, and a project
open, a source/panel switch and a new document disarm it. `pointer::should_warp`
holds the whole decision — armed, a pending request, a target on the canvas
rather than over a panel, and at least three frames drawn — while `settle_warp`
also refuses a pointer outside the window, so the startup frames cannot warp even
if a request slips through and the rule is read as a pure function rather than
through a compositor.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests call `should_warp` for the startup sequence, the armed sequence and each
refusal, so no viewport is needed. Default tests 941; locale keys 2446.

## 0.0.700 — Delete deletes and Backspace belongs to text

The delete binding named two keys, so a Backspace typed into a field outside a
text editor could still remove a selected object or part. The row now names
`Delete` alone; the resolver and the reference read the same table, so the menu
hint and the shortcut window say `Delete` and nothing else. Backspace is left to
the text fields, which already suppress every binding while they hold the
keyboard.

Command: `cargo test --workspace` (debug, default features). No fixture: the
binding test presses both keys through the pure resolver. Default tests 941;
locale keys 2446.

## 0.0.701 — the Tools menu stops repeating the stage controls

`Tools → Stages` listed the five preparation stages with a live state and
switched mode when a row was picked, but Board, DFM, Panel, Stencil and CAM
already carry those controls. The submenu, its row builder, the stage icons and
the `stage_state` string that only it read are removed, together with the
`menu-stages` key in both locales. Nothing else used the stage table or the
state string, so the menu opens on Measure and the stage surfaces are unchanged;
`stage-panel`, the one stage key the inspector still reads, stays.

Command: `cargo test --workspace` (debug, default features). No fixture: the
change removes a menu path and leaves the mode tests untouched. Default tests
941; locale keys 2436.

## 0.0.702 — the Tables window was a second copy of the dock

The floating Tables window listed every layer and its apertures with two tabs,
but the data dock already draws both tables, with search, filters and the same
columns. The window module, its open flag and tab index, the CAM and DFM toolbar
buttons, the palette row and the Tools menu row are removed together; the dock's
Layers and Apertures tabs are unchanged, and the `action-tables` key goes with
the window. No surface opened the window for anything the dock does not show, so
nothing was kept behind.

Command: `cargo test --workspace` (debug, default features). No fixture: the
removed window had no test and the dock's table tests stay. Default tests 941;
locale keys 2434.

## 0.0.703 — the Parts window stops offering a sample

`Add 0603 footprint` appended a hard-coded two-pad part to the library, reached
from the Parts window header and from Tools. It duplicated what the footprint
editor already does with a name and a pad set, so the button, the menu row, the
`Tool::AddSample` variant and its handler are removed, together with the
`action-add-sample` key in both locales. `New footprint` and the shared
`add_footprint_item` stay: the editor still writes a part through them.

Command: `cargo test --workspace` (debug, default features). No fixture: the
removed handler had no test and the editor's library test remains. Default tests
941; locale keys 2432.

## 0.0.704 — the empty inspector stops introducing itself

With nothing selected, Info Selected opened with a framed `Nothing selected` card
and a mode-specific hint, then repeated the object count that the footer already
shows. The hero call and the `Objects` row are removed, so the panel opens on the
layer, findings, netlist, parts, board and drawing summary in the same field
table the selected object uses. The three mode hints and the object row go with
the card; `panel-nothing` stays because the canvas and panel mode still use it.
The selected-object summary is untouched.

Command: `cargo test --workspace` (debug, default features). No fixture: the
empty panel is field rows rather than a window, and the inspector has no
screenshot test. Default tests 941; locale keys 2426.

## 0.0.705 — parts take their place in the layer stack

Top and bottom parts used to be two rows pinned above the scrolling layer list,
outside its order and its columns. `stack_rows` now inserts `TopParts` before the
first top-copper layer and `BottomParts` after the last bottom-copper layer, with
the near end as the fallback when a side has no copper. Each row draws the
visibility dot, the `layer-kind-parts` kind and the side name in the same
columns as the copper rows, toggles only `show_top_parts` / `show_bottom_parts`,
and stays out of the drag list, so a part overlay is never reordered or written
as a file layer. The part count follows the object-count column.

Command: `cargo test --workspace` (debug, default features). No fixture: the
stack-order tests build rows from empty typed layers; one covers both copper
edges and both switches off, one the missing-edge fallback. Default tests 943;
locale keys 2428.

## 0.0.706 — the part overlay is culled and cached

`parts_preview` walked all 212 components of `board-A` on every call, and
each walk built a frame and asked the pick index for the pads under every pin:
20.1 ms of debug work per call, which is a dropped frame at a 16.7 ms budget.
The frames now live in `PartFrames`, keyed by `(identity, revision,
components_epoch)`: the revision covers a pad edit, and the epoch is a new
`SharedBoard` counter that moves on a component-only edit, where the revision
stays put by design. A call on an unchanged board builds no frames and culls by
centroid plus the frame radius against the camera's world box, capped at 400.
Fit zoom still emits all 212 frames, high zoom only the 48 that reach the box.

Command: `cargo test -p etcharion-ui working_project -- --ignored --nocapture`
(debug, default features), a unit test that reads the working project at
`board-A/project.etchio`, builds the
pick index once and times `part_frame` + `push_part` per call against
`PartFrames::refresh` + `visible` + `push_part`; 30 runs, median reported. The
`Shell` cannot be built headless (it needs a `wgpu::RenderState`), so the overlay
builder itself is not called: the numbers cover the same frame and line work it
does. Components 212, all with a stored `outline`.

| Call | Frames built | Emitted | Median |
|---|---:|---:|---:|
| before, fit and high zoom | 212 | 212 | 20.1 ms |
| after, fit zoom, warm | 0 | 212 | 0.038 ms |
| after, high zoom, warm | 0 | 48 | 0.012 ms |

A cold cache fills once per edit (212 frames); panning and zooming then only
compare. Default tests 946; locale keys 2428.

## 0.0.707 — the drill dock stops walking the file every frame

The Drill tab builds its rows with `drill_rows`, which walks every object of
every drill layer to count hits and slots per tool, and it asked for them twice
per frame: once for the table and once for the footer. A synthetic file of
100 000 holes across 64 tools cost 33.3 ms per call in debug, so the pair was
66.7 ms of a 16.7 ms frame. `DrillRows` now keeps the rows keyed by the board's
identity and revision, exactly as `ApertureRows` does: an edit rebuilds them and
a redraw costs one key comparison and an `Arc` clone.

Command: `cargo test -p etcharion-ui a_large_drill_file -- --ignored
--nocapture` (debug, default features), a unit test that builds the 100 000-hole
layer and times `drill_rows` and a warm `DrillRows::rows`; 10 runs, median. No
customer fixture: the drill file is synthetic. A debug figure is an upper bound.

| Call | Rows built | Median |
|---|---:|---:|
| before, each call | 64 | 33.327 ms |
| after, warm cache | 0 | below the 0.001 ms timer resolution |

The footer reads the same cached rows, so a frame on the tab walks nothing.
Rows, order, counts, plating and order are unchanged; a fresh board at revision
zero is separated by the identity, and a test covers both. Default tests 947;
locale keys 2428.

## 0.0.708 — the pad stack asks the index once per hole, not every frame

With the pad stack on, `paint_padstack` asked the pick index about every hole in
view and built `ApertureShape::outline()` for every hit, twice — once to rank
the pads by their box and once to draw the winner. Up to 300 holes a frame, and
the answer describes the board, not the camera. `PadOutlines` now keeps the
rings per hole, keyed by board identity and revision plus the visible-layer
flags, because hiding a copper layer changes the answer the query gives. A
synthetic board of 300 holes with a copper pad and a mask opening on each
measured 18.769 ms per cold pass in debug; the warm pass is 0.112 ms, a 168×
reduction, and the cache fills once per edit or visibility change. The cap of
4096 holes bounds the memory a long pan can take.

Command: `cargo test -p etcharion-ui three_hundred_holes -- --ignored
--nocapture` (debug, default features), 10 runs, median. No customer fixture:
the board is synthetic. A debug figure is an upper bound.

| Call | Outlines built | Median |
|---|---:|---:|
| before, every frame | 300 | 18.769 ms |
| after, warm | 0 | 0.112 ms |

The rings, their order and the two-pass paint (rings, then holes) are unchanged;
the shape is still the largest pad box under the hole. Tests cover a warm reuse,
a hidden-layer change and a pad edit. Default tests 949; locale keys 2428.

## 0.0.709 — the DFM counts walk the findings once per report

`Report::count` scans every finding, and the DFM panel, its run button, the data
dock's footer and the top-bar badge asked for two or three severities on every
frame — seven walks, each building a `BTreeSet` of the waived indices when any
waiver existed. `FindingCounts` keeps the three numbers keyed by the shell's
report epoch plus the number of waived findings; a waiver is only appended or
cleared wholesale, so the length moves whenever the set does. A synthetic report
of 5000 findings measured 1.544 ms for twelve calls in debug; the cached answer
is 0.00039 ms and walks nothing.

Command: `cargo test -p etcharion-ui five_thousand_findings -- --ignored
--nocapture` (debug, default features), 10 runs, median. No customer fixture:
the report is synthetic. A debug figure is an upper bound.

| Call | Walks | Median |
|---|---:|---:|
| before, twelve `count` calls | 12 | 1.544 ms |
| after, twelve cached reads | 0 | 0.00039 ms |

The counts are the same numbers the panel, the button, the footer and the badge
printed; a new report, a filter change or a waiver rebuilds them. Tests cover
the reuse, a new epoch and a waiver. Default tests 950; locale keys 2428.

## 0.0.710 — the object editor leaves the inspector

Info Selected ended with a collapsible `Object` block: a D-code dropdown and a
`Negative (clear)` checkbox that rewrote one object through
`set_object_aperture` / `set_object_polarity`. Both edits belong to the aperture
editor, which can rewrite every object that carries a code, so the block and
its local state are removed; the summary rows above it, the polarity row
included, are unchanged. The ops commands stay with their tests because they
remain the public edit API.

Command: `cargo test --workspace` (debug, default features). No fixture: the
block was two widgets in the inspector. Default tests 950; locale keys 2424.


## 0.0.711 — the Info panel measures the board once, not every frame

With nothing selected, Info Selected prints the board's outline size and the size
of everything drawn. `Board::drawing_bounds` asks every object of every layer for
its box, so the panel walked the whole board on every frame — 38 063 objects on
`board-A`, 4.4 ms of release frame time while the owner was panning. That is
board data, not camera data: `BoardSizes` keeps the outline box and the drawing
box keyed by board identity and revision, as the dock rows are, and formats the
two rows per frame from the stored boxes.

Command: `ETCHARION_STAGE_TIMES=1 … view project.etchio --frames 200 --zoom 20
--no-vsync`, release build, median of the once-a-second stage sums. Fixture:
`board-A` (11 layers, 38 063 objects, 212 parts), all layers on, panning at a
fixed 4 points per frame. Machine: Intel Core i5-6200U, 11 GiB, NVIDIA 940M,
Wayland/niri.

| Stage, ms/frame | Before | After |
|---|---:|---:|
| frame start (poll, nets, waivers) | 0.13 | 0.13 |
| inspector (Info Selected) | **4.52** | **0.16** |
| — of which the size walk | 4.40 | 0.00 |
| layer stack | 1.12 | 1.29 |
| data table | 0.80 | 0.86 |
| chrome (top bar, ribbon) | 1.01 | 1.11 |
| coords + status | 0.34 | 0.39 |
| canvas (input, callback, HUD) | 0.24 | 0.26 |
| windows | 0.01 | 0.02 |
| panels, all of the above | 7.77 | 3.94 |
| frame, wall clock | 33.65 | 28.09 |
| frame, wall clock, fit zoom | 49.91 | 34.80 |

At fit zoom the panels dropped from 10.3 to 4.0 ms and the frame from 49.91 to
34.80 ms (20.0 → 28.7 fps in this window, which is presentation-bound at ~26 ms
with the panels collapsed); at the owner's working zoom it is 33.65 → 28.09 ms.
The headless measurement of the same walk is 6.894 ms per frame before and
0.00003 ms cached on a synthetic 38 060-object board in debug. Default tests
952; locale keys 2424.

## 0.0.712 — the view state and the snap mode survive a restart

The switches that lived only in `Shell` were lost on exit: the D-code labels
(`show_labels`), grid snapping, object snapping and the grid step. They now sit
in `Layout` beside the Show-menu rows, with serde defaults so an old
`layout.json` still loads, and the ribbon, shortcuts, palette, Preferences, the
Coords card and the paint pass all read the same fields. Layer visibility is
recorded by layer name in `layout.layer_visibility` on every switch the user
makes and applied when the window opens and when a project is loaded; the DFM
finding isolate and its restore are a view of a finding, not a setting, so they
are not recorded. `--labels` still turns the D-codes on for the run, and the
choice then persists like any other switch.

Command: `target/debug/etcharion-app view tests/legacy/simple/input --frames 3`
with an isolated `XDG_CONFIG_HOME`, plus `cargo test --workspace` (debug). A
fresh config writes today's defaults — labels off, both snaps on at 1.000 mm.
A layout with every switch flipped and `simple.ger` hidden reads them back on
exit, and a screenshot of the window with that map shows an empty canvas while
the same board with an empty map draws it. A file without the new keys falls
back to those defaults. Default tests 956; locale keys 2424.

## 0.0.713 — the View menu is grouped

The View menu listed every switch in one run: the ribbon width and density, the
HUD, 3D view, the part sides, V-Sync, the stackup, the zoom anchor, the input
profile, the Show submenu, compositing, reset layout and workspaces. The rows now
live in one data list, `VIEW_MENU`, drawn under four headers — Chrome,
Annotations, Parts, Camera — with a separator between groups. The flattened
annotations replace the Show submenu and its now-unused `view-show` key; no
action, label, shortcut or initial state changed, and a test compares the listed
actions with the full set.

Command: `cargo test --workspace` (debug, default features). No fixture: the
change is the menu's structure, not a board. Default tests 958; locale keys 2430.

## 0.0.714 — every stage tool names itself

Selecting Select, Pan or Measure left the status line saying only what was
selected, so the tool looked like it had not taken; Measure was the one that
then consumed every canvas click. `stage_hint` now maps the armed `ToolMode` and
the number it has collected to one Fluent key and its arguments, `None` for no
tool, and the status panel draws it unless a richer armed line — a pending
command, Move, Cut, the trace, polygon, text or flash tool, or an origin — is
already speaking. Select names the click and the box, Pan names the drag, and
Measure counts the points it holds; Esc now leaves the Pan and Measure tools,
which is what their lines promise.

The other stage commands already had hints and are unchanged. Net and Via take
an existing selection rather than a stage click, so their `needs-selection`
messages remain; Add line, stencil placement and panel placement do not exist as
armed tools.

Command: `cargo test --workspace` (debug, default features). No fixture: the
change is the status line's text and one keyboard path. Default tests 962;
locale keys 2438.

## 0.0.715 — circle, ellipse and arc at the model and ops layer

The draw tools could place a flash, text, a line and a closed polygon but had no
round primitives. `add_circle`, `add_ellipse` and `add_arc` append one commit
each, sampled through the model's shared ring helpers: `circle_ring` keeps ADR
0004's 64 points, `ellipse_ring` scales that count by the longer axis over the
shorter (clamped to one to four turns' worth), and `arc_geometry::through` takes
the start, the end and a point on the curve, which is the gesture a CAM operator
already uses when tracing artwork. A circle and an ellipse are `Polygon`
objects, because the tool strokes an outline with the aperture width rather than
filling a pad's area; an arc is `ObjectKind::Arc` with an `ArcSpec`, and replay
now restores that hint on redo. The Gerber round trip reopens a drawn contour as
one `Trace` per side — not as a `Polygon` again — and a hinted arc as an `Arc`
resampled by the parser on the same circle; the tests hold every reopened point
within a micrometre of the ring or the circle, and the arc's ends exactly.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build their boards in memory. Default tests 971; locale keys 2438.

## 0.0.716 — circle, ellipse and arc in the draw tools

The Tools menu gains Add circle, Add ellipse and Add arc beside Add flash, Add
text, Draw trace and Add polygon. Each arms one gesture: the circle takes a
centre and a point on the rim, the ellipse a centre and a point on each axis,
and the arc the start, the end and a point on the curve — three points on the
curve is how a CAM operator traces artwork, and the centre follows from them.
A left click collects, the right button places only a complete gesture, Esc
drops the whole gesture, and the status line names the tool, the layer, the
width, the click it waits for, the point count and both ways out. The preview
follows the cursor through the same model samplers the placement uses; the menu
reuses the Aperture, Polygon and Draw icons and adds one width the closed
contours stroke with. The circle and the ellipse land as `Polygon` objects and
the arc as an `Arc` with its hint.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build their boards in memory. Default tests 973; locale keys 2470.

## 0.0.717 — One gesture, one effect

The owner reported that a two-finger pan and a pinch jittered on the touchpad as
if the movement were applied twice. `input::resolve` filled a pan and a zoom in
the same `Reaction`, and the canvas applied both from it: the small scroll and
the small drag a pinch reports beside it moved the board while the pinch scaled
it, so one frame carried two movements. The 3D orbit had the same pair in its own
form, taking the drag and the scroll of a frame as a turn and a scale.

`Reaction` is `None | Pan | Zoom` now, one effect per frame, and the canvas
matches it in one place: a pinch drops the drag and the scroll beside it, a
two-finger scroll or a wheel notch pans once, and a drag pans only when nothing
came with it. The 3D orbit shares `is_pinch` and follows the same order. The
wheel keeps its meaning — the notch pans in both profiles and Control makes it a
zoom, as the pointer table in the help window says. Tests hold the deltas of each
combination and assert the single reaction: drag + scroll + pinch zooms only,
drag + scroll pans only, a drag alone pans, a notch pans in each profile,
Ctrl+wheel zooms in both, and a pinch beside a Control+wheel is not scaled twice.

Command: `cargo test --workspace` (debug, default features). No fixture: the
change is the gesture rule. Default tests 974; locale keys 2470.

## 0.0.718 — the warp waits for the pointer to leave the panels

The owner still saw the pointer twitch when he moved it over the layer list or
the right dock. A build with a temporary `ETCHARION_WARP_TRACE` print named the
path: moving across those panels — hovering, clicking a row, scrolling — asked
for no warp at all, so no hover, focus or scroll handler reaches `Shell::goto`.
The request came from the Coords readout committing a figure, and `goto` sent
`ViewportCommand::CursorPosition` itself, before `settle_warp` and outside its
guard; the guard then only checked the point the request aimed at, never where
the pointer was. A committed coordinate could therefore pull the pointer off a
panel, and the pending request was validated against the board point alone.

The warp is sent from `settle_warp` now: `goto` only leaves the request, and the
shell refuses it unless the pointer is inside the stage rect it computes
(`FrameState::fit_target`), the layer under the pointer is the background rather
than an `Area` (`pointer::is_interface_layer`), the target is on the canvas and
`pointer::should_warp` sees a gesture past the warm-up frames. On Wayland only
the `wlrctl`/`ydotool` helper moves it; elsewhere only the portable command. The
readout stops following the pointer while a field holds the keyboard, so leaving
the card no longer re-applies a stale figure and reads as a command.
`Context::is_pointer_over_egui` cannot make the panel call here: `App::ui` gives
the window to a `CentralPanel`, which leaves the root Ui no rectangle of its own,
and every point then reads as over egui, the board included.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests call `should_warp` for each refusal and the layer order, so no viewport is
needed. Default tests 977; locale keys 2470.

## 0.0.719 — an archive cannot leave its directory or exhaust the disk

The three archive readers — the ODB++ job, the `.etchio` project and the
aperture pack — now go through one policy. Entry names are split on `/` and `\`
and checked component by component; `..`, a root, a drive letter, a colon, NUL
and an empty name are refused with an error that names the entry, and the path
that is written is rebuilt from the accepted components rather than from the
raw string.

The limits are 4 096 entries, 256 MiB per entry, 1 GiB in total and a 200:1
decompression ratio. A real job or project is a few hundred members of a few
megabytes each, so every cap is an order of magnitude above what a real archive
reaches. Symlink, hard-link and special entries are refused. A duplicate name
resolves as last wins: the zip reader already keeps the last central-directory
record of a name, and the tar extractor now overwrites the earlier file for the
same outcome.

Command: `cargo test --workspace` (debug, default features). The tests build the
archives in memory; a duplicate name needs a stored zip assembled by hand
because `ZipWriter` refuses to write one. Default tests 991; locale keys 2470.

## 0.0.720 — a floating window keeps the pointer from the dividers

The two splitter strips asked only whether the pointer was inside their own
rectangle, so a drag that started on a divider kept resizing the panel while the
pointer crossed the Help or Preferences window. The strip now asks the layer
stack: `pointer::splitter_may_drag` allows the splitter's own layer, or — once a
drag holds the pointer — a layer under it, which is the board and the panels the
divider borders. Anything above the strip, a window included, keeps the pointer:
no drag starts over it, and a drag that crosses one is dropped.

The layer check only sees a window as "above" if the window really is above, so
every floating window now sits on the foreground order
(`widgets::window_above_chrome`), over the chrome and the strips. Menus, popups
and tooltips are raised over a window when they open, as before. The accent line
and the `ResizeHorizontal` cursor follow the same decision, so a blocked strip
neither lights up nor changes the cursor.

Command: `cargo test --workspace` (debug, default features). The decision is a
pure function of the layer at the pointer, the splitter's layer and whether a
drag is active, so no viewport is needed; three tests cover the strip alone, a
window over it, and a drag that crosses a window. Default tests 994; locale keys
2470.

## 0.0.721 — every home plate shapes its own right edge

The home plate clamped every cut to `min(width, height) / 2`, so a point on a
wide pad could not reach past half the height even though the template lets it
reach the far edge. The two rounded variants were worse: their quarter arcs
started and ended nowhere near the rectangle, the tip stopped short of the right
edge, and the ring's box was smaller than the aperture it claimed.

The five variants are now one rectangle whose right edge is shaped by `cut`
alone. A point cuts both corners back and meets on the centre line; a notch goes
`cut` deep; a flat truncates the point with a vertical edge of length `cut`; the
rounded forms put an arc of radius `cut / 2` at the deepest point, capped at half
the height so the arc stays inside the body and still reaches the boundary.
`HomePlateVariant::cut_limit` states the range each variant accepts: the width
for the points, the shorter side for the flat, and one nanometre short of the
width for the notches, where the two halves would otherwise meet on the far
edge. The builder clamps to that limit, drops repeated and collinear vertices,
and keeps the ring simple and counter-clockwise.

The editor reads the same limit: the cut field and the drag range stop at it,
the variant switch keeps a value that remains legal and clamps an illegal one
with a visible reason instead of resetting it, and a width or height edit does
the same. Tests cover a zero cut, the middle and the limit for every variant,
the box, the apex or notch coordinate, a simple-polygon check and a quarter turn.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the five plates from their parameters. Default tests 1002; locale
keys 2472.

## 0.0.722 — a selected part keeps the Info layout of an object

The Info Selected panel drew a placed part as a hero card with the designator,
a side chip and a two-column grid, while a region drew plain label/value rows.
`info_rows` now builds both selections as data: `InfoRowKind` names the ten rows
(Type, At, Net, Layer, Side, Reference, Value, Footprint, Rotation, Pins) and
`part_rows` and `region_rows` fill them in that order, so changing the selection
changes only the values. The card, the chip and the grid are gone; the `Pins`
row is a disclosure that opens the pin list in the same row style, with the
selected pin banded and its net editor below.

The region branch of the object panel reads the same list, with the centroid
from the space origin and the net from the object attributes. Tests cover the
part order and values, the region order and values, the shared kinds, and the
dash for a missing point or an empty net.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the facts directly. Default tests 1005; locale keys 2472.

## 0.0.723 — the aperture preview fills a concave shape

The preview filled every ring with `egui::Shape::convex_polygon`, whose convex
hull covers the notch of a home plate and paints the cut as solid. The window
now ear-clips each ring into triangles with its own small triangulator and adds
them as convex fills, so the interior is exactly what the model outlines. The
ring is not changed: the dashed ghost and the solid outline still draw the
model's points in the model's order.

Tests use a notched home plate: the triangles sum to the shoelace area within a
hundredth of a square unit, every triangle centroid falls inside the ring by an
independent even-odd test, and a reversed ring gives the same fill.

Command: `cargo test --workspace` (debug, default features). No fixture: the
test builds the concave ring from its corners. Default tests 1007; locale keys
2472.

## 0.0.724 — a home plate clamps and rounds every cut

The editor held a cut of 1.43 on a 0.85 × 0.95 plate in the Radius variant, so
the ring ended in a wedge with a chord instead of a rounded point; Radius
inverted held 3.38, and its wrap-around arc crossed the body and filled as
shards. The cut now clamps on load, on typing, on a width or height edit and on
a variant switch, always to `HomePlateVariant::cut_limit`, and a localised
reason names the value it moved to. The outer bound is the width for every
variant; the flat stops at the shorter side and the rounded notch at
`min(width, height) - 1`, one nanometre short of the height where its tangent
walls would lie on the top and bottom edges.

The rounded point keeps a body rectangle of `width - cut` and adds a convex cap
of radius `min(cut, height) / 2` against the right boundary, tangent to its two
slanted edges; at `cut = width` the cap is the right half of the body. The
rounded notch cuts the same cap into the edge: the circle sits at the cut depth
and its left half is swept through `-π`, so the ring stays concave without
crossing. A polygon check over all five variants, `cut` at zero, one nanometre,
a quarter, half, `width - 1 nm` and the width, a square and a tall aperture and
rotations of 0° and 90° keeps every ring simple, counter-clockwise and inside
`width × height`.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the plates from their parameters. Default tests 1009; locale keys
2472.

## 0.0.725 — a home plate rounds the corners of its outer edge

The home plate could shape only its cut edge; the two corners opposite the point
or notch stayed square. `ApertureShape::HomePlate` now carries `corner_radius`,
zero in every existing constructor and absent from an older JSON payload (the
reader defaults it to zero), and the geometry rounds those two outer corners
with the `CORNER_STEPS` sampling constant ADR 0004 freezes for a rounded
rectangle, so the ring stays deterministic. `HomePlateVariant::corner_limit`
states the rule: `2 * radius <= width - cut` keeps a corner clear of the cut and
`2 * radius <= height` keeps the two rounded corners from meeting, so the
smaller half wins. A zero radius returns the previous ring byte for byte.

The editor puts `Corner` beside `Cut`, with the legal maximum for the current
width, height and cut; the field clamps on load, on typing, on a size change and
on a variant switch, and a localised reason names the value it moved to. A
sweep over five variants, six cuts, three radii (zero, half, maximum), a square,
a tall and a wide aperture at 0° and 90° keeps every ring simple,
counter-clockwise and inside `width × height`. The Gerber writer already emits a
home plate as its ring outline macro, not from its parameters, so the arcs ride
through the file unchanged; a round trip asserts every point returns within a
micrometre.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the plates from their parameters. Default tests 1018; locale keys
2476.

## 0.0.726 — a home plate rounds every convex vertex

The corner radius stopped after the two corners opposite the cut, so a plate
with a rounded notch still showed square corners beside it. The finished ring
now passes through one general corner-rounding step: every convex vertex is
replaced by an arc of the requested radius tangent to its two edges and sampled
with `CORNER_STEPS`, while a concave vertex stays sharp. A vertex stays sharp
when either edge is shorter than `2 * radius` or its tangent offset would not
fit before the next vertex; an arc that would touch a non-adjacent edge is
skipped, and neighbouring arcs that would meet on an edge are both skipped, so
the ring never deforms or folds. The field limit is now
`min(width, height) / 2` for every variant and the geometry decides per vertex.

The sweep over five variants, six cuts, four radii (zero, one eighth, half and
the maximum), a square, a tall and a wide aperture at 0° and 90° keeps every
ring simple, counter-clockwise and inside `width × height`; Radius inverted at
0.70 × 0.80 with cut 0.22 and radius 0.17 rounds all four rectangle corners.
Zero radius still returns the old ring byte for byte, and the Gerber outline
macro round trip returns every point within a micrometre.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the plates from their parameters. Default tests 1019; locale keys
2476.

## 0.0.727 — a rounded home plate previews without spikes

The editor drew a rounded plate's fill as one `convex_polygon` per ear. epaint
gives every path corner a miter normal whose length is `1 / sin²(θ/2)` before
feathering it; an ear clipped from the rounded notch at 0.75 × 0.65 mm, cut
0.26 mm, corner 0.176 mm, rotation -90° is a sliver with a near-zero angle, so
that normal reached thousands of pixels and sheared the fill into long spikes
outside the dashed `width × height`. The ring was not at fault: the
reproduction asserts every point inside the plate's own box once turned back,
consecutive points distinct, and no edge longer than the plate's diagonal. The
fill is now one `egui::Mesh`, used as it is, while the outline keeps the
stroke's antialiasing. Two arcs whose tangent offsets exactly fill an edge now
both stay sharp, so the ring never repeats a vertex.

The sweep now covers -90° and -45° beside 0° and 90° at every cut and radius,
and the preview tests tessellate the fill to keep every vertex at the ring and
check that no outline edge exceeds the diagonal.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the plate from its parameters. Default tests 1019; locale keys 2476.

## 0.0.728 — a D-pack pad takes a corner radius

The D-pack was the last grid family with square pads: the model had no field
for a radius, so both the preview and the export drew four points per pad. The
shape now carries `corner`, defaulting to zero in every existing payload and
constructor. Each pad's four convex corners become tangent arcs sampled with
`CORNER_STEPS`; `ApertureShape::dpack_corner_limit` keeps
`2 * corner <= min(width, height)`, and a pad with no room keeps its old square
ring rather than being passed a radius it cannot carry. A zero radius returns
the pre-existing ring byte for byte.

The sweep over five pad sizes, three gaps, two grids, three radii (zero, a
quarter and the maximum) and 0°, 90° and -45° keeps every pad simple,
counter-clockwise and inside its own box; a maximal 0.5 mm corner on a
2.0 × 1.0 mm pad puts every sampled point on the 0.5 mm arc around the two pad
corner centres. The Gerber writer already reaches a D-pack through
`outline()`'s rings, so the macro needed no new parameter and returns every
point within a micrometre. The editor adds a `Corner` row to the D-Pack
section, clamped on load, typing and size change by the same half-the-shorter-
side limit, with the existing localised reason.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the packs from their parameters. Default tests 1026; locale keys
2476.

## 0.0.729 — the aperture rail keeps its values out of the scrollbar

The left column of the aperture editor scrolled under a floating bar that egui
paints over the content, so the last characters of a right-aligned value
(`0.20 mm` in the owner's screenshot) sat beneath the handle. The rail now sets
its content width to the available width minus the bar before any row is
drawn: a floating bar costs its width plus the inner margin, while a solid one
already allocates its own space through `ScrollStyle::allocated_width`, so the
same expression holds for both. A width below the bar clamps to zero instead of
going negative, which egui would read as unbounded.

The outer `RAIL` allocation did not change, so the preview column stays where it
was whether or not the bar is visible, and the fixed-width label column keeps
every field row aligned. A kittest puts a right-aligned value in the same
scroll area and asserts that its right edge is at least one bar width inside the
rail; without the reservation the value lands on the bar's left edge and the
test fails.

Command: `cargo test --workspace` (debug, default features). No fixture: the
test lays out the rail itself. Default tests 1028; locale keys 2476.

## 0.0.730 — a parts row is a full layer-stack row

The two part overlays had become stack rows but still drew half a row: a kind
label where the type picker sits, no swatches, and no drag handle. They now use
the same column plan and the same trailing group as a layer row, with the type
cell showing `Parts` and its side, the object column showing the part count, and
two swatches for the overlay's own flash and draw colours. Those colours are
`LayerColors::PARTS`, the neutral mechanical set: a part frame is an assembly
drawing laid over the artwork, not copper, mask or silk, so it should not be
mistaken for any of them. Each side keeps its own copy, and the frame uses
`draw` while the centroid crosshair uses `flash`, so both swatches change
something visible.

Reordering already existed for board layers, by dragging a row's grip; it did
not include the overlays. `stack_order::move_row` now removes and reinserts any
row: a layer becomes one `move_layer` and a parts row writes an anchor — the
number of board layers above it — into `layout.parts_order`. A drag can carry a
layer past an overlay and both stay in the arranged order. The anchor has a serde
default and is clamped on load, the header still counts board layers only, and
the overlays never enter a Gerber or ODB++ job.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the stack and lay out the rows themselves. Default tests 1033;
locale keys 2476.

## 0.0.731 — one bounded reader for every JSON document

Every `serde_json` entry point in a reader now goes through
`etcharion_model::json`. It checks the file size before the read and the
nesting depth before the parse: a document above 1 MiB is refused by its byte
count, and a document with more than 64 `{`/`[` levels outside string literals
is refused without recursing on it. The layout, the four layout-side books, the
aperture library, the built-in and custom DFM profiles, the waiver list, the
automation recipe, the project manifest and side-car, the glyph tables and the
CLI library import all use it; no product code calls `serde_json::from_str` or
`from_slice` directly any more.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the documents in memory. Default tests 1043; locale keys 2476.

## 0.0.732 — a parsed value must still be usable

Semantic checks now run after every parse that a constructor cannot reach. A
DFM profile rejects a negative length naming the key and the value, while zero
stays legal because it means the check is switched off; a waiver rejects a
`NaN` or out-of-range position; the layout rejects an origin outside the
nanometre range instead of letting `as i64` saturate it; a stencil recipe
rejects a non-finite millimetre value; and an aperture library rejects a
negative size in a payload. The documented radius clamps in the rounded
rectangle and home plate rings are unchanged.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the values in memory. Default tests 1056; locale keys 2476.

## 0.0.733 — the shortcut reference reads as a table

The reference was one run of rows: key text then help text, with no column and
no plate, so the eye could not follow either. `shortcuts::reference` now builds
one list of groups from `BINDINGS` in table order, and the window draws each
group under a repeated heading with the action in a fixed left column and its
keys on the right edge. Every key is a small monospace plate with the field fill
and one-point border the chips use, so `Ctrl+P` and `Ctrl+K` read as two
alternatives rather than one run of text. The window keeps its remembered
rectangle, `Esc` close and key suppression while a field has focus.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the table and the overrides in memory. Default tests 1058; locale
keys 2476.

## 0.0.734 — the shortcut reference searches, shows defaults and resets

The reference is now a working surface rather than a printed list. A search row
built by the dock's own `search_row` filters by the localised action name and by
either the current or the default key text. A rebound action shows its table
keys muted beside the current plates, marks its name in the accent colour and
carries a `↺` that removes only its override; a conflict turns both actions'
plates to the warning colour and prints the partner's name under the action, and
`Reset all` clears the map through the same code the Preferences table uses. A
row whose override equals the default is not marked and offers no reset.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the table and the overrides in memory. Default tests 1063; locale
keys 2488.

## 0.0.735 — the icon pack is one archive

The per-icon folder is gone. A pack is now `icons.zip` in the config directory:
`manifest.json` at the root with `name`, `version` and an optional `keys` list,
plus one `icons/<key>.svg` per key. The archive is read through the project's
entry guard (`etcharion_project::Archive`), so a `../` member, a symlink, an
over-long or over-ratio entry is refused with the entry named under the same
4 096-entry, 256 MiB/entry, 1 GiB and 200:1 budgets as 0.0.719, and there is no
second unzip. `resvg` parses each drawing once and rasterises it to a 96 × 96
texture that is cached until the pack changes; a malformed drawing, a missing
member or a key this build does not have leaves the built-in icon in place and
reports the key. The manifest may omit `keys`, in which case the drawings
present are used; members it does not name are ignored. Preferences shows the
pack's name and version and imports or removes it; the replacement is staged,
validated and renamed over the old file, and the cache is rebuilt in the same
frame, so neither replacing nor removing needs a restart.

Command: `cargo test --workspace` (debug, default features). No fixture: the
tests build the archives in memory. Default tests 1068; locale keys 2480.

## 0.0.736 — the shortcut reference is a real two-column table

The list was a centred label and a right-hanging key run, so short and long
actions met no common edge, rows were loose, and the groups were separated by
space rather than a heading. `shortcuts::RowColumns` now computes both edges
from the row width: the action text starts at 10 points in every row, the key
column is 140 points wide and ends 6 points from the right, and the action
column takes what is left. `shortcuts::table_lines` flattens the groups into
drawn lines and puts a header in front of each, so File has one like View and
Tools; the header is a 30-point line in the tertiary colour over a rule. An
action row is 28 points: the name and its conflict note share the left column,
the reset keeps a 20-point slot at its right end, and the current plates sit on
the key column's right edge with a rebound row's table keys muted to their left,
so neither note, default nor reset moves an edge. Search and reset stay above
the single scroll area, and the first drawn frame resets a remembered scroll
offset so the list opens on the File header. `cargo xtask check` passes; a
kittest draws the real English table at 470 points and asserts that `FILE` sits
above `New project` and that `New project` and `Pan tool` start at one x, while
builder tests pin the column edges, the 140-point key width and the first
header.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
build the table and the overrides in memory. Default tests 1071; locale keys
2480.

## 0.0.737 — the command arms before it reads the board

Two commands still acted on whatever was highlighted when they were chosen:
`Quick part` opened its dialog for the selected pad, and `Mirror` flipped it at
once, which could move it off the board. The same shortcut existed in the
ribbon, the Edit and Tools menus, the key table and the palette, because each
entry reached `edit_selected` or `begin_quick_part` directly.

All of them now name a `commands::Command` and pass through `commands::route`,
which returns a waiting command and an empty `Picks` whatever the selection
held. `arm_pending` drops the selection and `multi_selection` before it sets the
command, so the first canvas click collects an object, a second click takes it
back out, and the right button confirms the set. A wrong count or object kind is
refused at the click with its reason: Connect needs two, Cut one trace or region,
Via one pad, and Net at least one object. Net, Via and Cut therefore collect
their object after arming instead of reading a prior selection; `Draw flash`,
`Oversize` and `Align` no longer apply on the dialog's first click, and Move also
drops the selection it would otherwise drag. Nudge and widen stay property-like
keys that adjust the current collection and have no arm of their own.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
build commands, picks and refusals in memory. Default tests 1075; locale keys
2480.

## 0.0.738 — the tool options leave the menu for a strip

The Tools menu carried settings that read as commands: a bare `Width 0.20 mm`
row, a Polygon submenu with a width field and a basic/contour list, and a width
field before the round tools. They are now a tool-options strip under the
ribbon, shown only while a draw or measure tool is armed and gone otherwise.
The strip holds the layer's apertures as a picker with shape glyph and size, a
width field in the current unit with its implied shape and two recent-width
presets, the polygon flow with its segment count, and the arc's three-point
gesture; the tool's name sits on it, while the click hint stays in the status
line. `Layout::strip_band` adds the strip's height to the stage the way the
ribbon's band is added, so `visible_rect_with` and the stage agree and arming a
tool does not resize the canvas. Widths per tool, the chosen aperture per tool,
the polygon flow and the presets round-trip through `layout.json`; a chosen
aperture copies its width and the trace keeps its D-code. The polygon segment
count is a readout of the ring, not a setting: this build has no segment-count
control to persist.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
build apertures, layers and layouts in memory. Default tests 1082; locale keys
2500.

## 0.0.739 — the View menu folds its long groups

The View menu listed all four groups inline, so the popup ran from the ribbon
width down to the input profile. Chrome, Annotations and Camera now open from
one submenu row each, using the `SubMenuButton` path the Origins and Mirror
entries use inside a menu: the list opens to the side and stays open while the
pointer crosses into it. Parts keeps its two switches inline, where both checked
states stay visible and neither switch costs a second click; the top level is
three submenu rows plus those two rows. Every group keeps its rows, order,
marks and shortcuts, and the list tests now check each group's actions and the
top-level row count.

Command: `cargo xtask check` (debug, default features). No fixture: the change
is the menu's shape, not a board. Default tests 1084; locale keys 2500.

## 0.0.740 — every draw tool keeps its own clicks

`8cf1c64` made every edit command arm a waiting `pending` set, and `214031e`
armed the draw tools from the strip's remembered width and aperture. `Add
polygon` did not clear that waiting command, so its right button ran the old
command instead of closing the ring; the draw tools also never left each other
armed, so a previous trace or arc kept the next clicks. The remembered aperture
was trusted on any layer, where a code that layer does not own falls back to an
unnumbered object, and a zero width from `layout.json` made a round trace
invisible. A shared `draw` module now resolves the layer, clamps the width and
drops a foreign D-code before arming, each tool leaves the others, a command
leaves any armed draw tool, and the confirm reaches the draw gesture before a
waiting command. The trace, polygon, arc and Draw to flash tests drive the same
click collection and ops commit; the strip is kept, not reverted.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
build a copper layer, apertures and a layout in memory. Default tests 1089;
locale keys 2500.

## 0.0.741 — Delete marks every kind and the key acts on the selection

The Delete tool armed like Cut and Connect, but a click on a drawn object
marked nothing when another click owner was still armed: `arm_pending` left
Add flash, Add text, Cut and an origin pick behind, and each of them kept the
next click. Arming a command now leaves all four, so the mark lands on a pad, a
trace, an arc, a polygon, a region or the outlines a text was drawn from, on
any visible layer. The accepted kinds are named in the command table instead of
falling through a catch-all, so a later command cannot narrow them by accident.

The right button deletes the collected marks in one `delete_many` commit across
every layer, using the picks as they were marked rather than re-filtering them
through the selection filter, then clears the marks and rebuilds the scene so
the layer bounds follow. The Delete key is no longer an arm: with objects
selected it deletes them at once, with only a part selected it deletes the
part, and objects win when both exist; with nothing selected it does nothing.
A text field that owns the keyboard still keeps Delete and Backspace.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
build a trace, a polygon and an arc across three layers, mark and delete them,
and undo the step. Default tests 1097; locale keys 2500.

## 0.0.742 — a rubber band feeds the waiting command

The owner armed Delete, marked an object with a click and found that a box over
three objects marked nothing. The picks were not lost in `select_area`: the band
never reached it. Since `02d2799` the canvas dropped every gesture whose primary
button was not down at the top of the frame, and egui reports a released button
as no longer down on the very frame it delivers `drag_stopped`, so the release
cleared `drag_select` before `select_drag` could read it; the same guard also
swallowed the move tool's commit. `drop_orphan_drag` now lets the release frame
through and still drops a button that vanished without one.

A box drawn while a command waits now collects into that command instead of the
plain selection: every object it caught whose kind `commands::accepts` allows
joins the same `selection`/`multi_selection` pair the clicks fill, so the status
line counts it and the right button applies the lot in one undo step; a box that
catches nothing leaves the set and the status line alone. Ctrl+drag still adds,
and a box under the plain Select tool still replaces the selection. The tests
cover Delete over two traces and a polygon, Cut taking only the trace, an empty
box, a second box without duplicates, and the plain box.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
build the box's hits and kinds in memory. Default tests 1102; locale keys 2500.

## 0.0.743 — Add flash gets the same strip

The flash tool was the one placement tool with no options strip: it borrowed
the Apertures tab for its D-code, so a setting still lived in a panel and a
new pad could not be made without opening the aperture editor. `StripTool::Flash`
now owns a row of its own. The picker lists the armed layer's apertures with
code, glyph and size and choosing one sets the code the click places; the
same row carries circle/rectangle/obround/polygon chips, one or two size
fields in the current unit and an `Add to layer` button that allocates through
`Layer::alloc_aperture` and selects the new code. The chosen code and the draft
shape and sizes round-trip through `layout.json`. A code the layer no longer
owns — a layer switch, or a remembered code from another board — is dropped in
favour of "new aperture" and the status line says so instead of flashing a
wrong pad. With no flash tool armed the strip is absent and the stage keeps its
height.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
build a layer with two apertures, choose one, allocate past 10, switch layers
and round-trip the layout. Default tests 1108; locale keys 2522.

## 0.0.744 — the tool-options strip is a fixed band

The strip under the ribbon was drawn as a floating box around its row, so a row
wider than the ribbon grew the area to the right: in the owner's screenshot the
ribbon was 695 points and the strip 850, sharing a left edge but not a centre.
`draw_tool_strip` now takes its x and width from `layout::strip_span(screen,
cap, margin)`, a pure function: the width is the cap itself, the x is
`screen.center().x - width / 2`, and a screen narrower than the cap plus two
margins gives the margin back and clamps the strip between them. The row lives
in a horizontal `ScrollArea` with its bar hidden, so it scrolls inside the band
instead of widening it; the frame fills the band, `set_width` and `set_min_width`
agree with it, and the height and the stage's reserved band are the ones they
were. Three tests pin the wide case to the point, the narrow clamp and the cap
width for fractional caps.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
call `strip_span` with a screen, a cap and a margin. Default tests 1111; locale
keys 2522.

## 0.0.745 — the tool-options strip is as wide as its row

The strip was fixed to the ribbon's cap, so the flash row's shape chips, size
fields and `Add to layer` were clipped at 695 points and the hidden scrollbar
was the only way to reach them. `tool_strip::needed_width` now estimates the
row a tool draws — its name, the aperture picker, each shape chip, the size
fields, the buttons and the standard gaps — and `draw_tool_strip` takes
`needed_width(tool).max(layout.strip_min_w).min(screen.width() - 2 * margin)`
before `strip_span` centres it. The row is therefore not scrolled when it fits,
and the hidden bar remains only when the screen is narrower than the content.
Measured estimates: measure 94 (clamped to the 360 minimum), trace and circle
613, ellipse 620, arc 713, polygon 827, flash 910 points. The height, the band
and the contents are unchanged.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
build each tool's width from its item helpers and pass the result to
`strip_span` with a wide and a narrow screen. Default tests 1114; locale keys
2522.

## 0.0.746 — the tool-options strip is measured, not estimated

`needed_width` approximates localised labels by character count, so the flash
row could still scroll at a DPI where the estimate came up short. `draw_tool_strip`
now draws the row as before, reads the scroll content's own `min_rect` width
before the band pads it out, adds the frame's `STRIP_PADDING`, and stores the
result with the tool in `ShellUi::strip_measured_w`. The next frame feeds that
measurement, the last applied width and the tool to `layout::next_strip_width`:
a new tool starts at `max(strip_min_w, needed_width(tool))`, a wider measurement
wins at once, a drop shrinks by at most `STRIP_SHRINK_STEP` (2 points) a frame,
and the result is clamped to the screen less both margins. `strip_span` still
centres it, and a screen narrower than the content keeps the hidden bar. Five
tests pin the first frame, growth, the damped drop, the clamp and the tool
change.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
call `next_strip_width` with a previous tool and width, a measurement, a floor
and a screen. Default tests 1118; locale keys 2522.

## 0.0.747 — the camera HUD sits on the stage, not the window

The HUD was placed at `rect.center().x - 165` and `rect.top() + 118` in screen
space, so it was drawn at a fixed spot near the top of the canvas: once a tool
armed the options strip, the strip's band covered it. `paint_hud` now takes the
stage — `ShellFrame::fit_target`, the rectangle `Layout::visible_rect_with`
returns — and asks `layout::hud_rect` for the box. That helper anchors a HUD of
`HUD_SIZE` (330 x 76) at the stage's top-left plus `CHROME_GAP`, shrinks each
dimension to the stage less both margins, and clamps the position so the whole
box stays visible; the ribbon and the strip are already excluded from the stage,
so no band height is counted twice. Three tests pin the normal corner, a stage
narrower than the HUD and a stage shorter than it.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
call `hud_rect` with a stage, a size and the standard margin. Default tests
1121; locale keys 2522.

## 0.0.748 — the camera HUD reports the frame time

The HUD carried the camera, the origin, the grid and the viewport but not the
number the owner reads first when a view feels slow. `paint_hud` now draws a
fourth line, `frame 12.4 ms (81 fps)`, from `FrameState::frame_median`: the
median of the last 60 entries of the existing `frame_times` deque, taken from a
fixed buffer so the sort allocates nothing and leaves the deque in the order the
exit summary prints from, with an even count averaging its two middle samples
and fps as `1000 / median`. Fewer than three samples — at startup and after a
load clears the deque — print `frame —`. The line is recomputed as the HUD
paints, once per frame, and asks for no repaint of its own. `layout::HUD_SIZE`
grows by one 12-point line to 330 by 88, the three `hud_rect` tests read the
constant, and a fourth pins the growth.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
call `median_duration` with an odd unsorted list, an even list and lists shorter
than three, then compare two `hud_rect` heights. Default tests 1125; locale keys
2522.

## 0.0.749 — the tool-options strip follows its row in one frame

`next_strip_width` capped a shrink at `STRIP_SHRINK_STEP` (2 points) a frame, so
the owner saw the strip animate its width: the flash row (910 points) took about
40 frames to reach the polygon row (827) and hundreds to reach the measure row
(360). The step is gone. A measurement that differs from the drawn width by more
than `STRIP_HYSTERESIS` (2 points) is applied whole in either direction, and a
smaller difference keeps the drawn width so a relayout that moves the row by a
fraction of a point cannot flicker the band. A tool change still starts from
`max(strip_min_w, needed_width(tool))` with no transition, and the result stays
clamped to one point and to the screen less both margins. Neither the strip's
area nor its frame uses `ctx.animate_*` or `animate_bool`, and the strip asks for
no repaint of its own: the applied width converges in the frame that measures it.
Five tests pin the one-step shrink, the one-step growth, the ignored one-point
difference, the tool change and the clamp.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
call `next_strip_width` with a previous tool and width, a measurement, a floor
and a screen. Default tests 1127; locale keys 2522.

## 0.0.750 — Preferences becomes six topics, laid out like Help

The window was one column of unrelated groups: language and theme above layer
colour sets, performance above icons, recent files wedged between them. It is
now a topic list on the left and a page on the right, through
`windows/topic_window.rs`: Help and Preferences share the 170-point list, the
11.5-point topic button with its selected treatment, the 8.5-point muted group
label and the self-scrolling pane, so the two windows have one geometry and one
padding. Help keeps its topics, groups and page content unchanged.

`PrefTopic` holds six themes a person would look for: Appearance (language,
theme, interface scale, layer colours, icon pack), Interface (toolbar placement,
density, HUD, D-code labels), Editing (pointer profile, zoom anchor, selection
frame, shortcuts), Tools (the ribbon), Files (recent count, project folder) and
Performance (V-Sync, panel cache). A setting that fits two topics is put where
it is looked for: the selection frame is under Editing because it is the stroke
an edit draws, and the shortcut table beside the pointer profile because both
answer how an edit is driven. The chosen page is saved by index in
`layout.preferences_topic`, so a topic may be appended but never reordered; an
index from a newer build clamps to the last page.

Each setting stays one 24-point row with a fixed 148-point label column and the
control column after it, grouped only by spacing and a small sub-heading where a
page is long. The search under the title filters the topic list by a topic name
or any label in its table, case-insensitively, and highlights the matching rows
inside the page, so `v-sync`, `ribbon` or `файлы` finds its setting without
knowing the list. The window stays resizable and keeps its rectangle in
`layout.windows`; the layout reset stays in the footer.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
walk the topic table for duplicate and orphan keys, compare the flattened set
against the list the old window drew, check that every page still draws its own
keys, pin the saved topic order, query the search by topic name and by label in
both languages, and reload a layout whose topic index is out of range. Default
tests 1139; locale keys 2534.

## 0.0.751 — Preferences opens at a fixed size

The new topic window was still sized by its content: the two columns filled
`ui.available_height()`, so the first frame measured the screen, the window grew
to almost full height, and switching a topic or typing in the search re-laid it
out, which read as an animation. The window now sets its own outer size with
`default_size([620, 520])`, `min_size([520, 360])` and `resizable(true)`, and a
remembered rectangle still wins. `preferences_window_size` is the pure rule:
the saved width and height, never below the minimum and never past the screen,
or the default when no rectangle is saved. The selected topic and the search are
not inputs, so they cannot change the size.

Inside, the topic list and the settings pane each scroll in a fixed viewport
height computed from that outer size (`preferences_pane_height`), not from the
window's available height. The page keeps its 24-point rows top-aligned and
scrolls when the topic changes or a search highlights rows, so the frame never
stretches or shrinks. Help uses the same column helpers with no fixed height and
keeps the size it had; only Preferences gained the explicit size.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
pin the default size, a remembered size kept and clamped to the screen in both
directions including a screen smaller than the minimum, and a topic switch plus
a search change that leave both the size and the pane height alone. Default
tests 1142; locale keys 2534.

## 0.0.752 — a remembered Preferences rect is clamped and centred

The first fixed-size build still trusted the rectangle saved by the old
content-sized window: it restored almost a full screen of height at the left
edge, and the default size only applied to a fresh profile. A remembered
rectangle is now kept only when both sides already lie inside the minimum and
the new maximum of 900 by 720 and the screen; if either side has to be clamped,
the size is clamped and the window is centred, because the saved top-left
belonged to a frame of another size. With nothing remembered the default 620 by
520 is centred as well. The pane viewport is computed from the produced
rectangle, so the first frame with a clamped rect already has the right height,
and the rectangle written back after that frame is the clamped one, so the next
run opens at the same size and centre.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
pass a 1900 by 990 rect at the origin and read 900 by 720 centred, keep a rect
inside the bounds with its saved corner, centre the default when nothing is
remembered, clamp below the minimum and on a smaller screen, and check the pane
height against the produced size. Default tests 1145; locale keys 2534.

## 0.0.753 — Preferences and Help share one window metric

Side by side, the two windows still differed: Preferences had a flat topic list,
a wider search field, no captions, no divider under the page title and no group
sub-headings, and its default 620 by 520 made the columns read differently.
`windows/topic_window.rs` now owns everything that must not drift: the 860 by
520 default, the 520 by 360 minimum and 900 by 720 maximum, the remembered-rect
rule (a size within 8 points of the default becomes the default and is centred;
a clamped one is centred; an inside one keeps its corner), the shared pane
height, the 170-point list, the search field, the page heading with its divider,
the group caption, the sub-heading and the grouped row list. Help and
Preferences both call those, so the left columns have the same captions and
selection, the search rows are the same height and width, and the panes start
and end at the same y for the same outer size.

The Preferences topics keep their saved index and gained Help's captions: Look
for Appearance, Behaviour for Interface and Editing, System for Tools, Files and
Performance, which keeps the stored order intact. A remembered Preferences rect
from the old build still opens at its own size; a near-default rect snaps to the
default so the two windows line up.

While checking the other floating windows: `Reports` (760 by 520 default),
`Shortcuts` (470 by 540) and `Datum` (no default size) size themselves to their
contents, and `Quick part` (392 wide, auto height) changes height between its
form and its warning; `Reports` and `Shortcuts` can jump when a tab or a search
changes the rows. `Aperture editor` is fixed at 956 by a screen-clamped height.
They are noted as a follow-up in `docs/ui-backlog.md`, not redesigned here.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
pin the shared 860 by 520 default, the near-default snap and centring, the
clamped cases, the pane height from the produced size, the topic order and
every topic caption in both languages. Default tests 1146; locale keys 2536.

## 0.0.754 — the topic windows force their rect on open

The rect rule was right but the window still opened at 1037 points tall,
because egui restores a window rectangle from its own memory by `Id` and
`default_rect` only applies when no stored state exists; the old content-sized
frame had been written back into `layout.json` by our own save. Preferences and
Help now compute their opening rect, and on the frame `open` goes from false to
true they call `.fixed_pos(rect.min)` and `.fixed_size(rect.size())`, then drop
the forcing so the next frame is resizable and movable as before. The size
given to `fixed_size` is the shared `topic_window_rect` result, so it is clamped
to `520 × 360` … `900 × 720` and the screen and snaps a near-default size to
`860 × 520`; a bad rectangle from egui's memory therefore cannot return.

`RectForce` keeps the one-frame transition, and the layout still writes the
rectangle the window ended the frame at — the clamped one. Preferences opens at
`preferences_open_rect`, a named entry point over the shared rule; Help uses the
same rule and the same force.

Command: `cargo xtask check` (debug, default features). No fixture: the tests
pin the forced-open rect from a 1900 by 990 save, the near-default snap, the
clamped minimum and the small-screen case, and step `RectForce` through open,
second frame, closed and reopen. Default tests 1147; locale keys 2536.

## 0.0.755 — the topic windows converge to their target rect

Forcing the rect only on the opening frame was not enough: egui restores the
window rectangle from its own memory by `Id` on every later frame, so the tall
frame came back and the layout wrote it down again. `RectForce` now compares the
rect egui reported after `show` with the target and keeps forcing while either
side differs by more than two points; the forced frame overwrites egui's state,
and once the outer size matches, the force stops so a user resize is not fought.
The reported rect excludes the title bar, so a forced frame teaches that chrome
height and every comparison and the saved rectangle add it back; the layout now
stores the outer rect, not the title-less one.

The content is bounded too: before the columns both windows set `min_height` and
`max_height` to `topic_content_height`, the scrolling viewport plus its fixed
rows, so `auto_shrink([false, false])` fills a box the window cannot outgrow.
The header of the window is reserved separately, making the content strictly
smaller than the target. Help uses the same force and the same bound.

A kittest probe starts with a 900-point tall default as if egui's memory held
it, runs three frames through the shared rule, and asserts the outer height is
520 within two points; before the convergence it stayed tall. The pure tests
also step the force through a stuck tall rect, a converged frame, a user resize
and a reopen.

Command: `cargo xtask check` (debug, default features). No fixture. Default
tests 1148; locale keys 2536.

## 0.0.756 — the topic windows save their target rect

`layout.json` held `windows.preferences = [427, 202, 931.19, 759]` while the
window was meant to be 860 by 520. The rect egui reports after `show` is not the
outer window: it carries frame and title chrome, so writing it back made the
saved size drift away from the clamped target. Preferences and Help now write
the clamped target from `preferences_open_rect` / `topic_window_rect` through
`saved_rect`, and the reported rect is used only by the convergence check. When
the target has settled and the reported outer size then differs by more than two
points, that is a user resize, so the canonicalised new size is saved instead;
a resize still survives a restart without ever storing egui's chrome.

Command: `cargo xtask check` (debug, default features). No fixture: the test
takes an oversized forced-open rect, saves it, and asserts the stored value is
the clamped target within one point. Default tests 1149; locale keys 2536.

## 0.0.757 — the pointer warp arms on a real press only

The startup jump came back through `note_pointer_gesture`: it armed on
`PointerState::any_down`, which is already true when the button that launched
the programme is still held while the window maps, and it armed on the first
frames that belong to the compositor. A temporary env-gated trace of every
request showed no `goto` in a clean run, so the pending request was a coordinate
commit; once such a frame appeared, the launcher's held button had already armed
the warp.

`pointer::arms_warp` now counts only a `PointerButton` press event or a wheel
notch, and only after the three warm-up frames; `note_pointer_gesture` reads it
and no longer reads `any_down`. A coordinate field that really changes arms the
warp explicitly, and `goto` only leaves a pending request when the warp is
armed, so a startup or load-time coordinate change cannot send one. The trace
was removed after the run.

Command: `cargo xtask check` (debug, default features). No fixture: the new test
holds a press from before the warm-up and past it, and the existing `should_warp`
cases still gate the send. Default tests 1150; locale keys 2536.

## 0.0.759 — a fit lands in the stage, not on the canvas centre

The camera draws around the canvas centre, but `fit` took its scale from the
stage and left the centre at the bounds centre, so the board was centred in the
canvas and the difference to the stage — the top bar, a wider left panel — was
enough to slide a corner under the chrome: `F` looked like it fitted the window
rather than the free area. Fit now keeps the stage's scale and shifts the centre
by the canvas-to-stage offset in world millimetres, with the y axis flipped the
way `screen_to_world` reads it, so the fitted box sits in the free area up to
the fit's own 8 per cent margin. `fit_window` passes the window rectangle as
both canvas and target, which is the plain fit it always was. The grid, the
markers and the wgpu board share that camera, so they follow unchanged.

Command: `cargo xtask check` (debug, default features). No fixture: the pure
`camera_after_fit` maps a 100 by 50 mm board into a stage inset 60 points on the
left and 100 on the top, asserts every corner is inside the stage with equal
left and right gaps, and shows that the unshifted camera would put the top-left
corner under the top bar; a second test pins target == canvas to `Camera::fit`
exactly. Default tests 1152; locale keys 2536.

## 0.0.760 — a hostile coordinate saturates, a hostile count is refused

The panic sweep read every slice and every `as` cast in the six reader crates
for a value the file supplies. Slicing itself held: the remaining `&x[a..b]`
all come from a `position` that was just found, or from a length that was just
checked. Arithmetic did not. A Gerber arc centre added two coordinates at
`i64::MAX`; an incremental step, an `%OF` offset, a block replay and a
step-and-repeat shift did the same at the other end. An Excellon route added a
centre to an offset, and an `i64::MIN` point subtracted from an `i64::MAX` one
inside the shared arc sampler, which IPC-2581 and ODB++ reach as well.
`BBox::width`/`height` subtracted `i64::MIN` from `i64::MAX` while ODB++ was
measuring a pad. All of those now saturate: the geometry is unusable, the file
is still read, and no debug build aborts.

The counts were worse because they become allocations. A macro `$1` of `1e44`
went through `as usize`, saturated, and `Vec::with_capacity` aborted with
"capacity overflow"; a polygon macro looped toward four billion points. Gerber
macros now cap a polygon at 4 096 vertices and an expression at 32 levels and
256 nodes, a `P` aperture at 4 096 vertices, and a step-and-repeat at 1 000 an
axis and 10 000 copies; going over is `GerberError::Limit` naming the count and
the cap. An Excellon `;FILE_FORMAT=1:99` reached `10i128.pow(99)` and a width
field added to `u32::MAX`; each side is now at most nine digits and
`ExcellonError::Format` names the field, while an over-wide coordinate is
dropped on `checked_mul`. An ODB++ symbol index at `u32::MAX` wrapped its
D-code, and a polygon symbol could ask for four billion sides; both are now
bounded, the pad counted as skipped or the symbol as unknown.

Command: `cargo xtask check` (debug, default features). Fixtures are unit tests
that fail before the change: a Gerber arc and step at `i64::MAX`, an offset at
the limit, an absurd repeat and polygon, a 1e44 macro vertex count and a
thousand-deep macro expression; an Excellon `1:99` format, a 39-digit
coordinate and a routed arc at the limits; an ODB++ pad at symbol `u32::MAX`, an
arc at the limits and a `1e30` polygon; an IPC-2581 arc at the limits; and a
model box spanning the whole `i64` range. Default tests 1165; locale keys 2536.

## 0.0.761 — every reader is handed the file designed to break it

The adversarial fixtures now sit with the reader that owns them. Gerber gets an
empty file (`GerberError::Empty`), a header that never closes (read leniently,
as this parser documents), a flash at `i64::MIN` (kept, the point is
representable) and an inch file whose point is 25.4 times the millimetre one.
Excellon gets an empty file, a header cut before its `%` terminator, a body of
coordinates with no unit declaration (`ExcellonError::NoUnits`) and a hit at
`i64::MIN`. ODB++ gets a symbol with a negative side: `symbols::dimension`
refuses a non-finite or negative dimension, so `r-100`, `rect-100x200` and a
negative `xr` radius are unknown symbols and their pads are counted, not drawn
with a negative diameter. The project archive gets an empty file, a valid
archive cut in half and a manifest nested a thousand deep; the first two are
`ProjectError::Archive`, the last is `ProjectError::Manifest` from the depth pass
in `model::json`, which is also pinned at a thousand levels on its own. A zip
with an absolute entry was already refused and remains covered.

Two of these are deliberately `Ok`: Gerber and Excellon are lenient by contract
and skip a truncated command rather than fail the file, so the test asserts the
`Result` and the surviving geometry instead of an error. Everything that has a
reason to refuse asserts `Err`, and nothing panics.

Command: `cargo xtask check` (debug, default features). Fixtures: the seven new
tests above. Default tests 1172; locale keys 2536.

## 0.0.762 — every reader the gate does not fuzz now has a target

The `gerber` and `excellon` targets were the only ones. `ipc2581` calls
`etcharion_ipc2581::parse` on the lossy UTF-8 text directly. `odbpp` and
`project` take a path, so their targets write the input to one scratch file in
the system temporary directory per process and remove it afterwards: the name
carries the process id, so parallel workers do not share it, and the ODB++
reader's own extraction directory already does the same. All five have the same
property, "untrusted bytes produce a `Result`, never a panic, an abort or a
hang". Each new target was built with `cargo +nightly fuzz build` and run
against its committed seed for 100 runs; the ODB++ target does a thousand runs
in about a second once the corpus is warm.

The crate stays outside the workspace and `cargo xtask check` does not build it:
there is no fuzz step in `xtask` to extend, so the wiring stays in the existing
`fuzz` CI job. That job prepares the three working corpus directories and adds
one 50 000-run step per target, next to the two it already had. The seeds are a
minimal IPC-2581 document, a minimal ODB++ job zip and a minimal project
archive, each small enough to commit.

Command: `cargo xtask check` (debug, default features), plus
`cargo +nightly fuzz build` and one seed run per new target. No fixture in the
default suite changes: the fuzz crate is not a workspace member. Default tests
1172; locale keys 2536.

## 0.0.763 — every limit is written down, with the path that enforces it

`docs/formats/limits.md` lists the declared maximum per format, the error above
it and the function or constant that decides: the 1 MiB and 64-level JSON caps,
Gerber's 4 096 polygon and macro vertices, 32 expression levels, 256 nodes and
1 000 × 1 000 with 10 000 total repeat copies, Excellon's nine-digit
`;FILE_FORMAT=` field and 1 024 repeat hits, ODB++'s 4 096 entries, 256 MiB an
entry, 1 GiB in total, 200:1 ratio and bounded symbol index and sides, the
project archive's same caps plus its manifest, version and missing-member
outcomes, and IPC-2581's stated absence of a count cap with the reason. Each of
the five format documents links to it.

Writing it down found one clamp that was not an error: an Excellon `R#` above
1 024 was quietly cut to 1 024. `repeat_line` now returns
`ExcellonError::Limit` with the stated count and `MAX_REPEAT_HITS`, and
`a_repeat_above_the_limit_is_an_error_not_a_clamp` fails on the old behaviour.
The rest of the page describes code that was already there; no reader was
loosened, and the document says where a lenient reader skips a construct instead
of refusing the file, so the two cases cannot be confused.

Command: `cargo xtask check` (debug, default features). Fixture: the repeat test
above. Default tests 1173; locale keys 2536.

## 0.0.764 — the Parts search formats its spellings once, not once per frame

With a non-empty search box, `part_matches` formatted `reference value
footprint` and lowercased it for every component on every frame. A synthetic
10 000-part board measured 4.503 ms per frame in a debug build for the walk.
`PartSearch` now keeps the lowercased spellings and the matching row list keyed
by board identity, revision, component epoch and the lowercased needle; a
redraw with the same board and search is an `Arc` clone. The cold build is 5.196
ms once per board and needle, and a warm redraw measures 0.00007 ms. Rows,
order and the three searched names are unchanged; tests cover the reuse, a
component edit and an undo, which moves the revision but not the component
epoch.

Command: `cargo test -p etcharion-ui a_large_parts_table_measures_its_search --
--ignored --nocapture` (debug, 10 runs, median) and `cargo xtask check`. Default
tests 1182; locale keys 2536.

## 0.0.765 — the Parts window builds its visible band, not every row

The Parts window formatted `reference  value` for every component and laid out
every row in one `ScrollArea` on every frame it was open. A synthetic 10 000-part
list measured 1.244 ms of label formatting per frame and 10 000 laid-out rows.
`panels::list_band` applies the dock's `visible_rows` rule to the window's own
pitch, so the body builds 29 rows at a 524-point height with two spacers keeping
the scroll extent. Labels for those 29 rows measure 0.00349 ms per frame.
Labels, order and selection are unchanged; a kittest holds the band at a
524-point viewport.

Command: `cargo test -p etcharion-ui a_large_parts_list_measures_its_labels --
--ignored --nocapture` (debug, 10 runs, median), `a_long_parts_list_builds_only_
the_rows_its_viewport_shows`, and `cargo xtask check`. Default tests 1184;
locale keys 2536.

## 0.0.766 — board labels borrow their text instead of copying it

`pin_labels` and `part_references` returned owned `String` texts, so a frame at
label zoom with both caps full cloned up to 800 pin numbers, net names and part
references. A synthetic board filling both caps measured 0.356 ms per frame for
the two walks. `PinLabel` and `PartLabel` now carry `&str` borrowed from the
board, and the same walks measure 0.070 ms with no clone. Positions, the cap,
the pin/net split and the draw order are unchanged; a test pins each label's
pointer to the board's own string.

Command: `cargo test -p etcharion-ui a_full_label_cap_measures_its_clones --
--ignored --nocapture` (debug, 10 runs, median) and `cargo xtask check`. Default
tests 1186; locale keys 2536.

## 0.0.767 — the aperture row build looks its codes up in a map

`ApertureRows::rows` scanned the layer row's whole aperture list for every code
in the layer, so a layer with many D-codes paid a quadratic lookup each time the
rows were rebuilt. One layer with 4 000 codes, each used once, measured 76.933
ms per cold build in debug. `LayerRow::apertures` now keeps the
`BTreeMap<u32, usize>` that `for_layer` already counted, and the build queries
it: 15.481 ms cold. The rest is the 4 000 localized shape names, once per board
edit. Rows, labels, use counts, layer counts and order are unchanged; the
existing aperture-row test still pins the counts and the language key.

Command: `cargo test -p etcharion-ui
a_wide_aperture_layer_measures_its_code_lookups -- --ignored --nocapture`
(debug, 10 runs, median) and `cargo xtask check`. Default tests 1187; locale
keys 2536.

## 0.0.768 — the Stencil override list is built per board, and only when open

The Stencil panel collected `(layer index, code, cloned layer name)` for every
copper aperture on every frame, even while the header was collapsed: two copper
layers with 4 000 codes each measured 1.752 ms and 8 000 name clones per frame.
`StencilApertures` keeps the rows keyed by board identity and revision and is
asked only inside `CollapsingHeader::show`, so a collapsed header builds
nothing beyond a scan of the copper layers for emptiness. A warm redraw measures
0.00005 ms and builds zero rows; the cold build is 1.492 ms once per board edit.
Rows, layer names, order and the override keys are unchanged; a test covers the
reuse and a removed code.

Command: `cargo test -p etcharion-ui
a_wide_stencil_board_measures_its_override_list -- --ignored --nocapture`
(debug, 10 runs, median) and `cargo xtask check`. Default tests 1188; locale
keys 2536.

## 0.0.769 — visible layer flags are cheap enough to leave uncached

The board pass, the pad stack and the label paths each call
`layer_row::visible_flags`, which builds a fresh `Vec<bool>` of every layer, so a
frame makes three small allocations. On the working project's 11 layers the
three calls measure 0.00248 ms per frame in debug, 0.015% of the 16.7 ms budget
at 60 fps. Measured and refused: a vector kept in the frame state would need
invalidation on every row visibility write, mode switch and board load, and the
finding's cost is below that bookkeeping. The measurement stays as an ignored
test so a larger layer stack can be re-timed.

Command: `cargo test -p etcharion-ui
eleven_visible_flags_measure_their_three_calls -- --ignored --nocapture`
(debug, 10 runs, median) and `cargo xtask check`. Default tests 1189; locale
keys 2536.

## 0.0.770 — Reports, Shortcuts, Datum and Quick part open at one size

The four windows still let egui size them to their contents, so a report tab with
more rows, a shortcut search that listed different rows, the datum's picked
point or the Quick part warning each left the frame taller than the one before.
`windows/stable_window.rs` now holds the rule Help and Preferences already used,
as a reusable `WindowSize`: a default, a minimum, a maximum, a remembered
rectangle that is clamped to the bounds and the screen and snapped to the
default within eight points, and the `RectForce` convergence that keeps forcing
on the frame a window opens until the reported rect matches the target. The
reported rect is used only for that comparison; the layout saves the clamped
target, so egui's title-bar chrome never enters `windows.*`.

The sizes come from today's contents: Reports 760 × 520 (600 × 380 … 1100 × 780)
for the tab strip, scope row and table; Shortcuts 470 × 540 (380 × 340 … 760 ×
820) for the search row and two columns; Datum 400 × 320 (340 × 260 … 560 × 480)
for the pick row, hint and two fields; Quick part 392 × 260 (360 × 220 … 520 ×
420) for the pin count, three form rows and the footer, with the warning drawn in
the same window and frame. Each body is bounded to the target, and the datum's
picked point keeps its row when nothing is picked, so no state change asks for
more room.

Command: `cargo xtask check` (debug, default features). No fixture: a kittest
probe starts from a 900-point frame and reaches 540 within two points in three
frames, a longer page and the form/warning switch keep the same reported rect,
and a table asserts each window's default, minimum and maximum against the code.
Default tests 1188; locale keys 2536.

## 0.0.771 — The ribbon is one arrangement for every mode

The stored order and hidden set lived in `layout.json`, but only the CAM row
read them: DFM, Stencil and Panel drew fixed lists, so Preferences -> Tools
looked like a CAM setting and changed nothing in the other three. `ribbon.rs`
now holds one `RibbonAction` list spanning the union of the modes' commands,
with a stable key, label, icon, shortcut, group and tool channel, and
`actions_for(layout, mode)` is the single function every row calls: it applies
the stored order, drops the hidden entries and skips a command the mode cannot
run without touching either stored list. The old CAM names keep their meaning
and the newer entries are appended, so the value was already global and needs
no migration. Panel mode draws the shared row too, a right-click on any ribbon
offers Customise ribbon… (Preferences -> Tools) and Reset, and Preferences
lists the union of every mode. Tests pin a shared order and hidden set across
all four modes, a skipped command that stays in the arrangement, a hidden entry
through a mode switch and a JSON restart, and the Preferences list against the
union.

Command: `cargo xtask check` (debug, default features). No fixture. Default
tests 1194; locale keys 2538.

## 0.0.772 — The stackup window stops moving the board revision

Opening Stackup made the interface unusable: the frame never finished and the
close box could not be reached. The row grid wrote through
`self.board.stackup.layers.iter_mut()`, and a mutable access to `SharedBoard` is
what advances `revision()` — the key of every per-board cache in the shell. The
window therefore invalidated the net answers, the board sizes, the drill rows,
the aperture rows, the Stencil overrides, the part frames and the 3D artwork on
every frame it was open, and the frame after each bump paid for the rebuild. A
temporary counter on a synthetic board shaped like the working project (11
layers, 38 060 objects, debug) measured one bump as 1 230 ms of net extraction
(the `NetCache` refresh) + 8.6 ms of `BoardSizes`, with the pin report and the
aperture rows below 0.05 ms on that board; cold builds into each cache, three
rounds, the first cold and the rest warm. The tables' own cold costs are already logged: drill rows 33.3 ms
(0.0.707) and aperture rows 15.5 ms (0.0.767). The revision advanced on 24 of 24
drawn frames.

`SharedBoard::edit_stackup` now applies a stackup edit without a revision move: a
row is data about the physical board, no layer object changes, and the 3D solid
is extruded from the stackup on every paint with no cache of its own. The row
grid draws from a draft in `StackupView` and writes the changes its widgets
report through that seam, so the revision stayed at 0 across 24 drawn frames.
The same view keeps the preview slabs, the column captions, the total and copper
labels, the issue lines and the copper list, keyed by board identity, revision, a
fingerprint of the rows, the bounds and the language: an idle frame rebuilds
nothing (`built == 0`), and the diagram is cut at 256 slabs so a malformed
stackup cannot turn it into thousands of polygons. The window's own draw was
never the cost and is unchanged — 0.50 → 0.55 ms per frame, first frame 6.9 →
8.5 ms in debug, median of five runs — while the per-frame cache rebuilds it
caused are gone.

Command: `cargo test -p etcharion-ui the_stackup_window_measures -- --ignored
--nocapture` (debug, 19 rows, 24 frames) and `cargo xtask check`. No fixture: the
synthetic board has 19 rows; the bump measurement was a temporary test and its
number is recorded here. Default tests 1200; locale keys 2538.

## 0.0.773 — A drawn pin field stops taking the board mutably

The last draw-path mutable borrow outside Stackup was the inspector's selected
pin: `self.board.components.get_mut(...)` resolves through `DerefMut`, so every
frame with a pin open advanced `revision()` even when nothing was typed, and the
next frame rebuilt every per-board cache that 0.0.772 had just protected. The
field now reads a cloned pin and sends a changed net through `edit_component`:
an idle draw leaves the revision alone, and a real net edit moves
`components_epoch` once, because a net name is a component field and no layer
object moved.

`DerefMut` carries `#[track_caller]` and records its call site in
`SharedBoard::last_bump_site` under `#[cfg(debug_assertions)]`, so a failing test
names the surface rather than only counting. The audit checked every mutable board
borrow in `crates/ui/src`; the rest are click or commit handlers
(`apply_*`, menus, layer rows, tools), not draw calls. `canvas/paint.rs` asks
`SharedBoard::artwork(&mut self)` once per board and is measured and kept: it
fills the artwork cache and does not touch `revision()`.

Command: `cargo test -p etcharion-ui panels::inspector` and `cargo xtask check`
(debug, default features). No fixture. Three drawn frames → revision 0 and no
bump site; one pin edit → `components_epoch` +1 and revision unchanged. Default
tests 1203; locale keys 2538.

## 0.0.774 — The grid step stays editable with snapping off

The `Grid step` field sat inside `add_enabled_ui(self.layout.snap_grid)`, so
turning grid snapping off greyed the spacing out and the operator could not
change it. The spacing is a property of the grid, not of the snap mode: the card
draws the grid at that spacing whatever a click does, so the field is live in
every snap state and a change still writes `layout.snap_step_mm`, which the next
frame's grid reads. The field and its unit arithmetic moved out of the shell into
`coords::grid_step_field` and `step_in_mm`, and a KitTest draws both Snap chips
in all four states and asserts the step's `SpinButton` is enabled in each.

Command: `cargo test -p etcharion-ui panels::coords` and `cargo xtask check`
(debug, default features). No fixture. Default tests 1205; locale keys 2538.

## 0.0.775 — A narrow Coords card keeps its rows, and the hint its padding

Dragging the left stack to its 240-point floor left the card's rows fighting for
one line and the hint block sitting on the bottom edge of its band. The card is
content-sized now: `coords::card_min_width` derives its floor from the five rows
(`row_min_widths`), the readout gives each figure what the row leaves through
`axis_slot` — 82 points when there is room, 64 at the card's floor — so a figure
clips at its slot edge instead of running over the other axis, and
`coords::card_min_height` pays for the extra grid-step line a narrow card needs.
The hint band is `status::hint_band_height(2)`: two wrapped lines, the selection
and confirm rows and eight points of padding above and below, so the last line
stays off the panel's bottom edge at the narrowest width, and a longer hint
clamps and scrolls instead of growing over the card. The measured floors are a
200-point card (184 of rows plus the 16-point frame) and a 154-point narrow card
against 126 wide; the band is 88 points, down from a fixed 98.

Command: `cargo test -p etcharion-ui panels::` and `cargo xtask check` (debug,
default features). No fixture. Tests pin the row-derived card minimum, the slot
squeeze at that floor, the narrow card height and the band's one- and two-line
heights. Default tests 1209; locale keys 2538.

## 0.0.776 — The stackup follows the board's layer list

The Stackup window showed the stored rows, and an imported stackup can store its
dielectrics in any order: a four-layer board with `top, int1, int2, bot` was
drawn as `Cu top, Prepreg 1, Prepreg 2, Cu bot, Prepreg 3, Cu int1, Prepreg 4,
Cu int2`. The stored order was also what `Rebuild from board` produced, because
`Stackup::auto_build` sorted the copper by name side instead of reading the
board's layer list.

`Stackup::arranged` now derives the window's order from that list: `top |
Prepreg 1 | int1 | Prepreg 2 | int2 | Prepreg 3 | bot` for the example. A
stored copper row keeps its material, thickness and electrical values, and a
copper layer the stackup does not mention gets a default row from the last-used
copper values, marked added in the grid. Stored dielectrics between the copper
are consumed in order, one cover dielectric survives above the top or below the
bottom when the stored stackup has one, and every dielectric is renamed from
its position, not its stored index. `auto_build` is now the same derivation
from an empty stackup, so Rebuild from board produces the same order.

The window header carries the total, the copper count and a
`consistent`/`inconsistent` chip whose hover names the first validation
mismatch; the rows use fixed kind, name, thickness, material and action columns,
and the preview scales to the window's width under its own small caption.

Command: `cargo test -p etcharion-model stackup` and `cargo test -p etcharion-ui
stackup`, then `cargo xtask check` (debug, default features). No fixture: the
order, missing-copper default, asymmetric cover and chip reason tests build
their own four-layer boards. Default tests 1216; locale keys 2544.

## 0.0.777 — The stackup preview looks like the board, and stays cached

The Stackup preview drew every row as the same rectangle, so a board with a
rounded or chamfered edge looked like a plain slab stack and its drill pattern
was nowhere in the window. The plate is now the outline layer's own ring when
that layer carries one simple convex contour without holes — sampled to at most
200 points — and the outline's bounding rectangle otherwise; each slab is that
plate extruded in a cabinet projection with a slight plan rotation. The foot is
drawn in the side shade and the top face over it, so the side wall costs two
filled polygons per slab rather than one quad per sampled edge. Copper keeps a
warm edge, dielectric a matte one, and the top face is the lightest of the three
precomputed shades. The drill layer's round hits are sampled with a stride,
filtered by a ray cast against the plate, capped at 400 and drawn as small dark
ellipses on the top face; a board without a drill layer draws none. A caption
under the diagram prints the total thickness and the outline size, with no
"click to enlarge" because the window has no enlarged view.

The build still runs once per cached key — board identity, revision, the row
fingerprint, the bounds and the language — and the per-frame path only scales
pre-projected points. On the synthetic ten-layer board with a 10 000-point
outline and 10 000 drill hits (debug, 19 rows, 400 holes drawn), the preview
alone went from 0.079 ms to 0.428–0.462 ms a frame, the whole window body from
0.79–1.48 ms to 1.17–1.25 ms and the first frame from 8.7–13.5 ms to
13.7–14.0 ms, median of five runs. Over 30 frames the cache built 19 slabs and
400 holes once and 0 of either on the 29 idle frames, and the revision stayed 0.

Command: `cargo test -p etcharion-ui the_stackup_window_measures -- --ignored
--nocapture` (debug, 30 frames) and `cargo xtask check`. No fixture: the board is
synthetic. Tests pin the second-call cache hit for slabs and holes, the bounded
and deterministic hole sample, the rectangle fallback without an outline, and
the 200-point cap for a 10 000-point outline. Default tests 1235; locale keys
2596.

## 0.0.778 — Each mode keeps its own ribbon, edited on two panes

`layout.json` held one `ribbon_order` and one `ribbon_hidden` for all four modes,
so a command added to CAM joined DFM, Panel and Stencil as well. The layout now
carries `ribbons`, a map keyed by mode with an ordered list and a hidden set per
entry; an absent entry falls back to that mode's factory list, and an older
single pair is copied into every mode once on load (the old fields are read but
not written again). `ribbon::add`, `remove`, `move_entry`, `move_to`,
`reset_mode` and `changed` edit one mode only, and `actions_for` still drops an
entry that does not apply at draw time without touching the stored list.

Preferences → Tools is the two panes of `design/settings/ribbon-v1.html`: the
catalogue of all 40 commands with a name/key search on the left and the active
mode's 24-point list on the right, under CAM · DFM · Panel · Stencil tabs. A
double click or the arrow appends; the grip, arrows and cross reorder and
remove; a gold dot marks a row whose place differs from the factory order, and
a command the mode cannot run stays listed in muted italics with a "skipped"
note. Tests pin per-mode isolation, the one-time migration, the refused
duplicate, a mode's list as a subset of the catalogue, and the changed marker.

Command: `cargo test -p etcharion-ui ribbon` and `cargo xtask check` (debug,
default features). No fixture. Default tests 1232; locale keys 2576.

## 0.0.779 — Preferences opens on the card grid of the chosen design

The window was Help's topic list plus one page, so a person had to read a column
of six names before seeing what any of them held. Preferences now opens on the
six topic cards of `design/settings/v3.html` — Look, Interface, Editing, Tools,
Files and Performance — each with a one-line summary, an icon and its setting
count, on the dark `#101014` grid with `#1b1b20` cards and the app's amber
accent. Clicking a card opens its page as a full-width card directly under that
row, with a 24-point row rhythm, a Close button and the same page code as
before; the window frame, minimum, maximum and saved-rect rules are the ones
`topic_window` already owned.

The search filters the cards by topic name and setting label and the open page's
rows by their captions, with a "N of M topics" count. `cards::visible`,
`cards::opened_topic` and `cards::matching_rows` are pure functions, so tests pin
the chosen page surviving an empty search, a filtered search opening its first
match, no match opening nothing, and the row filter returning only matching
keys. The palette has no violet: every card, border and selected state is drawn
from the near-black stack and the theme accent.

Command: `cargo test -p etcharion-ui preferences` and `cargo xtask check`
(debug, default features). No fixture. Default tests 1235; locale keys 2596.

## 0.0.780 — Preferences sits on the app's panels, and shows the icons

The settings window had its own near-black palette: the grid sat on `#101014`
and the cards on `#1b1b20`, so Preferences did not match the docks around it.
The grid now fills with `Theme::panel()`, a card is `field()` at rest, `hover()`
under the pointer and `accent_soft()` when open, with the theme's
`panel_stroke()` and `accent_line()` borders and `text()`/`text_secondary()`/
`text_tertiary()` ink; the ribbon editor's panes use `row_alt()` and the same
strokes. No interface colour is a literal, and a test applies each palette and
asserts the window, grid and card fills against the theme values.

The icon list was a two-column name table, so a pack could only be judged by
reading keys. Appearance now draws a wrapped grid of thumbnails: the raster the
toolbar uses, the key in muted 9-point type and the state — `pack`, `built-in`
or `missing` in the warning colour — under it, on a tile that follows the
palette. A key search filters the grid, the header prints "N icons, M from
pack", and hovering a cell names the key, the `archive!icons/<key>.svg` path
(or `crates/ui/assets/icons/<key>.svg`) and a refusal when one exists; Import
and Remove are unchanged. `icon_grid::cells` is a pure function of the built-in
keys, the manifest and the loaded drawings, so tests pin the three states, the
counts, the key filter and a manifest key without a file as `missing` rather
than a panic.

Command: `cargo test -p etcharion-ui preferences` and `cargo xtask check`
(debug, default features). No fixture. Default tests 1239; locale keys 2604.

## 0.0.781 — The ribbon editor keeps its actions clear of the scrollbar

Preferences → Tools drew each pane's floating scrollbar over the rows, so the
remove cross and the up/down arrows sat under the handle and the command text
was clipped. Both panes now set their content width to the available width minus
the bar before drawing a row, through the same `widgets::scroll_content_width`
the aperture rail uses: the bar plus inner margin when floating, and
`allocated_width` when solid. The catalogue and the mode list are equal halves
of the window, so a narrow window still shows both without overlapping; when
there is no room left for even four points of content the bar overlays and the
row actions stop four points before it. Rows use the reserved width as their
right edge, so the cross, the arrows and the key label stay inside it.

Tests pin the floating, solid and narrow arithmetic, equal non-overlapping
panes down to 40 points, and a kittest that puts the last row's remove button
inside the reserved content while the bar is on screen.

Command: `cargo test -p etcharion-ui preferences` and `cargo xtask check`
(debug, default features). No fixture. Default tests 1241; locale keys 2604.

## 0.0.782 — The ribbon editor's mode chips switch, and the choice stays

Preferences → Tools kept CAM selected whatever chip was clicked. The window's
`RectForce` never settles because its bounded content reports a width eight
points wider than the target, so the forced branch ran on every frame and
re-seeded the editor's mode from the workspace's current mode; a chip wrote the
new mode and the next frame put CAM back. The mode now lives in
`layout.preferences_ribbon_mode`, beside the other preferences, with a serde
default of CAM. A pure `select_mode` writes it and reports whether anything
changed, so the right pane, its changed markers and the chip all read the same
stored value, and the choice survives closing the window and a restart. The
catalogue, list, add and duplicate refusal, up/down, remove, grip and counters
are unchanged.

Tests pin that selecting DFM makes the right pane read `Layout.ribbons[DFM]`,
that a click on the active mode changes nothing, and that the stored value
round-trips through the layout JSON while a file without the field opens on CAM.

Command: `cargo test -p etcharion-ui preferences` and `cargo xtask check`
(debug, default features). No fixture. Default tests 1243; locale keys 2604.

## 0.0.783 — Floating windows are forced for two frames, then the user owns the size

Preferences, Help, Reports, Shortcuts, Datum and Quick part could not be
dragged: `RectForce` compared the rect egui reported — which carries the title
bar and the frame — with the outer target, so the comparison never held and
`fixed_pos`/`fixed_size` were applied every frame. The rule is now a count, not
a comparison: `FORCED_FRAMES = 2` after a window opens or its target moves, and
then nothing is forced until the next opening or target change. The clamped and
snapped target is still what Layout saves, so a drag is kept. If the actual
outer rect still differs from the target by more than two points after those
frames — egui ignored the forced size — it is recorded once as the actual rect
instead of being fought, so the next open starts from there. All six windows
now share `keep_window_rect`, including Help and Preferences, whose own copy of
the resize branch and the `saved_rect` helper are gone.

Tests pin the state machine: opening forces exactly two frames, a user resize
after them is recorded rather than overwritten, reopening forces again, a moved
target forces again, and an ignored forced size is recorded as the actual rect
the next open starts from. The topic-window kittest still reaches its target
inside the forced frames, and the Preferences test that expected the old
non-converging loop is replaced.

Command: `cargo test -p etcharion-ui windows` and `cargo xtask check`
(debug, default features). No fixture. Default tests 1248; locale keys 2604.

## 0.0.784 — Preferences keeps the size it was given, however narrow the content

After the two forced frames stopped, the Preferences window grew to the full
screen width and only about 440 points tall: the card grid's two columns and the
ribbon editor's two panes had a minimum width wider than the 860-point target,
so egui sized the frame to its content. The frame now carries
`.max_size(TOPIC_WINDOW_MAX)` on every frame, not only while forcing, and the
body is laid out in `ui.available_width()` with `ui.set_max_width(inner)`, so a
row cannot measure itself wider than the frame that encloses it.

The card grid is responsive: `cards::grid_columns` returns two columns at an
inner width of 620 points or more and one below, and a card's title ellipsises
through the layer stack's truncating cell while its summary wraps in the same
fixed column and the count stays right-aligned. The ribbon editor stacks its
two equal panes under 520 points instead of overlapping them, each pane keeps
its scrollbar reservation and the catalogue keeps its search on its own row.

Tests pin the grid breakpoint, the ribbon stacking breakpoint, and a kittest
that draws skeleton cards in the real frame: at 620 × 500 the outer width stays
620 across several frames with one column, and at 900 it keeps 900 with two.

Command: `cargo test -p etcharion-ui preferences` and `cargo xtask check`
(debug, default features). No fixture. Default tests 1252; locale keys 2604.

## 0.0.785 — The topic windows open 180 points taller

Preferences and Help shared an 860 × 520 default whose pane left the six-card
grid and the open topic's page about 360 points of viewport. The default is now
860 × 700 and the maximum 1000 × 900, so the pane is 540 points at the default
and 740 at the maximum; the 520 × 360 minimum is unchanged. Width stays at 860
and 1000 because the card grid's two columns need the room.

Both windows still take the pane height from the actual inner height through
`topic_pane_height`, and the card grid's scroll area keeps using
`ui.available_height()`, so no fixed 520-based height remains. Help carries the
same constants and grows the same way.

Tests pin the 860 × 700 default rect, the oversized clamp at 1000 × 900, the
pane's growth from 540 to 740, and the 620 × 500 kittest where an explicitly
small remembered width still stays 620 with one column; the near-default snap
case moved from 856 × 516 to 856 × 696 so it still describes a near-default
size.

Command: `cargo test -p etcharion-ui` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1252; locale keys 2604.

## 0.0.786 — An older save's topic-window default migrates to the taller one

Stage 0.0.785 raised the topic windows' default from 860 × 520 to 860 × 700,
but a `layout.json` written before it kept the old 860 × 520 rectangle. The
8-point snap only compares a remembered size with the current default, so 520
was 180 points away and the owner's window opened short on every launch.

The migration lives in `topic_window_rect`, which Help and Preferences both
use, so the same rule covers both saved-map keys (`help` and `preferences`). A
remembered size that equals the old 860 × 520 default within the shared
`SIZE_SNAP` of 8 points is dropped and the window opens at the current default,
centred; the forced opening then writes the 860 × 700 target back to the layout,
so the migration happens once. Any other size is untouched: 620 × 500 and
1000 × 900 stay exactly where they were saved, because neither is the old
default.

Tests pin a remembered [10, 20, 860, 520] opening at 860 × 700 centred, a
[10, 20, 856, 516] within 4 points doing the same through the Help entry point,
the Preferences entry point migrating too, and 620 × 500 plus 1000 × 900 staying
as saved.

Command: `cargo test -p etcharion-ui preferences` and `cargo xtask check`
(debug, default features). No fixture. Default tests 1256; locale keys 2604.

## 0.0.787 — A perforated tab can be placed by hand

The panel specification gains `placed_tabs`, a serde-defaulted list of `Tab`:
`at` in panel millimetres on the cut line, `angle_deg`, `depth_mm` across the
cut, `width_mm` along it, `holes`, `pitch_mm`, `hole_mm` and `copper_free`. The
build draws the bridge as a region on `Mouse-bite`, flashes the row on the
tab's centre line on `Mouse-bite_Drill` and, with `copper_free`, adds a clear
region grown by `TAB_KEEPOUT_MM` = 0.25 mm on every copper layer. The row is
centred on `at` and turned by `angle_deg`; a bridge too narrow for the count
loses holes one at a time instead of changing the pitch.

The reference tab — 2.0 × 2.0 mm at (100, 50), four 0.5 mm holes at a 0.75 mm
pitch — drills x = 98.875, 99.625, 100.375 and 101.125 on y = 50, draws a
2.0 × 2.0 bridge and a 2.5 × 2.5 clear keepout, and the same tab at 90° puts
the row on x = 100. A 1.0 mm bridge with eight requested holes drills three,
every centre inside the width. A specification without the field loads an
empty list and produces the same layer names, objects and points as a default
one, and the Excellon writer prints the four placed hits as `C0.500`.

Command: `cargo test -p etcharion-ops placed_tab`, `cargo test -p etcharion-app
placed_tab` and `cargo xtask check` (debug, default features). No fixture.
Default tests 1249 (13 ignored); locale keys 2604.

## 0.0.788 — A placed tab is placed, selected, moved and undone

Panel mode's ribbon gains `Place tab`. The tool arms, names itself in the status
line with the click, right-button and `Esc` gestures, and stays armed so a row
of tabs is a row of clicks. A click lands on the nearest cut line within
`SEAM_SNAP_MM` = 1 mm: a vertical seam keeps the click's y and takes the line's
x, a diagonal takes the perpendicular foot; outside the tolerance the clicked
point stands. The first tab is the template `Tab::default_at`: 2.0 mm deep,
2.0 mm wide, four holes at a 0.75 mm pitch, 0.5 mm drill, copper-free, angle 0.

A placed tab is selected by its own panel-space rectangle, not the board picker;
the selection draws its four corners and a cross at each hole in the overlay.
Dragging moves it through the grid snap and then the seam snap, `R` turns it a
quarter, `Delete` removes it, and the features step gains a `Placed tab` section
whose label/control rows edit depth, width, holes, pitch, hole and copper-free.
Every add, move, rotate, remove and field change records `Commit::tabs` with the
two `PanelSpec` values; `History::undo_tabs`/`redo_tabs` restore the spec and
refuse a board step while the panel is in front, so `Ctrl+Z` in Panel mode can
only travel tab steps. After a step the derived panel board is rebuilt in place
once, keeping the camera, the steps and the document.

Tests pin a placement 0.6 mm off a seam landing on x = 16.5 mm with y kept, the
90° row moving from x to y and back through undo, delete restored by undo, the
hit test taking a tab under the cursor and rejecting one 5 mm away, and a
placement setting exactly one rebuild flag. The ops tests keep the previous
four-hole and narrow-bridge numbers.

Command: `cargo test -p etcharion-ops panel`, `cargo test -p etcharion-ui tabs`
and `cargo xtask check` (debug, default features). No fixture. Default tests
1260 (13 ignored); locale keys 2628.

## 0.0.789 — A command added after the ribbon split reaches its mode

Panel mode's `Place tab` armed, named itself and placed a tab, but the ribbon
never drew it: `dced25c` gave each mode its own stored `order`, seeded once from
the shared list, and `actions_for` only reads the stored names, so `place_tab`
sat in the catalogue and in no mode's list. `ribbon::adopt` now runs on load
after the legacy migration: every catalogue command absent from every mode's
order (and from every hidden set) is appended to each mode it applies to, in
catalogue order, and `Layout::ribbon_seen` records the whole catalogue so a
second load changes nothing and a deliberate removal from every mode stays
removed. `Place tab` applies to Panel only, so CAM, DFM and Stencil stay as they
were.

The arming chain is now covered rather than assumed: `TabTool::arm` sets the
armed flag the ribbon reads, `status::tab_hint_key` returns `tab-armed` (already
present in both locales) for the status line that also prints the right-button
and `Esc` keys, the ribbon entry's icon is `Icon::Apply` from the bundled set,
and Panel's row is read through `ribbon::actions_for` from the layout's own list
rather than any leftover. Tests pin adoption of `build_panel` and `place_tab`
appended in catalogue order once, the second load returning false, `Place tab`
in the Panel default arrangement, the Panel row following its own list, the
armed tool yielding the hint key in en and ru, and the icon being bundled.

Command: `cargo test -p etcharion-ui ribbon::`, `cargo test -p etcharion-ui
status::` and `cargo xtask check` (debug, default features). No fixture. Default
tests 1265 (13 ignored); locale keys 2628.

## 0.0.790 — `url` is patched to 2.5.9 and the advisory gate is green again

`cargo deny check advisories` failed on RUSTSEC-2026-0592 for `url 2.5.8`:
`Url::origin()` parsed the path of a `blob:` URL as another URL and called itself
on the result regardless of the inner scheme, so a URL with 10,000 `blob:`
prefixes overflowed the default 2 MiB stack of a spawned thread, and a stack
overflow aborts the process where `catch_unwind()` cannot help. The advisory
names a fixed release, 2.5.9, which takes the inner origin only for `http`,
`https` and `file` and returns an opaque origin otherwise, so the real fix was a
lockfile update and not a `deny.toml` entry. `cargo update -p url` moved `url`
2.5.8 → 2.5.9 and, because it is that crate's own dependency, `form_urlencoded`
1.2.2 → 1.2.3; no other package moved and nothing was semver-incompatible.

`url` is not a direct dependency of any crate here: the tree is `url` ←
`webbrowser 1.2.5` ← `egui-winit 0.36.2` ← `eframe 0.36.2` ← `etcharion-ui` ←
`etcharion-app`, so the exposure is the "open documentation in a browser" path,
but the advisory gate is repo-wide and the crates.io patch needs no API change.
The four existing `ignore` entries are untouched — this one never needed one.

Command: `cargo deny check advisories` (advisories ok), `cargo build --workspace
--all-targets`, `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1265 (13 ignored); locale keys 2628;
`xtask/style-baseline.txt` unchanged.

## 0.0.791 — Every tab is one bridge template, and a manual one snaps

The automatic and hand-placed tabs now share one geometry. A bridge is 3.0 mm
wide along the seam, clamped to the seam's usable length, and as deep as the
channel — the inter-instance gap or the new `rail_gap_mm` 2.0 mm moat between
the board field and the rail. The rail body therefore stays whole, and a bare
rail still draws the bridge because the bridge is its own copper on the
`Mouse-bite` layer. A board-to-board bridge has two rows of four 0.5 mm holes
at 0.75 mm, one on each board edge; a board-to-rail bridge has one row, on the
board edge. The ligament is 0.25 mm, the limit the sources allow, and five
holes no longer fit a 3 mm bridge. The copper-free region is now a 0.3 mm strip
grown only into the board copper from each row, so it touches the bridge edge
and never cuts the copper between the rows. Every generated bridge is named by
`(instance, edge, index)` and a deleted key is suppressed in the specification;
`Delete` selects a derived bridge with the same rectangle as a placed one, and
undo restores the spec. A manual tab snaps to the nearest channel within 2.0 mm,
takes the channel depth, turns its long axis along the seam and recomputes its
rows, so a drop 1.5 mm off the seam lands on it.

Command: `cargo test -p etcharion-ops panel`, `cargo test -p etcharion-ui
tabs::`, `cargo test -p etcharion-project`, `cargo test -p etcharion-app
cli::tests` and `cargo xtask check` (debug, default features). No fixture.
Default tests 1270 (13 ignored); locale keys 2628.

## 0.0.792 — A dragged tab shows the channel it will land on

A drag now keeps the snapped target as well as the tab: the overlay draws that
target dashed by splitting each side into 0.55 mm segments with a 0.30 mm gap,
and a cross at every recomputed hole, so the owner sees the channel and the two
edge rows before the mouse is released. When the pointer leaves the 2.0 mm
radius the tab returns to the position the drag began from and the ghost
disappears; a release there records no step. The snapped target is the same
`Tab` the build will use, so the ghost cannot disagree with the result.

Command: `cargo test -p etcharion-ui tabs::` and `cargo xtask check` (debug,
default features). No fixture. Default tests 1271 (13 ignored); locale keys
2628.

## 0.0.793 — A rail bridge is a board bridge, and the tab body is a contour

The rail bridge carried one perforation row because `push_rail` asked for
`TabRows::High`; the board bridge carried two. Both now come from one
`push_bridge` that takes `FarSide::Board` or `FarSide::Rail`, and that argument
chooses only which side is scrap: the rail bridge takes its depth from the
`rail_gap_mm` moat, shares the 3.0 mm seam width, the four 0.5 mm holes at
0.75 mm and the 0.3 mm keepout strip on every copper layer with the board
bridge, and is placed identically along the seam. `snap_tab` puts a hand-placed
tab on a rail seam with the same two rows; a rail without copper changes
neither the body nor the holes.

The body is no longer a filled `Region`. `bridge_ring` builds a closed,
simple, counter-clockwise contour: the 3.0 × 2.0 rectangle with a 0.5 mm
concave quarter-circle fillet cut out of each corner, clamped to a quarter of
the shorter side and sampled with `CORNER_STEPS` = 9. The `Mouse-bite` layer
holds that ring as an `ObjectKind::Polygon` with a 0.1 mm stroke, so the
viewer draws a thin closed line instead of a filled block; the two hole rows,
their keepouts and the drill layer are unchanged. A 3.0 × 2.0 bridge still has
its straight sides at x = ±1.5, y = ±1.0 and its corner points at the radius
from the four rectangle corners.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1277 (13 ignored); locale keys 2628;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.794 — Every panel tool arms before it reads a tab

`Place tab`, `Select tabs`, `Rotate tabs` and `Delete tabs` now follow the same
order as every board command: arming clears the tab selection and the board
selection, the tool owns the next click, and only the right button commits.
A point click adds one tab to the set, a box adds every tab whose corner falls
inside it, and a second click takes the tab back out. `Place tab` stages its
tabs in the tool and adds them in one undo step on confirmation; a box stages
one tab on every cut line it crosses. Rotate turns every picked hand-placed
tab, Delete removes every picked tab including generated bridges by their
existing keys, and both record one `Commit::tabs` so undo returns the whole set.
`Esc` drops the picks and any staged tab, restoring a drag, and the derived
board rebuilds once per confirmation. `stage_hint` gained a `StageTool` that
carries the panel tools, so the status line names each tool's click, box, count,
right-click and `Esc` from keys in both locales.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1284 (13 ignored); locale keys 2648;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.797 — A tab spans two outlines and is pinched by the router

A tab is panel material between physical edges, not copper. `push_bridge` now
names the board cell's outline as the near edge and the rail's outline (or the
neighbour's cell outline) as the far edge, takes the depth from their distance,
and places both hole rows on them; the same bridge is built for a bare rail and
a copper-clad one. A routed panel also carries a closed `Panel_Rails` rectangle
per existing rail on a mechanical layer, so the far edge the tab anchors to
exists as geometry. A 4.2 mm `rail_gap_mm` produces a 4.2 mm bridge whose far
edge is the rail outline's inner edge and whose near edge is the board outline,
both exact to the nanometre.

`bridge_ring` replaces the plain rectangle with the material the cutter leaves.
The channel's end mill has radius `depth / 2`, so it bites into each short side
from the seam end; the remaining neck is `width - depth`, floored at 20 % of the
width. The two concave arcs are sampled with `CORNER_STEPS` = 9, the rectangle
corners keep the 0.5 mm concave fillet where the 20 % floor leaves them, and the
ring stays closed, simple, counter-clockwise and inside the full 3.0 × 2.0
footprint. A 3.0 × 2.0 bridge necks to 1.0 mm at mid-depth.

The row count is now the panel's `tab_holes`, not a hardcoded four. The
requested pitch is `mouse_bite_mm` when it is above the 0.5 mm drill, or 0.75 mm
otherwise; a row that would overflow the waist keeps every hole and takes
`waist / (holes - 1)` instead, so 3, 4, 5 and 6 requested holes drill 3, 4, 5
and 6 per row. The copper-free keepout is still emitted only on copper layers;
a panel with no copper clears nothing and its tab coordinates are byte-identical
to one with copper.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1288 (13 ignored); locale keys 2648;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.798 — A tab's width comes from its hole count

The automatic bridge width is now a function of `tab_holes`, not a fixed
`tab_mm`. With `d` = `mouse_bite_mm` = 0.5 mm, `L` = `TAB_LIGAMENT_MM` =
0.25 mm and `E` = `TAB_EDGE_MARGIN_MM` = 0.5 mm, `bridge_layout` returns
`n·d + (n − 1)·L + 2·E` and `pitch = d + L` = 0.75 mm: 3 holes give a 3.0 mm
bridge, 5 holes 4.5 mm, and the edge-to-edge gap between neighbouring holes is
exactly 0.25 mm. Each bridge owns an equal slot of the cell edge
(`along_span / tabs_per_edge`) and the layout clamps to it in the stated order —
drop the edge margin first, then shrink the ligament but never below
`TAB_MIN_LIGAMENT_MM` = 0.2 mm — returning the clamped width. A 5-hole row that
asks for 4.5 mm clamps to 3.5 mm on a 4.0 mm seam, then to 3.3 mm with a 0.2 mm
ligament on a 3.0 mm seam. `tab_mm` is read only when `tab_holes` is zero, and
the hole field's computed width is shown read-only beside it. The same
`push_bridge` path serves rail and board bridges, so both report the same width
and pitch for the same count.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1293 (13 ignored); locale keys 2650;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.799 — The tab overlay draws the contour that will be cut

The interface drew every tab as its four bounding corners, so a selected,
staged, dragged or ghost bridge showed a rectangle while the build cut the
router's waist and corner fillets. `Tab::tab_contour` now returns the same
`bridge_ring` the build strokes on `Mouse-bite`, converted to panel
millimetres, and `push_tab` walks that ring for the solid selection and for the
dashed drag ghost alike. The panel map's automatic bridges use the same ring,
and the box pick treats a bridge as hit when its centre or any contour point
falls inside the box, so a 4.5 mm-wide tab is still picked by a 4.0 mm box that
its corners miss. The rectangle helper remains only for bounds where a box is
the intended answer.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1293 (13 ignored); locale keys 2650;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.800 — A tab's waist and fillets are true arcs

The bridge contour was a sampled polyline, so a zoomed view exposed the facets
and an exported Gerber carried chords. `bridge_ring_arcs` now returns the same
`CORNER_STEPS` samples plus an `ArcEdge` for each waist bite and each corner
fillet, with the circle's centre and its turning direction; `draw_bridge`
attaches those hints to the `Mouse-bite` polygon. The Gerber writer learned to
walk a closed polygon edge by edge, so a hinted edge goes out as `G02`/`G03`
and the closing edge stays a `D01` line; an edited contour whose samples left
the circle still falls back to its chords. A 3.0 × 2.0 tab's two bite arcs have
radius `depth / 2` = 1.0 mm, the square case keeps all four fillets, and every
sample stays within a nanometre of its circle.

The viewer no longer strokes those samples as facets: `push_tab` walks the arcs
and subdivides each with `clamp(ceil(arc_length * scale / 2), 8, 96)` segments,
where `scale` is the camera's pixels per millimetre. A short arc therefore keeps
eight segments at any zoom, a 3 mm waist grows from 8 at 4 px/mm to 96 at high
zoom, and the dashed drag ghost uses the same subdivision. Project archives and
a direct Gerber round trip put every original contour point back within 1 µm,
and the exported text contains the `G02`/`G03` markers for the tab.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1303 (13 ignored); locale keys 2650;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.801 — A hand-placed tab takes its row from the spec, and Move is Move

`Place tab` always started from `Tab::default_at`, so a panel whose settings said
five holes still got three and a 3.0 mm bridge. Placement now calls
`tab_template(spec, at)`: the row is `tab_holes` of `mouse_bite_mm`, and
`bridge_layout` supplies the width that row needs, so five 0.5 mm holes make a
4.5 mm tab and three make 3.0 mm, for a board seam and a rail seam alike. The
spec is only read when a tab is staged, and each placed tab stores its own
fields, so changing the setting afterwards affects the next placement and never
an existing one. With no holes, the `tab_mm` fallback (or 3.0 mm) stands in.

The ribbon's panel row also had two entries sharing one drawing: `Select tabs`
drew the four-way move arrows while `Move` kept the same icon, so the two were
indistinguishable. `Icon::Select` is a new bundled cursor drawing used only by
`Select tabs`; `Move` keeps the `move` key, `Icon::Move`, `action-move` and the
`tool-hint-move` hint, and still runs `arm_move`. A legacy layout storing
`move` reads back as `Tool::Move` through both `migrate` and `adopt`, so the
wrong key is not reintroduced.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1303 (13 ignored); locale keys 2650;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.802 — Panel runs the edits it needs, and Tools stops widening the window

Panel mode's `Move`, `Rotate`, `Copy`, `Mirror` and `Delete` carried the
"does not apply in this mode" note because `RibbonAction::applies` still treated
those commands as board-only; they act on panel placements and placed tabs, so
the table now includes Panel for them. `ribbon::adopt` gained a per-mode fill
after the first-load scan: a list saved against the older table gains every
command the mode now runs, in catalogue order, while a name in that mode's
hidden set stays removed as a deliberate choice. The catalogue's key hint and
the skipped row's note both come from `ribbon_editor::applicability_hint`, so
the note can only appear for a command the same table skips.

The DFM checks (`Checklist`, `Extract nets`, `Net`, `Connect`, `Cut`, `Via`,
`Focus copper`, `Focus silk`, `Focus mask`, `Draw trace`) stay out of Panel
because they inspect board copper, the panel build and placement tools stay out
of CAM, the stencil commands stay in Stencil, and `Origins`, `Measure`, `Align`,
`Oversize`, `Quick part` and `Report` stay in CAM. `DFM…` itself still applies
to Panel: it opens the checks on the derived panel board.

Opening Preferences → Tools also widened and re-centred the window. The page's
hint was drawn in a horizontal row, where a label does not wrap, so its sentence
measured about 780 points and the 620-point frame grew to 775; `hint` now wraps
inside the width the page offers. The two panes also kept the horizontal
layout's 8-point item spacing, which `pane_widths` had already counted as the
gap, and `pane_row` now zeroes it so the row claims exactly the width it was
given. Tests pin the Panel set and its skipped commands, the adoption of the
five edits into a Panel list that predates them while a hidden entry stays out,
the hint text for both sides of the table, the 620- and 860-point page width,
and the window rect staying identical when Tools opens.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1309 (13 ignored); locale keys 2650;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.803 — A fiducial is on both sides of the panel

A panel is populated and inspected from both sides, but the build flashed the
fiducial pad only on a top copper layer. `PanelSpec::fiducials` is now
`FiducialSides::{Both, Top, Bottom}` with serde default `Both`, and
`add_fixtures` loops over the two outer sides: each chosen side gets a
`Fiducials`/`Fiducials_Bottom` layer of `fiducial_mm` circle flashes at the
same three or four positions, plus a `Fiducials_Mask`/`Fiducials_Mask_Bottom`
opening when `fiducial_mask_mm` is set. The inner copper layers carry nothing,
and the flashes have no net. `PanelSummary` and `PanelMetrics` keep
`fiducials` as the number of positions and add `fiducial_pads`, so the result
step, the Info inspector and the CLI line report both; the features step has
the `Both | Top | Bottom` row. The rail vents were already through-holes — they
are flashes on a `Vents` layer of kind `Drill` — and the build has no separate
tooling-hole feature, so there was no one-sided hole to fix.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1314 (13 ignored); locale keys 2660;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.804 — A trim line cuts every object it crosses in one step

A trim line is a whole-board edit: after two snapped clicks, `ops::trim_line_on`
divides every trace, arc and region on the visible layers whose segment the line
crosses, reusing the Cut helpers and its 0.2 mm gap. Every split is written into
one `Commit`, so `Ctrl+Z` restores all original objects and their points in one
step; a polygon is counted in `TrimReport::skipped` because Cut does not accept
one, and a zero-length line records no step. The tool arms before any object
exists, names the next end in the status line, marks the crossings while the
pointer moves and confirms only on the right button. The ribbon's applicability
table lists it in CAM, DFM, Panel and Stencil.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1328 (13 ignored); locale keys 2678;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.805 — Only the scored cell edges are boxed, so the rail keeps its border

The owner's built panel showed a gold line on the board edge (green arrow) just
above the rail's real border (red arrow). The line was not `Panel_Rails`: that
layer already drew the closed rail rectangle at the moat's far side. It was
`Panel_Inner_Border`, which boxed every cell on all four sides even in a mixed
panel, where the array border is routed and only the internal seams are scored,
so the box side fell exactly on the board edge and crossed every tab bridge.
`add_inner_borders` now boxes all four sides only for a V-cut frame; for a mixed
array it draws just the sides that face another instance, so a 2 × 2 mixed cell
gets two sides and a 1 × 1 mixed array gets none (and `measure_panel` reports no
box either). The rail rectangle is unchanged and still carries both boundaries,
because its inner side is the anchor of the tab's far row. A 2 × 2 array of
20 × 10 boards with a 2 mm gap, `rail_mm` 5 and `rail_gap_mm` 2 makes a
42 × 36 panel: the field spans y 7..29, the bottom `Panel_Rails` rectangle is
(0,0)–(42,5) and the top one is (0,31)–(42,36), so each inner edge is 2 mm past
the board edge, each rail is 5 mm deep, and the far hole rows are at y = 5 and
31 while the near rows sit at 7 and 29. Tests pin those two rectangles, a single
closed rectangle per existing side, a zero-width rail drawing none, no point in
either moat outside `Mouse-bite`, the far rows on the inner edges, and the mixed
box leaving out every field-boundary side.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1328 (13 ignored); locale keys 2678;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.807 — Only a V-cut frame scores a cell border, and nothing sits in the moat

`0e2a304` left `Panel_Inner_Border` on the board edge for Mixed and for Tabs:
a mixed array still boxed the two sides that face a neighbour, and the field
boundary of such an array is the near side of the moat, so a second gold line
crossed the tab bridges. The rule is now stated once: the array border is
scored only for a V-cut frame, so only that frame boxes every cell on all four
sides. Mixed and Tabs emit no `Panel_Inner_Border` object at all — their seams
and their outer border are routed — and a 1 × 1 panel of any attachment gets
none, because it has no seam to meet. `measure_panel` reads the same three
conditions, so the live "Boxed" number cannot disagree with the build.

A 2 × 2 array of the round 20 × 10 fixture with a 2 mm gap, `rail_mm` 5 and
`rail_gap_mm` 2 writes 4 closed border rectangles for V-cut (one per instance,
five points each), 0 for Tabs and 0 for Mixed; the measured `boxed` is true only
for V-cut. Every remaining border point sits at or inside the field: x and y are
at least rail + moat (5 mm for a scored frame, 7 mm for a routed one) and at
most the panel size minus that distance, so nothing lies in the 2 mm channel.
The Tabs profile is checked through the same `panelize` call the Build button
uses, which covers the built panel as well as the measurement.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1330 (13 ignored); locale keys 2678;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.808 — The array starts open, and every panel length keeps its fraction

The Panelize panel opened with its first step folded, so a new panel showed
three summaries and no field to change; `PanelSteps::default` now returns
`[false, false, false]` (open, then folded), and the array, feature and result
steps still remember the owner's toggles because the same three flags are what
`panel_step` flips. The length fields were `max_decimals(2)` one-offs; they now
go through `widgets::mm_drag`, which is the dock's three-decimal millimetre
field, with a 0.05 mm step.

The field table is now one rule per kind: lengths `Tab`, `Gap`, `Rail`,
`Fiducial`, `Mask`, `Side offset`, `Vent`, `Mouse bite` are `f64`
millimetres with three decimals and a 0.05 mm step, and the counts `× n`
(tabs per edge), `Holes`, `Columns`, `Rows` are `u32` with `max_decimals(0)`.
A typed 2.5 into the tab length stays 2.5; a typed 2.5 into the count beside it
is truncated to 2, which is what an integer control is for. A specification
with `tab_mm: 2.5` survives `serde_json` byte for byte in that field and comes
back whole from the project archive, where the panel specification is written.

Command: `cargo test --workspace` and `cargo xtask check` (debug, default
features). No fixture. Default tests 1333 (13 ignored); locale keys 2678;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.809 — Trim is one tool with two modes

`Cut` as a separate command is gone: `Tool::Cut`, `Command::Cut`, `Pending::Cut`,
the `action-cut` and `tool-hint-cut` entries and the DFM-only refusal that kept
it out of the other modes all disappeared. `Trim` now carries
`TrimMode::{Object, Line}` in its session state and offers both in CAM, DFM,
Panel and Stencil. `Object` is exactly the old cut — one collected trace, arc or
region, a flash refused at the click with the existing `cut-needs-trace`
wording, the typed position measured from the trace's start, the 0.2 mm gap,
the two-click region division, the dashed preview mark, and the same
`ops::cut_trace`/`cut_region` path and history step. `Line` is the old trim
line: two clicks, a dashed guide, crossing marks, right-click applies, `Esc`
cancels, one history step over the visible layers. The parameter strip shows
`Object | Line`; switching drops the clicks in progress and the picked object
and rewrites the status prompt. DFM starts in `Object`, CAM, Panel and Stencil
in `Line`. The typed form stays in `windows/cut.rs`, renamed `TrimObjectUi`;
its geometry was not touched. The Cut tool had no binding in
`shortcuts/bindings.rs`, so no shortcut moved.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1338 (13 ignored); locale keys 2678;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.810 — The interface starts in the language the machine speaks

A first launch used to open in English whatever the desktop was set to, because
both entry points read `ETCHARION_LANG` and fell back to a hard-coded `en`, so a
Russian workstation met an English window and the guide quoted labels that were
not on screen. `cli/locale.rs` now decides once: `ETCHARION_LANG` wins when it
is set and non-empty, otherwise `LC_ALL`, then `LC_MESSAGES`, then `LANG` supply
the system locale, and only the language part is used — `ru_RU.UTF-8`, `ru-RU`
and `ru_RU@euro` are all `ru`; `C`, `POSIX` and a language without a
translation fall back to `en` instead of failing. The value seeds
`layout.language` exactly as before, so a language chosen in the settings still
wins on the next start, and `--lang` still overrides the launch. The decision is
a pure function over the environment so the five tests do not mutate the
process: the variable beats the locale, a Russian desktop starts in Russian,
English and unknown locales start in English, an empty value is ignored rather
than obeyed, and the language part alone is used.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1343 (13 ignored); locale keys 2678;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.812 — A saved project carries the board's name, not the window title

The archive stored the window title, which is already `Etcharion — name`, and
the reader took it back as the name and prefixed it again, so every save and
open added one more `Etcharion — `; the owner's panel job had reached eight.
`project::display_name` now owns the rule: the archive's `title` is the board's
display name, and every leading occurrence of the prefix is stripped on read,
so an archive that was already damaged opens with the name it meant. The UI
saves `document_name()` instead of the whole title, and `document_name()` uses
the same function, so the cycle stops at the first open. `info`, `--json`
reports and the CLI conversions all take the cleaned name from the same field.
Tests cover a plain name, a single prefix, eight prefixes, an empty title, and a
legacy archive that is opened, written back and reopened with one name.

Command: `cargo fmt --all && cargo xtask check` (debug, default features).
Fixture: `board-A/project.etchio`
(private, read only): `info` printed the eight-prefix title before the change
and `st500-hfv3_panel2x2` after. Default tests 1345 (13 ignored); locale keys
2678; `xtask/style-baseline.txt` unchanged and empty.

## 0.0.813 — The guide describes the program, not a remembered one

The first-run guide and its animated window were written from memory, and an
audit against the code found 47 wrong claims out of 170, 18 unverifiable and 8
partly wrong. The wheel does not zoom (it pans; `Ctrl`+wheel zooms), layers
paint bottom-first with drills on top and are toggled by a dot rather than an
eye, `Esc` erases a measurement instead of keeping it, the cut is `Правка →
Обрезать` with `Объект | Линия`, and the datum is `Правка → Начало координат →
Опорная точка…`. Every quoted label, status line and number was re-checked
against `crates/i18n/locales/ru/etcharion.ftl` or the `format!` that prints it,
so status examples now read `Выбрано: N · …`, `<слой> · N точек`, `4
фрагментов`, `Применено D14 · 256 объектов` and `8 находок`. All twelve clips
were corrected and re-rendered at 48 % and 80 % of their timelines: `Ctrl`+wheel
for zoom, the dot and the grip on a layer row, three holes on a tab bridge, `R12
· 2`, and the export status line. Four passages were added for capabilities the
guide had never mentioned — 3D and `export-3d`, `Стек слоёв` with film
compensation, `Залить слой` with the join/via/net repairs and
`Увеличить / уменьшить`, and manual tabs with `Файл → Печать…`, the ribbon
editor, icon pack, test points and workspaces. Claims the program does not
support — a production package with a report, printing a report with layer
selection, a ribbon that ends at `Отчёты` — were removed rather than softened.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture; the audit itself is a scratch audit file (not committed).
Tests unchanged at 1346 (13 ignored); locale keys 2678;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.814 — The walkthrough moves inside the program, drawn by the painter

The first-run guide's twelve clips lived in a browser mockup: `design/help/index.html`
held roughly 1 700 lines of SVG and CSS, and the program's own Help window could not
show a single one of them. A video file has the same problem in a worse form — it grows
with resolution, blurs when the interface is scaled, and carries frames that disagree
with the program the moment a label moves. `windows/help_clips.rs` now owns a
`HelpClip` enum of twelve members (zoom, layers, select, measure, trace, trim, panel,
DFM, move, quick part, aperture, export), each with a 4.5–5.5 s duration, a caption key
and a pure `state(progress) -> ClipFrame`; the frame says which labels, counts, cursor
and status line are visible, and a separate `draw` module paints them into 360 × 220
points with the same egui painter as the board. Because the state is arithmetic, the
tests compare frames instead of pixels: every clip moves from start to end, progress
clamps and never goes backwards, the same progress gives the same frame, trim ends with
four pieces, panel with three holes and one fiducial, and export's count is twelve. The
pages gain one global `HelpUi::clips_paused` flag: a paused clip requests no repaint,
and a running one asks for the next frame only while the Help window is on screen.
Twelve topics map the clips exactly once — window: zoom and layers; camera: measure and
trace; edit: select, move, trim and quick part; apertures, panel, DFM and files take the
rest — while stencil, reports, origins, preferences, keys, limits and the start page stay
text and the still diagram.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No fixture.
Default tests 1356 (13 ignored); locale keys 2724; `xtask/style-baseline.txt` unchanged
and empty.


## 0.0.815 — The guide itself lives in the Help window

The audited guide existed as 795 lines of Markdown and as one intro, four or five
steps, a window table and a still picture per topic in the window, so a reader who
opened `Справка` could not learn the program from it. `windows/help_sections.rs` now
holds the guide as data: sixteen topics, fifty-nine named sections, each with a
heading, one or two body paragraphs, numbered steps, an optional check line, the
terms it introduces and at most one clip. The chapters of `docs/help-guide.md` map
onto the topics one to one, except selection and measuring, which share a page,
and troubleshooting, which needed a sixteenth topic; the group captions stay.
Every quoted label, menu path, number and status line is the guide's, re-checked
against the locale and the `format!` that prints it — the wheel pans and
`Ctrl`+wheel zooms, the layer row is toggled by a dot, the datum is `Правка →
Начало координат → Опорная точка…`, and the export dialog's mode sub-areas
replace the release package the program never had. Clips moved to the section they
demonstrate, the pause stays global, and the search now indexes every body, step,
check and term, so a word in a late paragraph finds its topic. A kittest renders
each page at 620 points and at the 520-point minimum: the whole text stays inside
the 414- and 330-point panes and the window does not widen.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1359 (13 ignored); locale keys 3320 (310 new per language,
12 stale keys removed); `xtask/style-baseline.txt` unchanged and empty.

## 0.0.816 — The About window is the finished brand

The owner chose the compact v3 mockup from `design/about/index.html`, and the
window now draws it: the wordmark at 60 % of the content width, one version line,
the author's monogram tile, two link rows with a copy button each, and a footer
holding the adapter and the lit-pixel check. `brand.rs` compiles the two finished
SVGs from `design/logo` into the binary, parses each tree once per thread with
`resvg` and rasterises the wordmark on demand; the shell keeps the texture beside
the pixel width and `pixels_per_point` that made it, so a frame that changes
nothing uploads nothing. The mark is also the viewport icon at 256 px, built from
the same artwork, and a build without it still starts with one logged line. The
window follows the shared size rule — 400 × 340 default, 360 × 320 minimum,
480 × 420 maximum, forced for two frames and remembered in `layout.json` under
`about` — and at the minimum width the descriptions drop and the adapter elides
with `…` instead of widening the frame.

`crates/app/build.rs` writes the short git hash and the commit's date as
`ETCHARION_GIT` and `ETCHARION_BUILT`, `unknown` when git is unavailable, and the
application passes both through `ViewOptions`; the About window prints
`Etcharion <version>` with `<hash> · <date> · <profile>` beside it. The two URLs
are constants beside the window, and the new `about-` keys exist in both locales.
Tests pin the 400 × 340 opening after two frames, the 360 × 320 frame that clips
the adapter without widening, the wordmark texture width, a 256 × 256 mark with
ink, a re-forced reopen, the displayed URLs and every key in both languages.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1367 (13 ignored); locale keys 3342 (11 new per language);
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.817 — Every glyph the interface quotes has a face to draw it

The About window showed an empty box where its copy button should be, and the
help text drew `Файл □ Открыть` between the words: the copy glyph was `⧉`
(U+29C9) and the menu path `→`, and neither Ubuntu Light nor Hack, the two faces
egui ships, has an arrow or that operator. `assets/SymbolsPlane-Regular.ttf` is a
30 KB subset of Noto Sans Mono covering arrows `U+2190–21FF`, operators
`U+2200–22FF`, `U+2300–23FF`, shapes `U+25A0–25FF`, symbols `U+2600–27BF` and
`U+2980–29FF`, installed after the icon face at the lowest priority so only a
missing glyph comes from it; the copy button now uses the icon face's
`U+F24D`. The regression is caught by a test that reads both locale files and
asks the six faces the interface falls back to whether each character has a
glyph, so the next translation with an arrow fails the gate instead of drawing a
box. The guide's backticked menu paths and field names are rendered in monospace
instead of printing the backticks.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1371 (13 ignored); locale keys 3342;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.818 — The twelve Help clips share one canvas and one grammar

All twelve clips now sit on the board background with the faint grid, a status
strip copied from the application's bar, a pointer with a soft halo, a ring on
every click and a two-finger mark where a right click is meant, so the set reads
as one piece of software instead of twelve diagrams. The three named faults are
gone: `Layers` keeps three equal rows, opens a dashed insertion slot and reorders
the board pane's stack with the dragged drill row, with the hidden silk dot drawn
hollow and struck through; `Panel` puts the bridge on the seam between two cells
with three 0.5 mm holes on 0.75 mm pitch, puts the fiducial on the far rail, and
gives every card row a value (`2 × 2`, gap `3.0`, rail `5.0`, fiducial `1`);
`Zoom` prints its percentage in a labelled card, keeps every trace anchored to
the board rectangle and ends the fit at 90 % instead of the 100 % it started at.
`Trim` splits both traces with a visible gap and keeps the crossing marks, and
the remaining clips were checked against the same rules: no text below 9.5 pt, no
bare label, no field without its value, and nothing outside the frame at 360 × 220
or 320 × 200. Twelve tests compare the frames at 0.3 and 0.6 with the cursor and
clock removed and fail if a clip draws the same picture twice.

The contact-sheet probe rendered every clip at 0.2, 0.5 and 0.8 into
`/tmp/clips/` through `egui_kittest` with the `snapshots` feature; it
was a temporary ignored test and is not part of the tree.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1382 (13 ignored); locale keys 3342;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.824 — The About block is one centred column

The author and the two links filled the whole window width while the wordmark
and the version were centred, so the composition leaned left. They are now one
column, `min(content, 300)` wide and centred by `block_offset`, which returns
half the leftover and never a negative margin, so a narrow window keeps its rows
at full width instead of pushing them off. The link badges use the icon face
(`U+F08E` external, `U+F004` heart) rather than `↗` and `♡`, which only rendered
because an emoji fallback happened to carry them, and the coverage test now
lists every icon constant.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1384 (13 ignored); locale keys 3342;
`xtask/style-baseline.txt` unchanged and empty.


## 0.0.819 — Help has one animation system, not two

The guide page carried its sections and clips and then, below them, the old
still picture and its caption from the previous design: two animation systems on
one page, the lower one static and wrong in the same ways the clips had been
fixed for. `windows/help_diagram.rs`, the `Diagram` enum, `HelpTopic::diagram`,
`HelpTopic::demo` and the sixteen `help-*-demo` captions are gone, the body no
longer allocates the 170-point still or its 2.4-second phase, and the fourteen
help keys nothing referenced any more went with them. A test fails if a
`-demo` key comes back.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1384 (13 ignored); locale keys 3282;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.820 — A dragged tab field is one undo step

The placed-tab fields in Panel mode wrote a `Commit::tabs` on every frame a
`DragValue` moved, so a 2.0 → 2.5 mm drag left dozens of undo steps and one
`Ctrl+Z` barely moved the value back. `widgets::DragField` now reads each
field's drag state: the value is still written through on every frame, while
`TabTool::field_edit_commit` keeps the specification from the press and returns
it once the pointer is released, so the release writes one step holding the
pre-drag value. A typed value and an arrow key have no drag and commit on their
own frame, and a chip or checkbox still commits at once; the lengths built
through `widgets::mm_drag` and the plain hole-count `DragValue` feed the same
reading. Tests drag one field across eight frames and expect one step whose
undo restores 2.0, then type 2.5 and press ArrowUp and expect one step each.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1386 (13 ignored); locale keys 3282;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.821 — A tab drag starts on the press that selects it

Picking a tab in Panel mode selected it on the release, so the first press on an
unselected tab could only select: the drag began on the next press, and moving
the pointer during the first gesture did nothing. `TabTool::begin_drag_at` now
picks the tab under the press and arms the drag when the hit is a hand-placed
tab, and `drag_tab` runs that before its selected-tab guard, so the same motion
moves it while the ghost, seam snapping and the single release commit stay as
they were. A click without motion still only selects and writes nothing, and a
generated bridge is selected but has no drag to arm. Tests press an unselected
tab, drag it to the next seam and see one move step, then click one without
motion and see the specification unchanged.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1388 (13 ignored); locale keys 3282;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.822 — About: the layout centres the rows, not an offset

The About body placed its 300-point column with `block_offset`, half the
leftover, but the visible rows were not the block: the author row stretched to
the block and left its group at the block's left edge, and each link row's copy
button sat right after the URL text instead of on the block's right edge. The
body now draws the rows in `top_down(Align::Center)` with `set_max_width(block)`,
the author row is allocated at its measured width so the tile and the last text
keep equal margins, and a link row reserves a fixed copy slot, takes its body
width with `set_min_width` and ends the button on the block's edge. `block_offset`
and its test are gone. Measured from the body's content rect at 400 × 340: the
author group was 42 pt from the left and 165 pt from the right, and the copy
buttons ended 79.9 and 85.0 pt from the right; now the author group is 103.7 and
104.1 pt from the edges and both buttons 42 pt. At 360 × 320 the same margins
are 83.7 and 84.1 pt for the author group and 22 pt for the buttons.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1414 (13 ignored); locale keys 3282;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.823 — A name from a file cannot choose a directory

A layer name comes from a Gerber `%LN` command or a project manifest, and it was
joined to the output directory verbatim, so `../../.ssh/authorized_keys` wrote
outside `-o` on `export`, `release` and a recipe `export` step. One sanitiser in
`crates/project/src/naming.rs` now keeps letters, digits, dot, dash and
underscore, removes leading dots and falls back to `layer` for a name of only
dots; `unique` adds `-2`, `-3`… before the extension instead of overwriting, and
the export, release and recipe writers all use it. ODB++ matrix names are file
data too, so `crates/odbpp/src/paths.rs` refuses a `STEP`/`LAYER` name with a
separator, drive colon, NUL, `.` or `..`, and canonicalises every resolved
member against the job root. Tests cover `../../../etc/passwd`, `..\..\x`,
`/abs/path`, `C:\x`, a name of only dots, a Unicode name, two names that
sanitise alike, and a matrix with a `..` step and a `..` layer.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1414 (13 ignored); locale keys 3282;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.825 — Undo restores the object, arc hints and nets included

`Snapshot::restore` rebuilt the record through `Layer::replace_object` with
kind, aperture, width and polarity only, and that call leaves `arc` at `None`,
so every move, rotate, mirror, cut, trim, oversize and width change rewrote an
arc-hinted edge as `G01` chords on export, and the undo wrote the `before`
snapshot through the same path and could not bring the hint back. The transform
now moves the hint's centre with the samples and flips its direction under a
mirror, and `restore` sets the hint after `replace_object`. Replay of a
structural commit re-added objects with `add_object_with_polarity`, which also
zeroes `attributes`, so a pour followed by `Ctrl+Z` stripped the `.N` net from
every object of the layer; replay now assigns the recorded attribute id beside
the hint. Tests move, re-width and trim an arc and compare points and hint after
the undo, and pour two nets through the `removed` path and check that both come
back.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1407 (13 ignored); locale keys 3282;
`xtask/style-baseline.txt` unchanged and empty.
## 0.0.826 — A number from a file cannot size work or overflow

A manifest `panel_spec` of 65 536 × 65 536 cells made `panel_cells` allocate one
box per cell and loop until the process died; `MAX_PANEL_CELLS` is 100 000 and
`measure`, called by both `panelize` and `panel_cells`, refuses above it with
`PanelError::TooManyCells { cells, max }`. Gerber `SR` and `AB` amplified objects
without a cap, so a 2 MB file could ask for 2e9; `MAX_OBJECTS` is 2 000 000,
`Parser::within_object_budget` checks the projected count before a copy, and the
total step-and-repeat copies rose to 1 000 000 so a 1 000 × 1 000 array of one
flash still builds (999 999 copies, 1 000 000 objects). The model's `Nm` `+`,
`-`, `+=`, `-=` and unary `-` now saturate, `polarity::inside` uses saturating
subtraction and the clear-aperture translation saturating addition, so a clear
flash at `i64::MIN` returns a result instead of panicking. Tests cover the
4 294 967 296-cell manifest, the 3-object × 1 000 × 1 000 repeat, the legitimate
million-object array, the shared block budget and the exact `%LPC*%` coordinate
from the audit.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1410 (13 ignored); locale keys 3282;
`xtask/style-baseline.txt` unchanged and empty.


## 0.0.830 — A refused edit leaves the board as it was

Three commands wrote while they were still checking. `set_net` assigned the
attribute inside the target loop, so a later object index that did not exist
returned `EditError::NoObject` after the earlier objects had been relabelled,
and no history step was ever pushed; the attributes are now built and checked
first and written in a second pass. The aperture scan inserted each replacement
before it had resolved every layer, so a finding that named a missing layer
left the earlier layers rewritten with no way back; it now snapshots every
layer before the first insert. Placing a via overwrote whatever `DrillTool` the
reused D-code already carried, so a via whose drill matched a component hole
relabelled every PTH of that size as a via and the undo restored only the
flashes; the tool is now checked before anything is written, a code that names a
different tool is refused by name (`EditError::DrillCodeConflict`), and the
tool's before and after state is part of the commit so a valid via undoes
cleanly. Tests compare the whole board after a refused net assignment and a
refused scan, and place a via onto a component drill tool and check that the
hole keeps its class and plating.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1410 (13 ignored); locale keys 3282;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.831 — A finished DFM run is stale over a board it never saw

`poll_jobs` cleared `ui.dfm.stale` whenever a DFM result arrived, so an edit made
while the worker ran was marked fresh by a report of the earlier board and the
findings of geometry that no longer existed read as current. The report now
keeps the `BoardKey` the job started from — identity, revision, component epoch
and a new stackup epoch — and staleness is the comparison of that key with the
board in front, so no landing result can clear a flag: a job that saw revision
_n_ stays stale once the revision moves. Component and part edits deliberately
leave the revision alone, so `SharedBoard::key` carries the component epoch
beside it and `edit_stackup` now moves its own epoch, which makes a part move
and a thickness change stale the same way. Tests start a check, edit, install
the finished report under the captured key and see it stale; a part move and a
stackup edit each mark the previous findings stale while the revision stays put.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1414 (13 ignored); locale keys 3282;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.832 — An edit no longer freezes the frame

`Shell::refresh_nets` and `Shell::rebuild` ran the connectivity extraction, the
pin report, `Scene::build`, `BoardGpu::new` and `PickIndex::build` inside the
click frame, so every edit, undo, layer move and drill-tool toggle froze the
window: 1 230 ms for the nets pass alone on the 0.0.772 fixture, 30–200 ms for
the scene and the index. Both now run in `crates/ui/src/refresh.rs` on
`crossbeam-channel` workers with an `Arc<Board>` snapshot, and the answer is
installed by `poll_refresh` when it is read. A worker serves the newest board
only: a newer request drops the older receiver and raises its stop flag, so an
answer about the board that just left cannot be installed, and a failed build
clears the old answers and says so on the status line. On a synthetic board
shaped like the working project (11 layers, 38 060 objects) the old edit path
measured 904.2 ms on the frame and 66.9 ms in release; handing the same work to
a worker measures 0.062 ms and 0.043 ms. The pass upload needs a device and is
not in the test, so the before figure is a lower bound.

Command: `cargo test -p etcharion-ui an_edit_measures -- --ignored --nocapture`
and the same with `--release`, no fixture; median of three. Also
`cargo fmt --all && cargo xtask check` (debug, default features). Default tests
1421 (14 ignored); locale keys 3288; `xtask/style-baseline.txt` unchanged and
empty.

## 0.0.833 — The Trim preview asks the index instead of walking the board

`trim_crossings` walked every object of every visible layer and every segment of
each on every frame while the second trim point followed the pointer; the audit
put it at 11–38 ms on a 32 000-object board. It now asks the pick index for the
line's own box, rejects a segment by its own box before the intersection test,
and keeps the same crossings: hits are sorted by layer and object, so the same
points come out in the same order and the preview draws the same circles. On a
synthetic dense board of 8 layers and 32 000 small objects, one line across the
field measures 5.781 → 0.3305 ms in debug and 1.364 → 0.0651 ms in release;
median of ten, and the test asserts both scans return the same list on the same
fixture.

Command: `cargo test -p etcharion-ui a_trim_line_measures -- --ignored
--nocapture`, and the same with `--release`; no fixture. Also `cargo fmt --all &&
cargo xtask check` (debug, default features). Default tests 1423 (15 ignored);
locale keys 3288; `xtask/style-baseline.txt` unchanged and empty.

## 0.0.834 — The dock's tables build only the rows in view

The aperture table, the nets table, the findings tab and the DFM window drew
every row they held inside a `ScrollArea`, every frame: an egui grid builds the
rows it is given, clipped or not. Each now asks the existing `band()` for the
visible range and draws one leading and one trailing spacer, so the scroll
extent, the order and the row content are unchanged and a frame builds tens of
rows instead of thousands. The findings tab flattens its groups and the open
group's members into one row list before banding, because a rule with thousands
of members was the part that grew. On a 5 000-row table drawn as the dock draws
one (checkbox, code, shape name, use count) a harness frame measured 79.781 →
0.408 ms in debug and 53.534 → 0.296 ms in release; a test pins the band's
range for a 5 000-row list at the top, halfway down and past the end.

Command: `cargo test -p etcharion-ui a_long_table_measures -- --ignored
--nocapture`, and the same with `--release`; no fixture, egui_kittest at
420 × 700. Also `cargo fmt --all && cargo xtask check` (debug, default
features). Default tests 1424 (16 ignored); locale keys 3288;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.835 — The D-code labels stop re-uploading on every pan frame

The anchors were queried from the exact viewport on every frame, and the label
buffer key hashed the whole anchor list, so every pan frame found a different set
and re-created a 0.6–2 MB buffer: the audit measured 16.2 ms of query and sort on
2 000 accepted anchors. `crates/ui/src/label_cache.rs` now queries the viewport
grown by a quarter and snapped outward to that growth, so a pan inside one cell
asks the index nothing, and the buffer key is the anchor set with the zoom and
the display scale, never the camera's centre. On a dense pad field (80 × 160
flashes, 2 000 accepted anchors) twenty frames of a slow pan measured 20.774 →
0.0004 ms per frame in debug and 2.993 → 0.0001 ms in release, with the upload
falling from 1 500 KiB on every frame to 1 500 KiB once, and one query instead of
twenty. Invalidation is tested per input: a board edit (identity and revision), a
zoom (the scale, which sets the glyph box), a layer toggle (the visible flags) and
a hidden drill tool (a fingerprint of the dock's hidden codes) each re-query;
a pan inside a cell does not.

Command: `cargo test -p etcharion-ui a_pan_measures -- --ignored --nocapture`,
and the same with `--release`; no fixture. The render crate pins the key itself:
a pan keeps it, a zoom and a display-scale change do not. Also `cargo fmt --all
&& cargo xtask check` (debug, default features). Default tests 1431 (17
ignored); locale keys 3288; `xtask/style-baseline.txt` unchanged and empty.

## 0.0.836 — The pad stack draws a round pad as a circle, not as sixty-four points

The audit put `paint_padstack` at 0.4–1 ms per frame on 4 000 drill objects with
300 ring `Vec`s, and the first measurement here did not reproduce that: walking
the drill layers cost 0.08 ms in debug on 8 192 objects, and the pick index that
the audit suggested cost 1.39 ms for the same box (query 0.55, sort 0.77 on
1 254 hits) and 0.056 ms against 0.0056 ms in release. The index is therefore
refused with its number and a test that pins it (`the_index_query_costs_more_
than_the_drill_walk`). The real cost was the drawing: every ring was cached in
nanometres and converted to screen point by point, sixty-four points per round
pad, and every frame built two hole lists. The stack now keeps its holes in one
reused buffer and `PadOutlines` stores a round pad as its radius, drawn with the
circle primitive; other shapes keep their rings, cached in millimetres relative
to the hole. One frame of 300 holes measured 1.0252 → 0.1777 ms in debug and
0.2905 → 0.0162 ms in release.

Command: `cargo test -p etcharion-ui three_hundred_holes_measure_the_pad_stack_
frame -- --ignored --nocapture`, and the same with `--release`; median of twenty,
no fixture. A test pins that a round pad is cached as a circle and a rectangle
keeps its rings, and another that the stack finds the same holes as the old walk
in three boxes. Also `cargo fmt --all && cargo xtask check` (debug, default
features). Default tests 1434 (19 ignored); locale keys 3288;
`xtask/style-baseline.txt` unchanged and empty.

## 0.0.837 — A file cannot name a temporary path or a customer

The release audit's leak group had three live findings. A zip ODB++ job was
unpacked into `etcharion-odb-<pid>-<name>` and a print job into
`etcharion-print-<pid>.pdf`, so a local user could plant a symlink or a directory
at either predictable path; both now carry a clock component and a process
serial, and the print file is opened with `create_new`. The owner's board stems,
the five private `/home/…/Work/…` paths and the fixture stems in tests became
`board-A`…`board-D` and neutral paths across the tracked docs and test names.
A Gerber `%SF`/`%LS` scale that is not positive and finite is refused, and a
decimal offset too large for an `i64` is dropped instead of silently saturated.
The matrix-name escape (1.2) and the tracked `report.csv` (1.9) were already
fixed by `16f3833` and `f278dd2`; the audit's path check and the untracking are
present, so no change was made for them.

Command: `cargo fmt --all && cargo xtask check`. No measurement; the change is a
name and a bound, not a timing.

## 0.0.838 — A point index and an archive member cannot alias

`GraphicObject` and `HoleRange` kept point and hole indices in `u32`, so a layer
past 4.29e9 points wrapped a range and an object read its neighbour's geometry;
they are `usize` now, matching the buffers they index. The project archive reader
also accepted a member that declared more bytes than it yielded, because only
`written > limit` was refused; a short member is now an `Archive` error that
names the declared and the actual size. Both are bounds checks on file data, not
timings.

Command: `cargo fmt --all && cargo xtask check`.

## 0.0.839 — A refused edit speaks the interface language, and a card has a name

The audit's i18n/a11y group had four live findings. Seven status-line sites
printed `EditError`'s English `Display`, so a Russian interface explained a
refused cut in English; `EditError::key`/`args` now name a Fluent message and
`Shell::edit_error_text` formats it, with a test that walks every variant in both
locales. The Russian prose used decimal commas for measurements the live fields
print with a point (`0,0254`, `0,1`, `0,05`, `0,2`, the panel feature numbers), so
those strings and `docs/help-guide.md` now use a point. The five export format
cards were painted rectangles with no role or name; each is an accessible
`RadioButton` labelled with its format, and a kittest asks the accessibility tree
for all five. The aperture `‹`/`›` buttons are named `aperture-code-prev`/`next`
instead of announcing a glyph.

Command: `cargo fmt --all && cargo xtask check`. Locale keys and the tests that
read them are the check; no timing.

## 0.0.840 — Delete does the same thing from the menu and the key

The audit's consistency group had two findings. `Delete` acted on the selection
from the keyboard but `Edit → Delete` armed a tool that waited for clicks, while
the item displayed the `Delete` hint; both now call `Shell::delete_current`, so
with a selection they delete it and with none the key stays the no-op it was, and
Panel mode arms its tab tool from either one. `Ctrl+R` was already consistent:
the Panel branch calls `rotate_selected_tab`, which arms `PanelTool::Rotate`
rather than turning a stale tab, so nothing changed for C2.

Command: `cargo fmt --all && cargo xtask check`. No measurement.

## 0.0.841 — The drill and net rows stop formatting themselves every frame

Two perf-audit leftovers survived the worker, table, label and pad-stack commits.
The drill tab built `T{code}`, the diameter, the plating/hole/kind names and a
lowercased search haystack for every tool on every frame; `DrillRow` now carries
`label`, `size`, the three localised names and `search`, built once in
`DrillRows::refresh`, whose key gained the interface language. The nets table
lowercased three cells per row on every frame it was open; `ops::Report` gained a
`search` vector built with the report, so the filter is one `contains` per row.
The frame no longer formats a row; the cold build pays it once. The pad-stack
index and the overlay walk were left as measured/refused by 0.0.836 and 0.0.832.

Command: `cargo fmt --all && cargo xtask check`; the ignored drill benchmark and
the report tests cover the rows.

## 0.0.842 — The shell, panel and automation pages describe the program again

The documentation-truth group had six live findings. `docs/shell.md` still called
export CLI-only, though File → Export opens the five-card dialog with per-layer
selection and a destination browser; it also had no Component mode (parts live in
the Parts window), a keys table that listed unbound `Shift+R`/`X`/`Y` and omitted
`Ctrl+Z`/`Ctrl+U`, and a closing line that said opening a board uses a native
dialog. Those are now the dialog's real coverage, the Parts window, the bindings
from `shortcuts/bindings.rs`, and no native picker. The same page gained the DFM
staleness rule, the Help → About window and the export/About facts this week's
commits added. `docs/automation.md` said `--dry-run` validated a recipe; it ran
nothing, so `job::dry_step` now resolves the profile, the pour layer and the panel
cell cap without writing and tests each refusal. `docs/formats/gerber.md` said arcs
become `G01`, which is only true for an unhinted arc; `docs/panelization.md` now
states `MAX_PANEL_CELLS`. `cargo xtask check-links` stays green.

Command: `cargo fmt --all && cargo xtask check`.

## 0.0.843 — The Windows release starts without a console

`crates/app/src/main.rs` carried no subsystem attribute, so every Windows build
was a console program and a release launch flashed a terminal before the
window. The crate now sets `windows_subsystem = "windows"` only when
`debug_assertions` is off: a release exe has no console, a debug exe keeps one
so `cargo run` and the headless commands still print. The attribute is inert on
other platforms.

Command: `cargo fmt --all && cargo xtask check`. No measurement.

## 0.0.844 — The Windows exe no longer needs the Visual C++ redistributable

The released exe imported `VCRUNTIME140.dll` and the `api-ms-win-crt-*`
forwarders, so the Windows loader would kill it on a clean machine before
`main` ran. `.cargo/config.toml` now sets `-C target-feature=+crt-static` for
`x86_64-pc-windows-msvc`, `build.sh` repeats the flag (an environment
`RUSTFLAGS` hides target rustflags) and refuses to package an exe that still
imports the dynamic runtime. The same build asks wgpu for
`VULKAN | DX12` and ranks an adapter's backend before its device type, so a
Vulkan adapter is preferred and DX12 does not need `dxcompiler.dll` on a clean
machine; the no-adapter message names the missing driver or Vulkan runtime.

Command: `cargo xwin build --release --target x86_64-pc-windows-msvc -p
etcharion-app`. The exe went from 20 805 120 bytes with `VCRUNTIME140.dll` to
20 993 536 bytes with no `VCRUNTIME`/`MSVCP`/`api-ms-win-crt` import.

## 0.0.845 — A Windows launch that dies leaves a startup log

A GUI launch has no console, and a clean-system death left the owner with a
terminal that flashed or nothing at all. `crates/ui/src/startup.rs` now opens
and truncates `%LOCALAPPDATA%\etcharion\startup.log` (or
`$XDG_STATE_HOME/etcharion/startup.log` / `~/.local/state/etcharion/startup.log`)
before anything can fail, writes version, executable, working directory, locale,
config, every enumerated adapter with its backend, font installation, window
creation, and each early-return error with its `source` chain; `main` installs a
panic hook that writes and flushes before the default hook, which survives
`panic = "abort"`. The `view` command and its load hook log the same failures
they print to stderr, and `docs/windows.md` says the log is the first thing to
read.

Command: `cargo fmt --all && cargo xtask check`, plus
`target/debug/etcharion-app view /no/such/file` with a temporary `HOME`, whose
log ends at `view: load: cannot read ...`.

## 0.0.846 — A Windows file dialog can leave the drive it opened on

`crates/ui/src/browser.rs` walked with `Path::parent()`, which returns `None`
at a drive root, so `C:\` had no up step and no other volume was reachable.
Windows now probes `A:` through `Z:` with `is_dir` (no new dependency) and the
up button at a volume root opens that list; `Home` still goes to
`%USERPROFILE%`, a click shows the drive, and the breadcrumb names `C:\`
instead of `/`. The probe and the up decision are pure functions
(`drive_roots`, `up_target`) with a test that supplies the letters, so no real
drive is needed. Unix keeps its old parent walk behind `cfg(not(windows))`.

Command: `cargo fmt --all && cargo xtask check`; the browser test and a
`cargo xwin check --target x86_64-pc-windows-msvc -p etcharion-ui` compile the
Windows branch.

## 0.0.847 — A file name is a path, not a string

The audit found no conversion that drops valid UTF-8: `source::probe` already
used `to_string_lossy`, and `PathBuf` was kept from `read_dir` through the
browser click. The lossy points were the `to_str()` fallbacks in
`crates/app/src/cli/load.rs` (ODB++, IPC-2581, DXF stems, `parse_one` and
`document_name`), which turn a name Windows can represent into `"layer"` for an
unpaired surrogate, and `save_name` (`crates/ui/src/files.rs`), whose
`is_ascii_alphanumeric` filter turned every Cyrillic board title into `board`.
The loaders now take `to_string_lossy` for the name only and keep the `Path`
for the read; `save_name` keeps any Unicode alphanumeric and still maps
separators to `-`; the recent list stays `String` because JSON cannot carry a
non-UTF-8 path, and it is display-only.

Command: `cargo test -p etcharion-app non_ascii_file_names_are_read`; it writes
`плата.gbr`, `Плата 1.gbr`, `top – копия.gbr` and `схема (2).drl` into one
folder and expects all four layers by name.

## 0.0.848 — The portable zip is the same program, with nothing beside it

The portable payload was `Etcharion.exe` plus `README.txt`; the installer
staged the same two files and added `install.cmd`/`uninstall.cmd`, which the exe
never reads. No icon, font, config seed or DLL sits beside the exe, so the
installer-only scripts are the whole difference and no missing sibling explains
the silent death. The cause was the loader: with `vcruntime140=n` under wine the
old exe printed `err:module:import_dll Library VCRUNTIME140.dll ... not found`
and exited with status `c0000135` before `main`. The static-CRT build now runs
from a fresh `%APPDATA%` and a directory with a space in its name with every
`vcruntime`/`msvcp`/`api-ms-win-crt` override switched off.

`build.sh` now deletes both staging folders before staging and refuses a
portable payload without the exe or README; `README.txt` and `docs/windows.md`
say that a downloaded zip carries the Mark of the Web and may be blocked
silently. New artefacts: exe 21 013 504 bytes, portable zip 9 177 453 bytes,
setup 7 070 598 bytes; the exe reports subsystem `Windows GUI` and imports no
`VCRUNTIME`/`MSVCP`/`api-ms-win-crt`.

Command: `packaging/windows/build.sh`, then unzip to
`/tmp/portable-final` and run under wine 11 with a fresh `APPDATA`,
`LOCALAPPDATA` and `WINEDLLOVERRIDES` for the CRT.

## 0.0.849 — Mounted filesystems are places in the file dialog

On Linux the browser could only walk up from `$HOME` to `/`: the Windows drive
list added in 0.0.846 had no Unix counterpart, so a mounted stick or a second
disk was reachable only by typing its path. `crates/ui/src/places.rs` now parses
`/proc/mounts` (falling back to `/etc/mtab`) into one `Volume` model with the
Windows drive probe, keeps the real filesystems a person can use, unescapes
`\040`/`\011`/`\134` in mount points, drops pseudo filesystems, snap mounts,
repeated mount points and bind mounts, and names removable media by its last
component. The places list shows `Home`, `/` and those volumes with the drive
glyph and the device/filesystem on hover; up from a volume root returns to the
list. An unreadable or empty table leaves `Home` and `/`, and the parser is pure
so the tests use synthetic tables.

Command: `cargo fmt --all && cargo xtask check`.

## 0.0.861 — The panels open at the width the owner works at

A fresh layout opened both sides narrower than the working one did: the left
panel at 300 points and the right at 336, while the owner's own layout had
settled at 430 and 400. `LEFT_WIDTH` and `RIGHT_WIDTH` are the opening widths
now, and the splitter test reads them instead of the literal 324 and 360 it
carried, so the geometry assertion follows the default rather than a number
copied from one. A layout already saved keeps its own widths; only a first run
or a reset sees the new pair.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests 1391 (13 ignored); locale keys unchanged;
`xtask/style-baseline.txt` empty.

## 0.0.862 — The startup log test no longer reads the checkout path

The truncation test searched the whole log for `one`, and the log records the
working directory, so the same code passed in a clone under
`Projects/Etcharion` and failed in `/tmp/clean-clone`. The test now
strips the `[+N ms]` prefix from each line and compares whole messages: the
first message, the absence of the previous launch's message and of the `one`
note, and the full `window: outer: device lost` chain. A temporary log folder
is still created and owned by the test; the checkout's own path no longer
enters an assertion.

Command: `cargo fmt --all && cargo xtask check` (debug, default features), then
the test binary run from `/tmp/one-checkout`. No fixture.

## 0.0.863 — The i18n crate depends only on what it uses

`crates/i18n/Cargo.toml` listed `fluent` beside `fluent-bundle`, but the code
builds `FluentBundle` from `fluent_bundle` and never names the `fluent` crate;
`cargo machete crates/i18n` reported it as unused. The entry is gone, so
`Cargo.lock` no longer carries the crate, and the README lists the three
remaining dependencies.

The gate now really runs machete when it is installed. Cargo passes its
`CARGO_PKG_*` variables to the `xtask` binary, and `cargo machete` read
`CARGO_PKG_NAME` as its own identity: the `--version` probe then treated
`machete` and `--version` as directories and failed, so `check` printed
"skipped". `run_cargo` removes that one variable, which describes the binary
that is running rather than the command it launches.

Command: `cargo machete crates/i18n` and `cargo fmt --all && cargo xtask check`
(debug, default features), the latter with `cargo machete` 0.9.2 installed and
actually executed. No fixture.

## 0.0.864 — A build with an external target directory is found

`xtask legacy` and both `conformance` runs that need the app looked in
`target/debug/etcharion-app`, and `packaging/windows/build.sh` looked in
`target/x86_64-pc-windows-msvc/release/`, so a build with `CARGO_TARGET_DIR`
set reported "build the app first" while the binary existed. `xtask::target_dir`
now resolves `CARGO_TARGET_DIR` (a relative value against the workspace root)
and falls back to `<root>/target`; legacy, `conformance --local` and
`conformance --external` all build the binary path from it, and the Windows
script resolves the same directory from its environment before checking the exe.

Command: `cargo build -p etcharion-app` with
`CARGO_TARGET_DIR=/tmp/etcharion-target-proof`, then
`CARGO_TARGET_DIR=… cargo xtask legacy` (3 fixtures, 4 files byte-identical)
and `CARGO_TARGET_DIR=… cargo xtask conformance --check` (64 cases, 2 known
gaps). No fixture. `bash -n packaging/windows/build.sh` syntax check.

## 0.0.865 — `--version` and `-V` print the build version

The owner and the audit typed `etcharion-app --version`, which fell through to
the headless command table, printed the usage and exited 2; only the bare word
`version` existed. `command_of` now maps `version`, `--version` and `-V` to
`Command::Version`, and the usage line names all three. The CLI test asserts
each spelling against `Command::Version`, so a future rename cannot leave one
of them routing to the command table.

The README, `docs/shell.md`, `docs/windows.md` and `packaging/windows/README.txt`
were checked for promised flags: they name `version`, `--help` and
`gpu-probe --list`, all of which the program accepts, so no text needed
correcting.

Command: `cargo fmt --all && cargo xtask check` (debug, default features), then
`target/debug/etcharion-app --version`, `-V` and `version`. No fixture.

## 0.0.866 — The pages describe the program that ships

The front page still required Linux and native Vulkan and listed a feature set
that stopped before the two Trim modes, the Help window, About, the volume list
and the Windows build. It now names both platforms, the DX12 fallback, the Linux
build packages and the startup log, links the Windows and icon pages, and says
the detailed guide is Russian-only. `docs/shell.md` named the pre-0.0.861 panel
widths (300 and 336 instead of 430 and 400) and still described a still diagram
that 0.0.819 removed. `TRADEMARK.md` said the logo was outside the GPL while the
files are GPL-3.0-or-later, the assets README promised a per-icon drop-in
although the loader reads one `icons.zip`, the package README said Vulkan only,
and `docs/README.md` omitted the DFM guide, the first-run guide and the
robustness queue. `ETCHARION_LANG=de` no longer exits with `unsupported locale`:
the override goes through `language_of`, so an unknown value opens in English as
the front page promises.

Command: `cargo fmt --all && cargo xtask check` (debug, default features) and
`cargo xtask check-links` (48 pages, 60 links). No fixture.

## 0.0.867 — CI promises match the workflow, and the tree has a privacy gate

`AGENTS.md` promised a bench job that writes `docs/benchmarks.md` and fails on a
budget, which no job does, said `cargo xtask check` was exactly the `lint` job,
and named `.pdf`/`.zip` anywhere in the tree although `conformance --check` reads
only `standards/` and `conformance/`. The paragraph now lists what the workflow
runs: lint and test on push and PR, conformance on push and PR, KiCad on PR and
weekly, legacy and snapshots on push and PR, a Windows `cargo xwin check` on PR,
a cheap hygiene job, a weekly bench that uploads criterion without comparing
budgets, and a manual `fuzz-campaign` workflow for the long run before a release.
`docs/benchmarks.md` says the owner records the numbers, and `deny.toml` checks
the Windows graph as well as the Linux one.

The new `cargo xtask check-public` reads `git ls-files`, refuses `docs/ops.md`,
`fixtures-private/`, planning and mockup paths and `*.internal.md`, scans text
for absolute home paths on Linux and macOS and for the private scratch directory,
outside the synthetic `/home/ann` and `/home/user` test values, and keeps archives and files above 1 MiB to an
explicit allowlist. The hygiene job also fails when a change touches one of the
private path families, the portable NSIS path left `build.sh`, and the historical
scratch paths in the metrics log and roadmap now use `/tmp/...` without the
private folder name.

Command: `cargo xtask check-public` (803 tracked files) and
`cargo fmt --all && cargo xtask check` with `cargo deny` reading both graphs. No
fixture.

## 0.0.868 — The Windows version comes from one file

`build.sh` read the workspace version for the file names and the README, but the
resource script and the installer repeated `0.0.1` in the version block, the
copyright string was the licence identifier, and `packaging/README.md` printed
`0.0.1` in its examples. The resource script is now a template with
`@VERSION@`/`@VERSION_COMMA@`, rendered from `Cargo.toml` into the work folder
before `llvm-rc`; the NSIS script takes `VIProductVersion` from `${VERSION}`, and
both version blocks name the copyright holder and the licence. `cliff.toml`
gained the `build` commit family and lost its stage bound, and the Unreleased
section of `CHANGELOG.md` now carries the last twenty commits, including the
Windows installer, the licence payload, the roadmap repair and the snapshot
rename.

Command: `bash -n packaging/windows/build.sh`, a dry `sed` render of
`etcharion.rc` with `VERSION=0.0.1` (no placeholder left) and
`cargo fmt --all && cargo xtask check`. No fixture.

## 0.0.869 — The remaining counts match the tree

`AGENTS.md` still promised two screenshot baselines while the snapshots feature
has four (mode chips, the finding group, the 3D view from above and from below),
and its documentation tree omitted the first-run guide, the icon pack, the
robustness queue and the Windows page. `docs/shell.md` said the Help page mapping
was one chapter to one topic except for selection and measuring, while the code
also folds editing, drawing and parts into one topic, keeps DFM and reports
apart, and has four shell pages of its own. Both pages now list what the modules
and the snapshot directory actually contain.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture.

## 0.0.870 — A suspend that ends in a black window leaves a log

The owner's report is a whole-window black rectangle after a Wayland suspend,
with panels and menus gone too, so the egui pass is not presented. Reading the
pinned crates separates the surface from the device: `egui-wgpu` 0.36.2 maps
`Lost` to a fresh `Instance::create_surface(window)` on the next paint
(`winit.rs:141-168`, `winit.rs:516-524`), so a lost surface is handled, while
neither eframe 0.36.2 nor `egui-wgpu` reads `device.lost`; wgpu 30 exposes it
only as `Device::set_device_lost_callback` (`wgpu-30.0.1/src/api/device.rs:681-687`).
The suspected cause is therefore a Vulkan device lost during suspend, with a
surface-loop failure as the alternative; the log now says which.

Added: `crates/ui/src/gpu_watch.rs` (surface policy replacing the default with
the same mapping plus a timestamped line, device-lost callback, focus and
occlusion transitions, frame-gap resume, watchdog), the pure recovery machine
in `crates/ui/src/recovery.rs`, a label-key `Option` so a rebuilt `BoardGpu`
always uploads its labels, the device-lost overlay, `View → Rebuild GPU
resources` / `Ctrl+Shift+G`, and the documentation in `render.md` and
`windows.md`. A real device loss cannot be repaired in-process: eframe 0.36.2
has no device replacement, so the panel says restart and the log is the
artifact when even that cannot be presented.

Command: `cargo fmt --all && cargo xtask check` (debug, default features), and
`cargo test -p etcharion-ui -p etcharion-render -p etcharion-i18n`. No fixture:
the suspend cannot be produced on this host, so the evidence is the state
machine tests and the log lines, not a measurement.

## 0.0.871 — DFM starts with the user's profile, not ours

The owner removed the built-in profiles: a fresh install has none, and the first
profile comes from a fabricator's published capability table rather than from a
guess. `Profile::built_in`, `Profile::available`, the embedded JLCPCB and Rezonit
documents and the CLI identifier lookup are gone. `dfm`, `accept` and `release`
take `--profile <file>` and name the app store and the explicit JSON file when a
profile cannot be found, while the DFM window starts with nothing selected and
says how to create one. The Rezonit template is embedded as data, not as a
profile: three service levels, four foil thicknesses, and rows only the engine
can read are resolved at creation; paste wall, board size and the microvia range
stay unset with «не задано — DFM не проверяет» because the table does not publish
them. Every created value records its template, level and foil, or «задано
вручную» after an edit. The profile also carries IPC class 1–3, suggested from
the level and printed in the report header. The conformance fixtures moved to
`conformance/profiles/` because they are explicit inputs, not shipped profiles.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture: the stage changes profile data and UI flow, so the evidence is the
creation, empty-profile, deletion, CLI-refusal, IPC-range and report-header
tests, not a measurement.

## 0.0.872 — A form a fabricator can fill in

A user with no profile had nowhere to start: the one bundled template is a single
shop's table, and DFM checks only what a shop promises. `docs/fabricator-template.md`
is the form to send: copper, holes, mask, silkscreen, paste, board and panel
limits, each with a unit and a column per service level and per copper foil,
plus the three questions that matter most — which IPC class they assume, what
they reject most often, and where their capability table lives. The last section
shows the minimum JSON profile and says that an omitted key means "not checked",
never "unlimited". README links it beside the DFM guide; the page promises no
command that does not exist.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Default tests unchanged; locale keys unchanged; `check-links` green
(49 pages, 69 links); `xtask/style-baseline.txt` empty.

## 0.0.873 — The engine checks what the template promises

Stage 2 of the profile work: the Rezonit rows that stage 1 copied but no rule
read now have rules. `via.diameter` judges only holes the drill file marks as
vias, `copper.pth_clearance` measures inner-layer copper against plated holes,
`copper.npth_clearance` measures every copper layer against non-plated holes,
and `copper.scored_edge` applies 0.400 mm instead of the routed 0.250 mm when a
`V-Cut` layer marks a scored job. `copper_to_edge_nm` now comes from the routed
row, not the scoring row. Every new finding names its measurement, its limit and
the value's source (template with level and foil, IPC standard, note and class
marked secondary, or manual). IPC-7525B fills a **ratio**, not the wall:
`paste_area_ratio_min` is 0.66 for every class and `paste.area_ratio` measures it
at the stencil thickness from the stencil settings, reporting an unknown
thickness instead of assuming one; `paste_wall_nm` stays empty. IPC-2226A supplies
the 0.75:1 microvia aspect, and the rule reports that a hole's layer span is
unknown rather than using the board thickness; land sizes and the laser range
are left out. IPC-6012 class 3 adds a 0.050/0.025 mm annular floor only where the
template is silent. The four text parameters are reported as unchecked because
the model carries no text metrics, and voltage-based spacing waits for a per-net
voltage. `Report` carries the template name, level and foil, and `to_markdown`
prints them beside the IPC class. The conformance Rezonit profile follows the
same table.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture: the stage changes limits and rules, so the evidence is the firing and
silent cases for each new rule, the per-class fallback, the refill and
unchecked-list tests, not a measurement.

## 0.0.874 — The profile page says where every number came from

The DFM profile window is now sectioned by provenance instead of one flat grid:
the template heading names the level and the foil, the IPC heading names the
editions and the class (and marks them secondary), manual edits have their own
section, and «не проверяется» collects the unset and unmeasurable rows with a
reason — «задаёт фабрика» for the board size, «модель не несёт размер текста»
for the four text parameters, and the ratio-versus-wall note for
`paste_wall_nm`. Editing a value records `Manual` and moves it. Changing the
class calls `Profile::refill_ipc`, which rewrites only `IPC-…`-sourced rows and
clears a class-3 annular floor when the new class no longer cites it; a template
row and a manual edit are untouched. The DFM window header prints the profile,
the template, the level and the IPC class, and the DFM job copies the stencil
thickness from the stencil settings so `paste.area_ratio` can measure. An empty
profile created from the form now receives its IPC fallbacks at creation.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture: the stage is interface and provenance, so the evidence is the section,
heading, manual-move and unchecked-reason tests plus the refill tests, not a
measurement.

## 0.0.875 — A typed coordinate moves the pointer once

The owner's touchpad made the cursor jump up and down while a finger was held
over the board. The X/Y card wrote the pointer's position into its two fields
before drawing them, and a `DragValue` change there was read as an edit: `goto`
asked for a warp on every frame the pointer moved, the warp moved the pointer,
the compositor reported the new position, and the readout asked again. The card
now separates its own write from an operator edit, the camera follows a drag or
a typed figure while it is held, and exactly one warp is asked for on commit
(Enter, drag release or focus loss). `WarpGate` refuses a warp while a button is
down, drops a refused request instead of queueing it, ignores the two frames a
helper's move is arriving, and switches the helper off for the session after two
non-arrivals. The `wlrctl`/`ydotool` helper is opt-in (Preferences → Input,
default off); every decision, helper answer and landing is written to the
startup log.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture: the evidence is the state-machine tests (button down, one warp per
edit, ten frames of canvas hover with zero warps, one warp on release, the
setting off never calling the stubbed runner, two non-arrivals disabling the
helper) and the owner's startup log, not a measurement.

## 0.0.876 — The panel jitter gets a trace, not a guess

After the one-warp fix the pointer was steady over the board but still jumped
over either side panel while a touchpad was touched, with no change in frame
time and the helper off. The panel code contains no `goto` and no
`CursorPosition`, so the next step is evidence. `ETCHARION_POINTER_LOG=1` now
writes one line per frame to the startup log: frame number, position, delta,
whether the pointer is over the canvas, the layer or named panel under it, the
button state, the gate's armed/edit/pending/quiet/misses/disabled memory and the
action it took; every `CursorPosition` command this process sends is logged with
the decision that asked for it. `ETCHARION_NO_POINTER_WARP=1` refuses the gate,
the portable viewport command and the helper in one switch. The source audit
finds that egui never sends `CursorGrab` or `CursorPosition`, eframe only uses
`set_cursor_hittest` for mouse passthrough, and winit's Wayland
`set_cursor_position` requires a locked grab that nothing creates; the panel
hover audit finds tooltip overlay areas and the scroll bar's visual hover width,
neither of which reallocates panel content.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture: the evidence is the switch and flag tests, the gate test that the hard
switch drops the request without reaching the stub helper, and the owner's
startup log, not a measurement.

## 0.0.877 — An idle window draws nothing

The end of a frame asked for another one unconditionally, so an untouched window
presented at 60 fps and pinned a core. That request is gone; egui repaints on
input by itself, and every animation or wait now asks where it lives: the help
clips every 16 ms while running, the load and write cards and their spinners
every 100 ms, the scene and net workers every 50 ms, the About copy confirmation
after its second, a pointer warp on commit and through its two quiet frames, and
the panel-tab drag after the state it applied. `--frames N` asks for each of its
first N−1 frames and closes on N. The GPU watchdog used to wake an idle window
after thirty seconds and that frame was then read as a suspend/resume, rebuilding
the board pass for nothing; it now wakes only when the last frame still owed one,
and a frame gap is a suspend only in that case.

| Idle window, release, 1920×1080, no board | Before | After |
|---|---:|---:|
| CPU (`/proc/<pid>/stat` over 10 s) | 17.9 % | 0.3 % |
| Frames in ten idle seconds (`ETCHARION_POINTER_LOG=1`) | 600 | 0 |

Command: `cargo build --release -p etcharion-app`, then one idle launch per row.
The frame count is the delta of `pointer: frame` lines in a fresh
`XDG_STATE_HOME` log between +10 s and +20 s after launch; the same launch with
the log off measures `/proc/<pid>/stat` over the same ten seconds. No fixture:
the empty stage is the subject. The tests are the kittest idle frame, the help
clip request and the `--frames 3` run (`crates/ui/src/frame_end_tests.rs`,
`crates/ui/src/windows/help_clips/tests.rs`).

## 0.0.878 — a pour touch is a short only when both nets are known

`copper.pour_spacing` reported 12 findings at 0.0000 mm on a 2 × 2 panel of a
368-net, 38 063-object board with the Rezonit advanced profile at 18 µm foil.
Eight were pads that the connectivity pass left without a net where they cross
a pour boundary; they are copper the pour already owns, not a second net. Four
were genuine 0.1 µm overlaps between a signal trace and a region of another
net, and remain. A finding now points at the copper edge where the pair meets,
not at the object's first vertex.

| Rule | Before | After |
|---|---:|---:|
| `copper.pour_spacing` | 12 | 4 |

Command: `cargo run -p etcharion-app -- dfm <panel> --profile <advanced-18µm>`.
Fixture: the owner's 2 × 2 panel, not in the repository. The four remaining
sites are the two long fanout traces in each of the two rows, where the stroke
edge crosses a neighbouring region by 0.1 µm.

## 0.0.879 — the mask allowance is a minimum

Recreating the profile from the advanced row wrote 0.025 mm into both mask
fields, so every opening wider than the nominal was a "larger" warning, and
0.0249 against 0.025 was reported without a rounding allowance. The template now
fills only the minimum, the maximum stays unset, and both comparisons allow
2 µm. On the same panel `mask.expansion` fell from 1462 findings to 216: every
remaining one is a negative expansion or at least 2.1 µm under the minimum. A
stage-1 profile keeps its stored maximum; the rule recognises the
template-sourced mirror and treats it as unset rather than silently rewriting
the profile.

| Rule | Before | After |
|---|---:|---:|
| `mask.expansion` | 1462 | 216 |

Command: `cargo run -p etcharion-app -- dfm <panel> --profile <advanced-18µm>`.
Fixture: the owner's 2 × 2 panel, not in the repository.

## 0.0.880 — clearance is between nets; a touch is a short

`copper.spacing` and `mask.copper` were judging a pad and the trace it belongs
to as two nets: the extractor joins centreline contact, the rules measure the
stroked copper, and a 157 nm rounding gap left the pad without a net. On the
owner's 368-net, 38 000-object panel with the custom profile, the spacing row
carried 298 sites at 0.0002 mm and the mask rule 242 at 0.0000 mm. Copper is now
grouped per layer before either rule runs: same group or same single net is a
connection, more than one net in a group is one `copper.short` naming both nets,
and a group with no net earns one info line instead of an error. The grouping
allowance is 2 µm, the same as the mask expansion; a known different-net pair at
0.5 µm is therefore a short, not a spacing figure, because the copper is already
joined at the precision the artwork can express. The mask rule uses the same
groups: an opening whose exposed pad is in the neighbour's group is the purpose
of the opening, and only copper in another group is too close.

| Rule | Before | After |
|---|---:|---:|
| `copper.spacing` | 1 row, 298 sites, worst 157 nm | 1 row, 176 sites, worst 19.956 µm |
| `copper.short` | not a rule (4 touches were `copper.pour_spacing`) | 28 groups |
| `copper.pour_spacing` | 4 | 0 |
| `mask.trace_clearance` → `mask.copper` | 2 rows, 242 sites, worst 154 nm | 1 row, 64 sites, worst 35 µm |
| `copper.unattributed` | not a rule | 4 info rows |

Command: `./target/release/etcharion-app dfm <panel> --profile <custom>`.
Fixture: the owner's 2 × 2 panel, not in the repository. The remaining spacing
sites are known different nets at 19.956 µm or more against a 100 µm limit; the
28 shorts are groups where copper outlines overlap across different extracted
nets, each naming the pair; the four info rows each stand for two objects the
extractor left without a net. No row is left at 0.0002 mm.

## 0.0.883 — the copper selection is visible on a pour

A selection was only four hairlines around the object's bounding box, painted by
`refresh_overlay` in `crates/ui/src/canvas/paint.rs` and stroked by
`overlay_half_width` at `selection_px` (default 1.5, adjustable down to 0.5).
The box followed the copper edge, had no fill, and on a pour of the same hue it
read as nothing; at a fit zoom a trace's box was under a pixel. The same tint
and accent rim the finding uses now marks the selected copper itself, with an
outline at least 1.5 pt wide at every scale, and the overlay preference may make
the bbox wider but never thinner.

| Check | Result |
|---|---|
| Selected trace at a 4 pt/mm fit zoom | tint and 2 pt rim painted |
| Preference at 0.5 pt | overlay stroke still 1.5 pt |

Command: `cargo test -p etcharion-ui object_marks`. Fixture: one synthetic trace
in the module's tests.

## 0.0.882 — a finding shows the copper it compared

A row names a rule, layer, measured value, limit and position; the position alone
did not say which two pieces of copper produced the number. On the owner's panel
a trace that ended 0.02 mm short of a pad looked like a point over a pour, and
the workaround was to make every layer translucent. Locating a finding now asks
the pick index for copper within the finding's limit — capped at 1 mm around the
site and around both ends of `a_nm`/`b_nm` — marks each object with an accent
rim at least 1.5 pt wide and a light tint, and lists the first five in the card
as kind, D-code or width, absolute centre and `.N` net. The query is
display-time and read-only: a stale report indexes nothing, a hidden layer yields
nothing but the card says the layer is hidden, and Escape drops the mark.

| Check | Result |
|---|---|
| Objects at the site | 1 |
| Objects 5 mm away | 0 |
| Card rows for eight nearby objects | 5, plus «…и ещё 3» |
| Hidden finding layer | camera target kept, card names the hidden layer |

Command: `cargo test -p etcharion-ui object_marks`. Fixture: synthetic traces in
the module's tests; no real board data.

## 0.0.881 — a short needs an imported net

The net names gave the bug away: `copper.short` said "between nets #64 and
#135" and "between #1, #4, #32, #149, #300, #301". Those numbers are the
extractor's own, and it joins centre lines only, so a pad and the trace it sits
on, or a pour and the fragments inside it, arrive with separate numbers. One
conductor therefore looked like a six-net short. The netlist now says where its
ids came from: `Nets: 368 extracted` in the header. Extracted nets emit no
`copper.short` at all; their 28 disagreeing groups collapse into one
`copper.junctions` info row carrying the count and the advice to connect a
netlist. Clearance still runs between distinct connectivity groups, which is
what the 176 sites are.

| Rule | Before | After |
|---|---:|---:|
| `copper.short` | 28 rows, 28 groups | 0 |
| `copper.junctions` | not a rule | 1 info row, 28 junctions |
| `copper.spacing` | 1 row, 176 sites, worst 19.956 µm | 1 row, 176 sites, worst 19.956 µm |
| `mask.copper` | 1 row, 64 sites, worst 35 µm | 1 row, 64 sites, worst 35 µm |
| `copper.unattributed` | 4 info rows, 8 objects | 4 info rows, 8 objects |
| `mask.expansion` | 216 | 216 |
| Report total | 250 findings: 29 error, 217 warning, 4 info | 223 findings: 1 error, 217 warning, 5 info |

Command: `./target/release/etcharion-app dfm <panel> --profile <custom>`, then
the JSON report grouped by rule. Fixture: the owner's 2 × 2 panel, not in the
repository; profile: spacing 0.1 mm, mask-to-copper 0.075 mm. Nothing else moved:
the 176 spacing sites and the 64 mask sites are between distinct groups, and the
four unattributed rows still name the copper the extractor left out.

## 0.0.886 — What is not a defect, in the DFM guide

The owner, not a board designer by trade, could not tell which findings were
real: two mask values, forty-nine clearances and a page of assembly warnings look
alike in a list. The guide gains a section that separates geometry that is
merely unusual from copper that reaches another net: off-centre pad entry,
one-conductor touch, mask allowances the fabricator compensates in CAM (as
KiCad's manual says plainly) and absent assembly data are not defects; different
nets closer than the profile, touching different nets, narrow traces, small
rings, out-of-range drills and vias, and aspect above the limit are. The rule of
thumb is one line: geometry can be unusual and legal, a net that reaches another
net cannot.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture. Docs only; tests unchanged; `check-links` green.

## 0.0.887 — A rule and a layer, waived once

The owner had 216 mask warnings and 212 assembly warnings on one panel and no
way to accept them except one row at a time. A rule row now offers a waive menu:
one entry accepts the rule on one layer, another on every layer, and both ask
for the reason a single finding asks for. The stored entry is one rule waiver,
not 216 single ones, and carries the profile so it cannot silence the same rule
under different limits. The header reads `49 errors · 429 warnings · 216 waived`,
a waived rule stays in the checklist dimmed with its count and a `waived: 216`
line that has its own un-waive, and the clear button removes both kinds after one
confirmation. Files written with single-finding waivers still load, and
`cargo test -p etcharion-dfm` covers layer-only, every-layer, profile and
un-waive matching.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture; the matching tests build synthetic reports. `check-links` green.

## 0.0.888 — A pad's ring is a closed ring

A trace landing on the corner of a rotated pad was reported as 19.956 µm of
clearance. The pad's ring was rotated correctly; the distance loop cut it with
`windows(2)`, which drops the edge from the ring's last point back to its first.
On a rotated rectangle that missing edge is a diagonal, so a trace crossing it
measured to the opposite side of the pad and the stroke radius left a phantom
gap. `shape.rs` and the `mask.web` helper now close flash and region rings, and
two tests cover a trace crossing the closing edge (silent) and a genuine 20 µm
gap beside it (reported).

| Rule | Before | After |
|---|---:|---:|
| `copper.spacing` | 1 row, 176 sites, 19.956–98.901 µm | 0 |
| `mask.copper` | 1 row, 64 sites, 35.000–67.329 µm | 0 |
| `copper.junctions` | 1 info row, 28 junctions | 1 info row, 36 junctions |
| `copper.unattributed` | 4 info rows, 8 objects | 8 info rows, 24 objects |
| `mask.expansion` | 216 | 228 |
| Report total | 435 findings | 449 findings |

All 176 spacing sites and all 64 mask sites were the missing edge: every one was
a trace crossing a rotated pad's closing edge, so the true gap is zero. The
junction and unattributed counts rise because those pads now join their traces in
one connectivity group, which is the same contact seen by the group pass.
`mask.expansion` moves where a mask edge now measures to the true pad edge.

Command: `./target/release/etcharion-app dfm <panel> --profile <custom>`, then
the JSON report grouped by rule. Fixture: the owner's 2 × 2 panel, not in the
repository; profile: spacing 0.1 mm, mask-to-copper 0.075 mm.

## 0.0.889 — A finding carries its layer index

The DFM card used to resolve a finding's layer by an exact, case-sensitive name.
`assembly.missing` wrote `format!("{:?}", component.side)` — `Top` — while the
board names its copper `top` and its parts layer `Top parts`, so the name matched
nothing and `layer_shown` treated "unknown" as "hidden". `Finding` now carries the
board layer index where the rule has it; component and board rules carry no layer
at all and the card says so, while a stale name-only report falls back to a
case-insensitive match and an unknown name is "missing", not "hidden".

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture; the tests build synthetic boards with `top`, a case-different name and a
removed layer. `check-links` green.

## 0.0.890 — A mask opening matches its pad, not a trace

`best_match` ranked the copper under a mask opening by bounding-box area, so a
trace crossing the opening could beat the pad: its long thin box has about the
same area. On the owner's 2 × 2 panel a 2.5 × 0.25 mm trace over a
1.55 × 0.40 mm opening measured −0.5025 mm, and most of the 228 negative or
under-minimum rows were the trace's long side rather than the mask. The rule now
requires one outline to contain the other, prefers a flash over a trace or
region, then takes the smallest per-side difference; a clear-polarity object is
skipped because it is a hole in the film, not an opening. A negative expansion
keeps its warning but says a mask-defined pad is intentional.

| Rule | Before | After |
|---|---:|---:|
| `mask.expansion` | 228 findings, −0.583 to +0.0229 mm | 24 findings, −0.370/−0.360 mm |
| Report total | 449 findings | 245 findings |

The 24 that remain are four windows over each of the HFCN-2275/LFCN-1700 ground
paddles (`F200`, `F201`) and two per `F202`: the mask opening is 0.360–0.370 mm
smaller per side than the 8.01 × 1.49 mm or 1.47 × 3.88 mm copper paddle, a
mask-defined RF ground. They are real design choices, not a polarity or rotation
error, and can be waived with that reason.

Command: `./target/release/etcharion-app dfm <panel> --profile <custom> --json`.
Fixture: the owner's 2 × 2 panel, not in the repository; profile: mask expansion
minimum 0.025 mm, maximum unset.

## 0.0.891 — Customer folders stay out of the interface

The recent lists, the browser history, the startup log and `layout.json` could
all name a folder the owner keeps outside the repositories. `--no-recent` now
stops a session from recording any path, and `ETCHARION_PRIVATE_ROOTS` drops
every path equal to or under a listed folder from the lists, the history and
every layout write; a stale entry from an earlier run is removed as the layout
is read. The comparison walks path components, so a sibling that only shares a
prefix is unaffected, and the status line and log say "a private job" instead
of the path. This is not a security boundary: file system permissions still
decide who may read a folder.

Command: `cargo fmt --all && cargo xtask check` (debug, default features). No
fixture; the tests build invented paths under `/tmp` and `C:\`, including a
sibling with a common prefix, and assert on the produced status and log strings.

## 0.0.892 — A via keeps its flashed pad and its ring

An ODB++ symbol dimension is a whole micrometre, but a millimetre value that
passed through mils arrives with sub-micrometre digits: a 0.5 mm pad is
`r499.999`. The reader kept the fraction, so the pad was 499 999 nm and a
0.2 mm drill left a 149 999 nm ring against the 150 000 nm limit. On a customer
10-copper-layer job with 2 546 drill hits the annular rule reported 1 171 errors:
1 162 were that one nanometre and 9 were genuine zero rings. The symbol
dimension is now rounded to the micrometre the format declares, and a hole with
no copper at its centre reports the new `drill.no_pad` instead of being skipped
or read as a zero-width ring.

| Rule | Before | After |
|---|---:|---:|
| `drill.annular_ring` | 1 171 | 9 |
| `drill.no_pad` | not reported | 0 |

The 9 that remain all measure 0.000 mm: seven on `SIGNAL_LAYER_1` and two on
`TOP_LAYER`, where the flashed pad has the drill's diameter by design. The
IPC-2581 export of the same design reports 13 annular findings, including these
holes, so the remainder is a real property of the board rather than lost
copper. A checked via now reads 0.500 mm pad over a 0.200 mm drill, a 0.150 mm
ring.

Command: `./target/debug/etcharion-app dfm <job> --profile conformance/profiles/rezonit.json --json`.
Fixture: a customer job read only for the measurement, not in the repository.

## 0.0.893 — An ODB++ job names its nets

The ODB++ reader takes the job's own `eda/data` netlist: each net lists the
features it owns as `FID C <layer> <feature>`, where the feature number is the
record's position in that layer's features file. The reader keeps that position
while it builds the layer and writes the name into the object's `.N` attribute.
A feature the file names with two different nets is left unattributed and counted
once, rather than given whichever name came last; the load summary prints that
count.

On the customer ten-copper-layer job the DFM header changes from
`Nets: 233 extracted` to `Nets: 634 imported`. The imported names expose 5 041
clearance sites (236 before) that the extractor had joined into one conductor
through the pour it sat in. No `copper.short` appears in either run.

Command: `target/debug/etcharion-app dfm <job> --profile conformance/profiles/rezonit.json --json`.
Fixture: a customer ODB++ job read only for the measurement, not in the repository.

## 0.0.894 — An IPC-2581 document names its copper

The IPC-2581 reader now keeps the net scope an element sits in. A `Set net`
wraps layer features and a `PadStack net` wraps a component's pads; while either
is open the reader gives every pad, line, polyline, arc and region it builds the
innermost name as its `.N` attribute. `No Net`, an empty name and `$NONE$` are
not names. A nested scope that contradicts its parent is counted once and the
innermost name is kept; the load summary prints that count. Pads collected
outside a `LayerFeature` are named after the layer merge, so their attributes
stay in the layer's pool.

On the customer document the DFM header changes from `Nets: 223 extracted` to
`Nets: 634 imported`. With names the clearance pass exposes 5 452 sites (244
before) that the extractor had merged through containing pours, and no
`copper.short` appears in either run.

Command: `target/debug/etcharion-app dfm <document> --profile conformance/profiles/rezonit.json --json`.
Fixture: a customer IPC-2581 document read only for the measurement, not in the repository.

## 0.0.895 — DFM uses the names the file states

`etcharion_dfm::imported_nets` turns the `.N` names a board's copper objects
carry into the map the rules take, with one id per distinct name and
`NetSource::Imported`; the CLI and the UI's DFM job try it first and fall back to
the extractor only when no copper object names a net. The header therefore says
`Nets: 634 imported`, `Nets: N extracted` or `Nets: not checked` according to
what the run actually had.

| Source | Net header | Rows | Instances | `copper.short` | `copper.spacing` sites | `copper.pour_spacing` |
|---|---|---:|---:|---:|---:|---:|
| ODB++ before | 233 extracted | 8 670 | 12 369 | 0 | 236 | 1 |
| ODB++ after | 634 imported | 9 149 | 19 868 | 0 | 5 041 | 24 |
| IPC-2581 before | 223 extracted | 8 665 | 12 347 | 0 | 244 | 1 |
| IPC-2581 after | 634 imported | 8 693 | 17 901 | 0 | 5 452 | 24 |

The clearance growth is the extractor's containing-pour join disappearing: a pad
inside a pour's clearance hole used to share the pour's extracted id and its gap
was silenced. With names the pad and the pour are different nets, so the gap is
measured. The extractor's `copper.junctions` info row (36 in ODB++, 31 in
IPC-2581) becomes silent, and the ODB++ job gains 2 357 `copper.unattributed`
objects whose features the file itself leaves unnamed. No new `copper.short`
appears in either run.

Command: `target/debug/etcharion-app dfm <job> --profile conformance/profiles/rezonit.json --json`.
Fixture: the same customer ODB++ job and IPC-2581 document, read only for the measurement, not in the repository.

## 0.0.896 — A measurement at the minimum is the minimum

A Gerber coordinate is a 100 nm grid, and a clearance is the difference of two
rounded points, so a conductor drawn to the profile's 0.100 mm spacing can
measure 99 999 nm and was reported against the same 0.100 mm limit. Every
minimum comparison now goes through one helper: `CLEARANCE_TOLERANCE_NM` is
1 000 nm, ten times the grid and below a fabrication step, and a value within it
of the limit meets the limit. Maximum comparisons stay exact.

| What | Before | After |
|---|---:|---:|
| `copper.spacing` sites | 2 449 | 250 |
| Sites within 1 µm of the limit | 2 199 | 0 |
| Smallest measured among remaining | — | 94 367 nm |

The 250 that remain are all at least 2 258 nm short: 247 sit in a 9.1 µm cluster,
one measures 96 406 nm, one 97 742 nm and one 94 367 nm. None is rounding at the
limit, so the clearance rule still reports the real gaps.

Command: `target/debug/etcharion-app dfm <document> --profile <profile> --json`.
Fixture: a customer IPC-2581 document read only for the measurement, not in the repository.

## 0.0.897 — a Gerber object net is imported

`%TO.N` now reaches the `.N` attribute of every object created while the
attribute is in force, regions included; `%TD*%` clears the set (or one named
entry), the first comma-separated field is the name, and a malformed `TO`
command is skipped into `ParseStats::attribute_errors`. The DFM treats a Gerber
with any named copper as `Imported`, names both nets in a short, and reports
each unnamed conductor as `copper.unattributed` with its object count.

| Fixture | Header | Nets | `copper.short` | Unnamed objects |
|---|---|---:|---:|---:|
| synthetic Gerber: ALPHA pad + line, BETA pad + line touching it, a region on GAMMA, one unnamed pad | `Nets: 3 imported` | 3 | 1 | 1 |
| the same copper without `%TO.N` | `extracted` | — | 0 | — |
| customer Gerber set, 30 files, read only | `Nets: 1 669 extracted` | 1 669 | — | — |

Command: `cargo test -p etcharion-app gerber_net_attributes -- --nocapture`;
the customer set was read with `etcharion-app dfm <folder> --profile
conformance/profiles/rezonit.json --json` and reported 8 784 findings.
`grep -rl '%TO\.N'` found 0 of its 30 files carrying the attribute, so the
header and counts are the same before and after this stage.

## 0.0.898 — a resume that cannot be seen restarts the process

A resume is detected by the frame gap alone: 60 s or more, measured as the
larger of the monotonic and the wall-clock interval. The monotonic clock is
still running before the sleep and small after it on Linux, so the wall clock
is the half that sees the machine was away; 59 s stays an ordinary frame.

After the one rebuild (`recover: rebuilt`) the shell decides whether to stay
or start again. The table is pure and tested: an unmodified board reopens from
its path, a dirty board is written to `recovery-<unix-seconds>.etchio` beside
the startup log and the child opens that, an empty window stays, and a process
started with `ETCHARION_RECOVERED=1` only rebuilds. The relaunch attempts one
child and never a second.

| Case | Decision |
|---|---|
| 59 s gap | no resume |
| 61 s gap | resume, one rebuild |
| board unmodified, saved path | relaunch on the path |
| board dirty, saved path | recovery copy, relaunch on it |
| board opened from sources, never saved | recovery copy, relaunch on it |
| empty window | rebuild only |
| modal typing over a dirty board with no path | rebuild only and `renderer restarted` |
| second resume in the recovered process | rebuild only |

The present result is not observable: eframe 0.36.2 ignores the result of
`paint_and_update_textures`, and `egui-wgpu` reports only non-`Success`
acquisitions. A stale compositor buffer therefore cannot be confirmed or
cleared from inside the process, which is why the restart is the answer rather
than a larger in-process retry.

Command: `cargo test -p etcharion-ui --lib relaunch recovery`.
Fixture: a one-flash Gerber source written into a temporary recovery archive and
read back through `etcharion_project::read`; no customer data.

## 0.0.899 — the relaunch waits for the compositor

The first resume recovery spawned its child immediately after the 60 s gap.
On the owner's machine that child was black too: the compositor was not ready
in the first seconds after wake, and the one-attempt guard then left no
automatic way out. The delay is the fix, not a longer retry: the child is now
prepared at resume and spawned only after the window has focus and the frame
clock has counted 4 s since the resume.

| Case | Decision |
|---|---|
| resume + 3 s, focused | `relaunch: waiting for the compositor` |
| resume + 5 s, focused and visible | spawn, `relaunch: <reason> <delay>` |
| child, no focus for 10 s | one more spawn |
| child, second resume ≥60 s | one more spawn |
| third process in the same suspend | `relaunch: blocked two relaunches for this suspend` |
| empty board | `relaunch: blocked no board is open` |
| dirty modal entry with no save path | blocked, status `renderer restarted` |
| View → Restart the renderer | always spawns, `relaunch: manual` |

The child carries `ETCHARION_RECOVERED=<unix-seconds>`; a small
`relaunch.count` beside the layout keys the head-count by that timestamp, so the
parent and the child are the only automatic attempts. The manual action skips
the count by construction, still writes a dirty board to
`recovery-<unix-seconds>.etchio` first, and prints its path through the same
privacy filter.

Command: `cargo test -p etcharion-ui --lib relaunch shortcuts`.
Fixture: the one-flash Gerber recovery archive from 0.0.898, written and read
back in a temporary folder; no customer data.

## 0.0.900 — a resume is clock skew, not silence

The 0.0.899 detector took the larger of the wall-clock and monotonic gaps, so
a window left in the background for ten minutes looked exactly like a suspend:
no frames are drawn while it is idle, and the next frame saw a ten-minute gap
on both clocks. It restarted itself on return.

The predicate is now `wall_gap - monotonic_gap >= 60 s`, and neither gap alone
is enough. On Linux `CLOCK_MONOTONIC` stops during suspend while the wall clock
continues, so only a suspended interval separates them; ten minutes of idle
leave both clocks at ten minutes.

| Case | Wall | Monotonic | `resume:` | Relaunch |
|---|---:|---:|---|---|
| background idle, 10 min | 600 s | 600 s | none | none |
| suspend, 10 min asleep + 3 s awake | 600 s | 3 s | `gap 600 s (monotonic 3 s)` | after 4 s and focus |
| suspend, 60 s asleep | 60 s | 0 s | yes | after 4 s and focus |
| suspend while unfocused | 600 s | 3 s | yes | only after focus |

The real resume line carries both numbers, so a false positive can be told
apart from a real suspend without guessing. `CLOCK_BOOTTIME` is not used:
`etcharion-ui` has no direct `libc`, and `Instant` is the monotonic clock the
frame already keeps.

Command: `cargo test -p etcharion-ui --lib recovery relaunch`.
Fixture: none; the predicate is pure and the recovery-file fixture is the one
from 0.0.898, written and read in a temporary folder.

## 0.0.901 — An IPC-D-356A netlist names a Gerber set

`etcharion_dfm::d356` reads the fabricator's test report: `317` and `327`
records, the access code, `N/C`, both line endings and Latin-1 or UTF-8 names.
`apply_netlist` gives each record's pad the net name when the flash contains the
point within 5 µm; `A00` searches every copper layer, `A01` the first and `A10`
the last, so a side-specific point cannot name the opposite side. A pad already
named differently keeps the artwork's name and is one `netlist.conflict` row.

On a customer Gerber set and the test report that came with it, read only for
the measurement and not in the repository, the header moves from
`Nets: 1 669 extracted` to `Nets: 634 imported (netlist)`. All 5 694 records
name a pad: 381 are `N/C`, 5 313 carry a net, 0 are unmatched, 2 585 report
more than one containing pad, 0 conflict and 0 are malformed.

| Run | Header | Rows | Instances | `copper.spacing` sites | Unattributed objects | `copper.short` |
|---|---|---:|---:|---:|---:|---:|
| Gerber set before | 1 669 extracted | 8 784 | 14 737 | 2 564 | 40 | 0 |
| Gerber set with the netlist | 634 imported (netlist) | 20 038 | 42 219 | 6 084 | 23 695 | 0 |
| ODB++ job, same profile | 634 imported | 14 580 | 24 919 | 4 787 | 7 788 | 0 |

The net count and the absence of shorts agree. The finding counts do not: the
Gerber folder carries six copper layers and no NC drill, while the ODB++ job
carries ten copper layers plus its drill and names every feature, not only the
pads a test point lands on. The ODB++ job therefore attributes far more copper
and measures fewer clearances between it.

Command: `target/debug/etcharion-app dfm <folder> --profile
conformance/profiles/rezonit.json --netlist <report> --json`.
Fixture: a customer Gerber set and its IPC-D-356A test report, read only for the
measurement, not in the repository.

## 0.0.902 — A netlist name reaches the copper that touches its pad

`apply_netlist` now propagates names through the connectivity groups the DFM
already builds. A group with one name gives it to every pad, trace, arc and
region in the conductor; a group with several netlist names remains one
`copper.short`; a single artwork name meeting a netlist name becomes one
`netlist.conflict` that keeps the artwork's name and names both. A through-hole
record names its pad on every copper layer. A negative plane is skipped: its
flash is a clearance opening, not copper, and naming it produced 303 phantom
shorts on the plane layers before the polarity check.

The header becomes `Nets: N imported (netlist, propagated)`. On a customer
Gerber folder and its test report, read only and not in the repository:

| Run | Header | Rows | Instances | `copper.spacing` | Unattributed objects | `copper.short` |
|---|---|---:|---:|---:|---:|---:|
| pads only | 634 imported (netlist) | 20 038 | 42 219 | 6 084 | 23 695 | 0 |
| names propagated | 634 imported (netlist, propagated) | 14 659 | 26 223 | 5 996 | 7 788 | 0 |
| ODB++ job | 634 imported | 14 580 | 24 919 | 4 787 | 7 788 | 0 |

Propagation named 10 848 further objects. The 387 positive-layer conductors
left unnamed are 381 flashes and 6 regions — unused pads, mounting rings, logos
and test coupons the probe report never names. The remaining 7 401 unattributed
objects are the four negative plane layers, whose drawn flashes are clearances
rather than copper.

Unattributed objects and `copper.pour_spacing` now agree with ODB++ exactly. The
spacing difference is the four inner signal layers: 757/729/1124/913 sites on
G1–G4 against 519/436/772/587 in ODB++, while both outer layers and all four
planes match. Those inner traces reach their test point through the drill stack;
the Gerber folder carries no NC drill and propagation is per layer, so they stay
in separate same-net groups, whereas ODB++ gives every feature the netlist name
directly.

Command: `target/debug/etcharion-app dfm <folder> --profile
conformance/profiles/rezonit.json --netlist <report> --json`.
Fixture: a customer Gerber set and its IPC-D-356A test report, read only for the
measurement, not in the repository.

## 0.0.903 — The DFM panel attaches the netlist the CLI already reads

The window now reaches the same reader: the DFM panel's netlist row attaches an
IPC-D-356A file, names it without its folder, and refuses a file whose head does
not carry the format. Attaching re-runs an open report; removing it returns the
next run to extracted connectivity. The file is parsed beside the board and
applied to a copy, so no archive field changes and a saved project keeps only
the board.

Command: `cargo test -p etcharion-ui --lib netlist_ui`.
Fixture: a synthetic three-pad board and a three-net IPC-D-356A text written to
a temporary folder; no customer data.

Result: the attached run prints `Nets: 3 imported (netlist, propagated)` with
one propagated trace and three matched pads; after `Убрать` the same board prints
`Nets: 3 extracted`. One candidate in a folder is attached, two are refused and
left in the picker, and a text file without the header returns the reader's
`not an IPC-D-356 file` message.

## 0.0.904 — Conductor spacing follows the IPC-2221B voltage column

`cargo test -p etcharion-dfm ipc2221`, debug test profile. Fixture: a synthetic
board with two 0.2 mm traces whose copper edges are 0.050 mm apart, one copper
layer, run with no mask, with a covering mask and with one mask opening; no
customer data.

| Voltage | Condition | Column used | Limit |
|---:|---|---|---:|
| 0 V | B4 (default) | profile only | 0.150 mm |
| 48 V | B1, inner | B1 | 0.100 mm |
| 48 V | B2, bare outer | B2 | 0.600 mm |
| 48 V | B4, masked outer | B4 | 0.130 mm |
| 48 V | mask opening over one trace | B2 | 0.600 mm |
| 325 V | B2 | B2 | 2.500 mm |
| 1000 V | B2 | B2 | 5.000 mm |
| 1000 V | B4 | B4 | 2.325 mm (0.80 + 0.00305 × 500) |

Twelve tests pass. The Markdown header prints
`Spacing: profile 0.150 · IPC-2221B 2.50 (B2, 325 V)` when the voltage limit is
the tighter one, and prints no `Spacing:` line when the profile's 0.150 mm is
stricter.

The 1000 V B4 row is the table's 0.80 mm plus 1.525 mm. Using 2.50 mm as the
base would give 4.025 mm, but 2.50 mm is the B2 500 V row; Table 6-1's B4 row
is 0.80 mm, so 2.325 mm is the value the table states.

## 0.0.905 — A pair's spacing follows the two nets' voltages

Command: `cargo test -p etcharion-dfm ipc2221`, debug test profile.
Fixture: the existing synthetic 0.05 mm two-trace board, now with `.N` names and
`Board::net_voltages`; no customer data.

| Net A | Net B | Difference | Column | Limit |
|---:|---:|---:|---|---:|
| 240 V | absent (ground) | 240 V | B2, bare outer | 1.250 mm |
| 240 V | 235 V | 5 V | B2, bare outer | 0.100 mm |
| 240 V | unknown | 240 V | B2, bare outer | 1.250 mm |
| absent | absent, profile 240 V | 240 V | B2, bare outer | 1.250 mm |
| 240 V pour | absent (ground) | 240 V | B2, bare outer | 1.250 mm |

Five new DFM tests pass, the model sets and refuses values, the project archive
round-trips the map and refuses a zero on read, ops undo restores the previous
map, and the UI test shows the DFM key moving after one `set_net_voltage`.

## 0.0.906 — The derived microvia span costs 63 ms for 2 000 vias

Command: `cargo test -p etcharion-dfm --lib two_thousand_vias -- --nocapture`,
debug test profile. Fixture: a synthetic four-copper-layer board with a pad on
every layer under each of 2 001 vias (2 000 added plus the helper's own), a
35 µm copper / 100 µm dielectric stackup; no customer data.

Result: `microvia span for 2 000 vias: 62.7 ms` from the index build and the
exact-coordinate lookups. The 5 µm R-tree search runs only when a pad is not
exactly on the hit. The index is built once per DFM run, which already works on
a board snapshot; no second cache keyed by revision is kept.

## 0.0.907 — an annular ring is judged against its own layer's limit

Command: `cargo test -p etcharion-dfm --lib annular`, debug test profile.
Fixture: synthetic four-copper-layer and two-layer boards with a 0.30 mm drill
and circular pads at one point; IPC class-3 limits 0.050 mm external and
0.025 mm internal; no customer data.

| Board | Ring | Layer | Result |
|---|---:|---|---|
| four copper layers | 0.030 mm | outer | error, limit 0.050 mm |
| four copper layers | 0.030 mm | inner | silent, limit 0.025 mm |
| four copper layers | 0.020 mm | inner | error, limit 0.025 mm |
| four copper layers | 0.060 outer, 0.020 inner | inner | one error, limit 0.025 mm |
| two copper layers | 0.030 mm | top and bottom | errors at 0.050 mm |

Seven new tests pass, including one that `resolve` leaves both annular fields
untouched. `Profile::resolve` no longer rewrites `annular_nm`, so an
outer 0.030 mm ring can no longer pass on a board whose inner limit is
0.025 mm. The IPC-6012 class-3 fallback already filled the two fields
differently (0.050 / 0.025) and needed no change.

## 0.0.908 — a dielectric row is judged against the class floor

Command: `cargo test -p etcharion-dfm --lib stackup`, debug test profile.
Fixture: synthetic two-copper-row stackups with one 35 µm copper row on each
side and a single dielectric row at 0, 0.060, 0.065, 0.066, 0.080 or 0.090 mm;
IPC-6012F limit 0.065 mm unless the profile raises it; no customer data.

| Row | Limit | Result |
|---:|---:|---|
| 0.060 mm | 0.065 mm | error, measured 0.060 mm, pair L1–L2 |
| 0.065 mm | 0.065 mm | silent |
| 0.066 mm | 0.065 mm | silent |
| 0.080 mm | 0.090 mm, raised field | error, measured 0.080 mm |
| missing stackup | 0.065 mm | info, `stackup has no dielectric thicknesses` |
| zero-thickness row | 0.065 mm | info, `stackup has no dielectric thicknesses` |

Seven new tests pass. A missing `dielectric_min_nm` deserialises to 0.065 mm for
class 2 and 3 and to zero for class 1; a template-created class-2 or class-3
profile gets the same value from the IPC-6012F fallback with a `(secondary)`
provenance string. A pre-2024 drawing keeps 0.090 mm only when the user raises
the field.

## 0.0.909 — a derived microvia span is checked against NCAB's land guideline

Command: `cargo test -p etcharion-dfm --lib microvia`, debug test profile.
Fixture: synthetic four-copper-layer boards with a circular capture pad on L1
and a target pad on L3 at one point, a via-marked drill, and a 35 µm copper /
100 µm dielectric stackup; no customer data.

| Measured | Field | Guideline | Result |
|---|---:|---:|---|
| capture 0.300 mm | `microvia_capture_min_nm` | 0.325 mm | error, measured 0.300 mm |
| capture 0.350 mm | `microvia_capture_min_nm` | 0.325 mm | silent |
| target 0.300 mm | `microvia_target_min_nm` | 0.325 mm | error, measured 0.300 mm |
| target 0.350 mm | `microvia_target_min_nm` | 0.325 mm | silent |
| drill 0.120 mm | `microvia_diameter_max_nm` | 0.100 mm | error, measured 0.120 mm |
| drill 0.120 mm | range unset | — | silent |
| two holes, no span | `microvia_capture_min_nm` | 0.325 mm | one info row, count 2 |

Six new rule tests and one provenance test pass. The values are NCAB's HDI
guideline, one fabricator's class-dependent advice, not IPC; a template row
records `NCAB, class N` and a hand edit records `manual`. The land rule reads
the pad diameter of the outermost and innermost layer of the span derivation
from 0.0.906, and a non-circular land is skipped rather than guessed.

## 0.0.910 — no template is compiled into the DFM library

Command: `cargo test -p etcharion-dfm --lib`, debug test profile.
Fixture: `docs/templates/rezonit.json`, read from disk by the tests; no customer
data.

`Template::rezonit`, `Template::all` and the `include_str!` of
`crates/dfm/templates/rezonit.json` are gone. A template is read with
`Template::read(path)` and validated by `Template::from_json`, which ignores
unknown keys, accepts absent rows, requires `id`, `name` and a non-blank
`source`, and names the row and field for a zero or duplicate foil, a negative
or non-finite level value, an unknown unit or an empty `values` array. The
example now lives at `docs/templates/rezonit.json`, unchanged including its
`source` and 2026-11-26 retrieval date.

Eight test binaries in the crate now get the template by reading that file. Four
new tests pin: no template without a file; the example imports with its rows,
source and date; a blank `source` is refused by name; a zero foil and a negative
level name `rows[0].values[0].foil_um` / `levels[1]`. The DFM tests stay at 199
passing.

## 0.0.911 — the profile window owns the template store

Command: `cargo test -p etcharion-ui --lib template`, debug test profile.
Fixture: `docs/templates/rezonit.json` imported into a scratch directory; no
customer data.

`TemplateLibrary` reads `~/.config/etcharion/dfm-templates/*.json` beside
`dfm-profiles.json`, lists the valid files by name, imports a typed path by
validating it with `Template::from_json` and copying it to `<id>.json`, and
deletes one by identifier. The creation wizard now offers `Empty profile` plus
the installed templates, one delete button per template, and an import row; with
no templates it says how to add one, naming `docs/templates/rezonit.json` and the
fabricator form as text, not a fetching button. A profile whose template file is
gone shows the recorded id with `template no longer installed`.

Four library tests pin an empty store, importing the example with its rows, a
blank `source` refused before anything is written, and deleting a template
leaving its profile intact; a profile-window test pins the origin note and the
untouched 0.200 mm trace width.

## 0.0.912 — the DFM profile window is two columns

Command: `cargo test -p etcharion-ui --lib windows::profile`, debug test
profile.
Fixture: `docs/templates/rezonit.json`, read from disk by the tests; an empty
class-2 profile; no customer data.

The window opens at 780 × 620, keeps a minimum of 560 × 620 and a maximum of
1040 × 900, and remembers its target in `layout.json`. Seventeen tests cover it.
The default frame measures 780 wide and 620 tall on a 1000 × 900 screen; the
same window on a 560 × 620 screen with a stored 560 × 620 rectangle stacks the
identity above the checks and keeps 560 × 620 instead of widening. The summary
counts 17 template, 1 IPC, 0 manual and 11 not-checked rows for the Rezonit
Advanced 35 µm profile — 29 rows, the editor's table — and 0 template, 1 IPC and
28 not checked for an empty class-2 profile; a class-1 profile has no IPC row.
The Basic trace width is 0.200 mm and the Advanced one 0.150 mm in the preview,
while the draft stays 0; 18 µm at Advanced reads 0.100 mm. An empty profile
renders 28 «not checked» labels, a missing template renders «no longer
installed» in the template group, a changed name turns the dirty note on, and
`Esc`/`Enter` close and save while Enter in a focused text field does not.

## 0.0.913 — the profile window picks a template and keeps its scroll bars clear

Command: `cargo test -p etcharion-ui --lib windows::profile`, debug test
profile.
Fixture: `docs/templates/rezonit.json`, read from disk by the tests; an empty
class-2 profile; a scratch template store; no customer data.

The import row no longer starts with a text field. **Choose…** asks the shell
for `FileDialog::Template`, the shared browser restricted to `.json`; the picked
path fills the row, which prints only the file name (`a private file` under a
private root), and **Import** stays disabled until something is chosen. The
typed path survives behind an «or paste a path» checkbox, and a `.json` dropped
while the window is open fills the row instead of opening as a board. An
untouched row reads «No file chosen», prints no reader error and does not ask
for an import.

Every scroll area in the window sets its content width with
`scroll_content_width`, so the floating bar's 10 pt width and 4 pt gap are
outside the rows. At 780 the right column's bar occupies 851–861 pt and the
`0.065 mm` value ends at 847; in the 560 stack the same value stays inside the
bar. The empty state is one sentence — «No templates installed — import one, or
start from an empty profile» — with `docs/templates/rezonit.json` as a plain
example line. The three level chips are drawn by one `horizontal_wrapped` row
and the chosen level's note sits below them; at 780 their centres are equal and
at 560 all three are inside the window.

Eight new tests pin: the stub picker path reaching the row and importing, the
file name rather than the path, the private-file phrase, the quiet untouched
row, the empty-state sentence with the example, the content width at 780 and
560, a right-aligned value clear of the bar at both widths, and the chips'
shared baseline and visibility at 560.
| 0.0.914 | **done** — the DFM dock is a report: the header line is `DFM · Custom 1 · 0 errors · 236 warnings · 9 info` (one line at 430, two at 300), the limits table lists 29 rows with 17 template, 1 IPC, 0 manual and 11 not checked and matches the profile window's own counts, the netlist line switches between `368 extracted`, `634 imported (netlist, propagated)` and `board.ipc attached`, and the top three rules are 96, 61 and 43 ordered by count. The panel is 300–430 points wide inside the dock, no row exceeds it at either width, and the footer reads `38063 objects · 11 layers` with `The board changed after this run` after an edit. Command: `cargo test -p etcharion-ui --lib panels::dfm_panel`, debug test profile; fixture `docs/templates/rezonit.json` and an empty board; no timing, the numbers are the pinned test expectations |
| 0.0.915 | **done** — the DFM dock shows the setup before a run: a 430-point no-report panel draws `Profile` with the Rezonit origin chips and `17 template · 1 IPC · 0 manual · 11 not checked`, `Netlist` with its attach action, `Limits` with all 29 rows and `Findings` with `Run DFM to see findings`, plus the run action and `Report · not run`. At 300 the same limits rows are two lines, 24–30 points tall, with `IPC-6012F` and `template` as real labels under the values; the panel stays within 300 points and the window width does not move. The kicker reads `Report · checked 2 min ago` after a report. Command: `cargo test -p etcharion-ui --lib panels::dfm_panel`, debug test profile; fixture `docs/templates/rezonit.json` and an empty board; no timing, the numbers are the pinned test expectations |
| 0.0.916 | **done** — the DFM dock has two states: before a run it is `DFM · Custom 1 · not run` (or `DFM · no profile · not run`), one primary **Run DFM** and a closed **Setup** row whose summary reads `17 template · 1 IPC · 0 manual · 11 not checked · <netlist>`; after a run the counts are 0/236/9 with severity colours, the waived scope is `12 waived · 3 rules · 2 layers`, the top three rules are 96, 61 and 43 ordered by count, and **Open checklist** is primary with **Run DFM** and **Waive…** beside it. Setup persists across repaints, expands to the profile chips and actions, the 29 sourced limits and the netlist file/actions, and offers **New profile** while closed when there is none. At 300 the summary wraps and the three result actions stack; no row exceeds 300 or 430 points and the footer keeps `38063 objects · 11 layers` with the stale note. Command: `cargo test -p etcharion-ui --lib panels::dfm_panel`, debug test profile; fixture `docs/templates/rezonit.json` and an empty board; no timing, the numbers are the pinned test expectations |
| 0.0.917 | **done** — the DFM dock follows the mockup in both states: before a run the header is `DFM`, a `not run` (or last-run age) pill and `?`, the hero is `DESIGN FOR MANUFACTURING`, `Ready to check` (or `No profile yet` with **New profile**) and `Custom 1 · Резонит · Advanced · 35 µm · IPC class 2 · 17 template · 11 not checked · 634 nets imported` with every part present only when known, the action is one full-width amber **Run DFM** with `18 checked limits · 38063 objects · 11 layers` under the label, the note switches between `board.ipc attached. …`, the extracted caveat and the capability-table line, Setup stays closed with `17 template · 1 IPC · 11 not checked · 634 imported`, and the footer is `38063 objects · 11 layers` with `no report`. After a run the kicker is `LAST RUN · 2 MIN AGO`, the meta `Custom 1 · 18 limits · 634 nets imported · 38063 objects`, the counts are three bordered cards `0 ERRORS` / `236 WARNINGS` / `9 INFO`, the waived line `12 waived` with `1 rules · F.Cu` appears only with waivers, the top three rules carry their layers (`F.CU · IN1.CU`) and severity dot, **Open checklist** shares one row with **Waive…** at 430 and stacks at 300, the re-run moved into the open Setup as a small **Run DFM**, and the header and footer share one `current`/`stale` pill. No row exceeds 430 or 300 points and the window width does not move. Command: `cargo test -p etcharion-ui --lib panels::dfm_panel`, debug test profile; fixture `docs/templates/rezonit.json` and an empty board; no timing, the numbers are the pinned test expectations |
| 0.0.918 | **done** — the DFM dock's v3 details match the mockup at 430 and 300: the hero meta joins the template and level (`Rezonit Advanced`), the result's **Open checklist** is a solid amber 29-point primary step with a centred label when the actions stack at 300, the waived scope is `3 rules · F.CU, IN1.CU`, the three count cards are 52 points high with a 5-point gap, the top-rules head sits on the mockup's 184-point rule and each `F.CU · IN1.CU` line sits under its id, and Setup is a bordered 33-point field (fill, 1 px border, 4-point radius) whose summary is indented at 300 and whose whole row toggles. At 430 the actions share a 29-point row and the footer is `38063 objects · 11 layers`; at 300 both steps are full width and centred, no label truncates, and the dock stays inside 300. The hero meta still wraps to two lines at 430 because the editor's 29 rows leave 11 unchecked where the mockup's 22 leave 4; with the mockup's own numbers the line measures 414.6 points against 414 available. Command: `cargo test -p etcharion-ui --lib panels::dfm_panel`, debug test profile; fixture `docs/templates/rezonit.json` and an empty board; no timing, the numbers are the pinned test expectations and the v3 mockup's CSS |
| 0.0.919 | **done** — the DFM dock centres the before-run block: at 430 and at 300 in a 760-point body the kicker sits at y = 260.9 with the run and the Setup field below it, above 217 and below 253 points of empty body, from a spacer of `((679 − 210) · 0.45) = 211`; a 430-point body leaves a 67-point spacer and a 900-point body is capped at 260. The waived line at 300 keeps `12 waived` and `3 rules · F.CU, IN1.CU` on one 284-point row (the measured text is about 160 points), and drops the scope under the count only when four long layer names make it wider than the row; the Setup summary stays on its indented second line at 300. The result state is unchanged and top-aligned in both heights. Command: `cargo test -p etcharion-ui --lib panels::dfm_panel`, debug test profile; fixture `docs/templates/rezonit.json` and an empty board; no timing, the numbers are the pinned geometry and the v3 mockup's CSS |
| 0.0.920 | **done** — the DFM checklist has one visible filter state: the rule filter is an `assembly.missing ✕` chip beside **Issues** rather than text in the search field, a severity button clears the rule and the buttons keep the report's totals (`Errors 0`, `Warnings 236`, `Info 10` next to a rule with no info rows), a rule puts the severity back to **All**, **All** clears both, and a query narrows whichever filter is active (`assembly.missing` plus `b.cu` keeps one of two rows). The finding card follows the list: a filter change or a removed row empties it, a row click selects it, a rule header selects its first row, and **Show all layers** / **Waive** only ever see that row. Command: `cargo test -p etcharion-ui --lib windows::dfm panels::dfm_panel panels::table_cache`, debug test profile; fixture an in-memory report of `assembly.missing`, `copper.junctions` and `copper.spacing` on `F.Cu`/`B.Cu`, no board file and no customer data; no timing, the numbers are the pinned test expectations |
| 0.0.921 | **done** — the test suite leaves nothing in `/tmp`: every test that needed a scratch folder takes a `tempfile::TempDir` from the new dev-dependency instead of `std::env::temp_dir().join("etcharion-…")`, so the folder is removed on the success path, on an early return and on a panic. The old fixed, process-named paths were removed only when the test reached its last line, and a failing run left them behind; a few runs of the suite had left 1 946 `etcharion-*` directories, while two consecutive `cargo test --workspace` runs now leave 0 (`ls -d /tmp/etcharion* | wc -l`). 68 of the 72 `temp_dir()` call sites were tests in 28 files and take a `TempDir`; the model's one test needs no directory (a `model` crate may depend only on serde, serde_json and thiserror) and names an absent path, and the three production paths — ODB++ archive extraction, the temporary print PDF and the report text — are unchanged. A deliberate panic in a probe test that held a `TempDir` left `/tmp/.tmpw4Hsez` absent. Command: `cargo test --workspace`, debug test profile; scratch folders only, no fixture or customer data; `cargo xtask check-dupes` stays green because `tempfile 3.27.0` was already in the lock file |
| 0.0.922 | **done** — the ribbon band is the current mode's own row: the row is measured in an invisible sizing pass by adding its buttons to an empty left-to-right child, and the band is that row plus the frame's 16-point padding, capped by the placement preference and clamped to the window less its 24-point margin. At 1424 and at 860 points a 284-point row draws a 300-point band whose centre is the toolbar's within 1 pt, a crowded row stops at `screen − 24`, and a mode with no entries draws a zero-width band and no frame. The old measurement used `ui.horizontal`, whose initial size is the width it is offered, so the band reported the window and the buttons sat at its left — the screenshot's DFM row. Command: `cargo test -p etcharion-ui --lib chrome::toolbar`, debug test profile; no fixture and no board; no timing, the numbers are the pinned geometry assertions at the two window widths |
| 0.0.923 | **done** — ribbon separators are ordinary stored entries: a divider is the name `separator` in the mode's `order`, the factory lists carry one at every group change, and `read_order` drops a leading or trailing one while collapsing two in a row. Preferences → Tools shows the catalogue's `— separator —` row, whose plus or double click inserts one before the last command (a list of fewer than two commands refuses), and the right pane draws each separator as its own row with the same grip, arrows and ✕, so it can be dragged, moved and removed; removing a command drops a divider that would be left dangling. A serde round-trip keeps the exact list, and the row's measured width counts each divider (a stand-in row of four 30-point buttons measures 120 plus three gaps, not the 1424-point window). Command: `cargo test -p etcharion-ui --lib ribbon chrome::toolbar`, debug test profile; no fixture; no timing, the numbers are the pinned expectations |
| 0.0.924 | **done** — Preferences has an explicit Apply and nothing that discards settings fires on one click: the footer's **Apply** writes `layout.json` at that moment, moves the applied copy, and shows `Saved · 14:32` in the window and on the status line; **Apply & close** does the same and closes. Apply is enabled only while `layout != applied` (the startup or last-Apply copy), so the end-of-frame automatic save does not disable it; a failed write reports the error and leaves the applied copy and the old file alone. `Reset all settings…` replaces `Reset layout` behind a `Reset`/`Cancel` row that lists theme, units, panel widths, ribbons, shortcuts, recent files and window positions; the ribbon's per-mode `Reset <mode>` and its all-modes menu both ask too, and a per-mode reset offers `Undo` that restores the exact stored entry. A layout that fails to parse is renamed to `layout.json.broken-<unix-seconds>` before defaults are written, the footer and status line name the new path, and an older-version file is kept the same way; a rename that fails leaves the file untouched. `ribbon::adopt` only appends missing commands. Tests pin clean/dirty Apply, the `Saved · 14:32` and failure sentences, a failing write under a file path, the ordered `Reset`/`Cancel` state, mode reset plus undo, append-only adoption, a hand-arranged ribbon surviving a save/load byte for byte, and every field of a full Apply read back by a fresh `Layout`. Command: `cargo test -p etcharion-ui --lib layout::tests ribbon::tests preferences::tests`, debug test profile; fixture `tempfile::TempDir`, no board and no customer data; no timing, the numbers are the pinned test expectations |
| 0.0.925 | **done** — the ribbon's applicability table gives every board mode the edits that work on its artwork: `Move`, `Copy`, `Rotate`, `Mirror`, `Delete`, `Measure`, `Align` and `Origins` return `true` for CAM, DFM, Panel and Stencil, so Stencil's factory list grows from 8 to 16 commands and Preferences → Tools no longer prints `skipped` beside them; the copper-inspection commands, `Pour`, `Stackup`, `Oversize`, `Quick part` and `Report` keep their note. Command: `cargo test -p etcharion-ui --lib ribbon::tests`, debug test profile; no fixture and no board; no timing, the numbers are the pinned applicability and factory-list assertions |
| 0.0.926 | **done** — Stencil shows copper plus paste and never a part: `stencil_indices` returns `[0, 1, 2, 3]` for a board whose order is top copper, bottom copper, top paste and bottom paste plus a silkscreen row, and `[0, 1]` when the paste is absent; `visible_flags` follows a hidden paste row (`[true, true, false, true]`) and leaves CAM's silkscreen visible, `parts_drawn` is false only for Stencil so the four part switches are absent there and the canvas overlay is empty, while CAM keeps `true`. A bottom paste trace translates by 0.5 × 0.25 mm, rotates 90° to `(0, 1 mm)`, mirrors to `(−1 mm, 0)`, duplicates to a second object and deletes to zero points, each undo restoring the original points. Command: `cargo test -p etcharion-ui --lib layer_row parts_view chrome::view_menu` and `cargo test -p etcharion-ops --lib edit::tests::transform`, debug test profile; no fixture and no board; no timing, the numbers are the pinned test expectations |
| 0.0.927 | **done** — a template import reports what it did and a broken file is never hidden: `TemplateLibrary` keeps a `TemplateEntry` per JSON file with its path, id, name and `error`, so a file that does not validate is listed as `rezonit-flex.json — cannot read: <reason>` with its own Delete action and cannot be chosen, while a valid file appears as before. A directory that cannot be read is reported once instead of showing an empty store. Import returns `Imported rezonit-rigid (18 rows)` or the reader's exact field/row refusal, keeps it in the window and mirrors it on the status line, clears the chosen path and reads the store back immediately; Delete takes the path, so a broken file can be removed and profiles keep their origin. Tests pin the import read-back, the blank-`source` refusal writing nothing, the broken file and its reason, its Delete, the unreadable folder, and deletion leaving a profile intact |
| 0.0.928 | **done** — an existing profile can be refilled from a template without losing a hand edit: `Template::fill_profile` writes only limits that are unset or whose source is a template or NCAB's guideline, keeps `Manual` and IPC values, leaves the profile's id, name and IPC class alone and records the new template, level and foil on every written limit. The editor's template, level and foil chips choose the fill source and **Fill from template…** reports `Filled 12 of 29 limits; 5 manual kept` in the window and on the status line; the fill is one profile-book write. Tests pin an empty profile filling, two manual values surviving with the reported count, and a second fill at another level rewriting only the templated values |
| 0.0.929 | **done** — Stencil's `New aperture` arms a command and collects its pads: `Pending::StencilAperture` accepts only a flash on top or bottom copper, so a silkscreen mark, a pour, an inner layer and a paste opening are refused at the click with `stencil-aperture-needs-pad` and stay out of the count; a second click on a collected pad removes it and a box adds every eligible pad inside. The status line reads `Open stencil aperture: N pads · right-click to confirm · Esc to cancel`, the toolbar marks the tool active and the menu entry is enabled with no selection; the right button refuses an empty set with `stencil-aperture-empty`, opens the window on a collected set and clears the arm, and `Esc` clears the set. Arming routes through the shared `route` and drops a selection made before it. Command: `cargo test -p etcharion-ui --lib commands:: picking:: panels::status`, debug test profile; no fixture and no customer data; no timing, the numbers are the pinned test expectations |
| 0.0.930 | **done** — the stencil aperture window is seeded from its own set: `StencilPasteUi::pads` takes the collected flashes the right button hands over, `paste_source` reads the first entry and re-checks the layer kind, side and object against the board, and the pair/quad source, the source card and the source size read that list instead of `selection`/`multi_selection`. The seed path that copied a selected paste opening is removed, so a selection made before the command cannot reach the window; a fresh `StencilPasteUi` has no pads, no edit target and no applied shift, and `Picks::seed_order` puts the last pick first. Command: `cargo test -p etcharion-ui --lib commands:: windows::stencil`, debug test profile; no fixture and no customer data; no timing, the numbers are the pinned test expectations |
| 0.0.931 | **done** — a ribbon row is never disabled by a drag: `ribbon_editor::drag` holds `RowDrag` (entry, from, to), read from and written back to `PreferencesUi`, and `row_ink(theme, RowKind, changed, lifted)` returns the label, icon, number, italic and the `lifted` dim flag, only the lifted row multiplies its ink by 0.45, and `settle(DragEnd::{Held,Dropped,Cancelled})` clears the state on the drop, the `Esc`, the lost focus and the mode switch, with `drag.follow(rows, pointer)` giving the drop index before the first row midpoint and after the last; the hover fill and the drop line paint after the rows from the rectangle alone. A skipped command keeps `text_tertiary()` and italics and reports `lifted == false`, and the editor holds no `add_enabled`/`set_enabled`/`disable` call. Command: `cargo test -p etcharion-ui --lib preferences::tests_tools`, debug test profile; no fixture and no board; no timing, the numbers are the pinned test expectations |
| 0.0.932 | **done** — the stencil job reads from its own datum: `OriginKind::Stencil` and `Origins::stencil` are independent of `Space`, `Grid`, `FilmBox` and `PanelArray` — setting either side moves nothing else, and an unset stencil origin reads `None` rather than `Space`. In Stencil the datum window names the origin it moves, offers `Return to the Space origin` (which restores the readout fallback without erasing Space), the Coords readout and Info card read `stencil_or_space()`, and the export copies the paste layers by `-stencil_or_space()` so the file and the screen agree; CAM, DFM and Panel keep reading Space. The archive writes `board.origins.stencil` and an archive without the key reads `None` — VERSION stays 6 (ADR 0016). The stencil report and status line name the datum used, the schema lists `datum`, and the CLI text says `coordinates from the stencil/space origin`. Command: `cargo test -p etcharion-model -p etcharion-project -p etcharion-ops --lib`, `cargo test -p etcharion-app`, `cargo test -p etcharion-ui --lib origins_ui`, debug test profile; fixtures built in memory with a paste trace at 35/45 mm, no board file and no customer data; no timing, the numbers are the pinned test expectations |
| 0.0.933 | **done** — the Preferences footer is one row and **Apply & close** always closes: `Reset all settings…` starts at the left, **Apply & close** and **Apply** end at the right, and `Saved · 14:32` sits next to a separator in the remaining slot, elided to it; the measured rects are ordered `reset.right ≤ note.left`, `note.right ≤ close.left`, `close.right ≤ apply.left` at 940, 860 and the 520 minimum, and all four stay inside the content rect. The sentence expires after 6 s without moving reset or either button, a long failure sentence stays inside the slot, and a row with less than the 64-point slot leaves the text to the status line. **Apply & close** on a clean layout closes without creating a file, on a dirty layout writes `layout.json` and closes, and a failed write stays open with the error and the dirty marker; plain **Apply** is disabled on a clean layout. The card grid gives the footer 44 points so the row is inside the content, not clipped by the window. Command: `cargo test -p etcharion-ui --lib preferences::`, debug test profile; fixture `tempfile::TempDir`, no board and no customer data; no timing, the numbers are the pinned rect and state assertions |
| 0.0.934 | **done** — Help has one type scale: `windows/help_type.rs` fixes title 17/24, section heading 12.5/18, body and numbered step 11.5/17, check caption 9.5/14, check line 10.5/16, term and meaning 10.5/15 and clip caption 9.5/14, with one 6-point gap after every block, 14 points before a section, a 22-point step column, the inline label at body size less half a point and a 600-point measure on every page. Every block is a `LayoutJob`, so a line height is the role's and not the font's accident; the page is drawn with `TextWrapMode::Wrap`, so a long word breaks inside the pane. A kittest renders Start and Limits and finds the first three blocks at the same `y` with the same sizes and line heights, another walks all sixteen pages and rejects any run outside the scale, and a 120-character word wraps inside 300 points. Command: `cargo test -p etcharion-ui --lib windows::help`, debug test profile; no fixture and no board; no timing, the numbers are the pinned geometry |
| 0.0.935 | **done** — Help reads in its own language: `HelpUi.language` stays `None` until a chip is clicked, `read_in` keeps one rebuilt `Localizer`, and the chips, the search hint, the topic list, the page, the check line and the clip captions follow it while the window title, the ribbon and every panel keep the shell's localiser. The search indexes the reading language; a topic change or a reopen keeps the choice and clicking the interface language clears it. Tests click `RU` (Russian prose, English interface), click `EN` (both follow again), find `гальванику` only through the Russian localiser and keep the choice across `open_topic`. Command: `cargo test -p etcharion-ui --lib windows::help`, debug test profile; no fixture and no board; no timing, the assertions are the pinned strings |
| 0.0.936 | **done** — a quoted Help label stays in the interface language: the guide's backticked spans go through `Localizer::key_for_label` (an exact value) and `leading_label` (a label with a suffix), and the interface localiser prints the key, so `Файл → Открыть…` reads `File → Open…` under an English interface while the prose stays Russian. A menu path resolves each `→` part, `Apply to D…` and `Selected: N` keep their suffix, and a key name or file name with no key stays as written. Tests pin the exact label, the menu path, the suffix and the untouched `Ctrl+I`; the index is checked in both locales. Command: `cargo test -p etcharion-i18n -p etcharion-ui --lib`, debug test profile; no fixture and no board; no timing |
| 0.0.937 | **done** — a layer row drags by its grip, its name or its body: `layer_row::row_area` and `RowGestures` fold the body, the grip and the name into one gesture, the grip and the name are registered after the row content so a selectable label cannot keep the drag, and a press on any of them lifts the row while a press-and-release on the same row is still a click that selects without moving. The drop reads `stack_order::drop_target` against the full row rectangle and `drag_move` refuses the same row, so a release anywhere on another row lands there and the move is one `move_layer` undo step. Tests pin a grip drag, a name drag, a click on the name, the same-row release, the row-rect drop and one undo restoring the order. Command: `cargo test -p etcharion-ui --lib layer_row::tests stack_order::tests`, debug test profile; no fixture and no board; no timing, the assertions are the pinned gestures |
| 0.0.938 | **done** — the board outline keeps its own layer row: `LayerRow::is_outline` finds the border and `stack_order::outline_rows` reports it in a plan, and the CAM/DFM/Panel panel keeps that row while a name filter narrows the stack, with its own visibility dot, type, colours and object count; Stencil still lists copper and paste only, so the border is absent there. Tests pin one outline row with a count on a board that has a border, none on a board without one, and the border missing from the Stencil indices. Command: `cargo test -p etcharion-ui --lib stack_order::tests layer_row::tests`, debug test profile; no fixture and no board; no timing |
| 0.0.939 | **done** — a save keeps one generation of the settings beside the file: `Layout::save_to` renames the current `layout.json` to `layout.json.prev` before the written copy takes its place, and puts it back when the rename fails, so a save that writes defaults by mistake can be undone instead of retyping every panel and the file never disappears because a write failed. `layout_io::previous_path` names the kept copy. Test: set two panel widths, save, change one and save again, then read `layout.json.prev` back and find the first widths while `layout.json` holds the second. Command: `cargo test -p etcharion-ui --lib a_save_keeps_the_generation`, debug test profile; no fixture and no board; no timing |
| 0.0.940 | **done** — the public-tree gate refuses board artwork that is not a fixture: `xtask/src/public.rs` gains `forbidden_artwork`, which allows `.gbr`/`.gtl`/`.gbl`/`.drl`/`.xln` and their siblings only under `conformance/cases/`, `fuzz/seeds/` or `tests/legacy/` and only up to 64 KiB, so a customer job copied next to a case under a synthetic-looking name is refused by path or by size; the largest tracked fixture is 1.2 KB. Tests pin a case, a seed and a corpus file as allowed, artwork beside a test or in `docs/` as refused, a text file of the same size as not artwork, and the size boundary. Command: `cargo test -p xtask public`, debug test profile; no fixture and no board; no timing |
| 0.0.941 | **done** — a refused settings write is reported instead of dropped: `Layout::save` returns a `Result`, `layout_io::save_automatically` writes the file and moves `persisted` only when that worked, and the end of a frame names a failure once with `status-settings-write-failed` and retries on the next edit rather than on every frame; `on_exit` prints the same sentence to stderr. The layer row drop no longer calls `layout.save()` a second time, so the frame end is the one writer, and `row_layer` resolves `board.layers` with a `get`, so a stale row draws nothing. `Writer::clear` empties `rx`, `progress`, `label` and `started` on every exit path, including `Disconnected`, so no spinner with a hidden cancel repaints for the rest of the session, and `save_to` checks `Files::busy` first and reports `status-save-refused` instead of returning silently. Tests: a path under a regular file refuses the automatic save and leaves `persisted` at the old copy, a writable folder moves it and the file reads back, a missing configuration folder is not a failure, a disconnected writer leaves every field `None`, a running write owns the slot, and a stale layer index is refused. Command: `cargo test -p etcharion-ui --lib a_refused_automatic_save a_written_automatic_save a_missing_configuration_folder a_disconnected_writer a_busy_writer a_stale_row_index`, debug test profile; no fixture and no board; no timing, the assertions are state, not durations |
| 0.0.942 | **done** — the four books are written through a temporary file: `layout_io::write_json` serialises into `<book>.json.tmp` and renames it over the book, so a full disk or a refused permission leaves every waiver, profile, workspace and recipe intact instead of truncating the file that was being rewritten in place. `WaiverBook`, `ProfileBook`, `WorkspaceBook` and `RecipeBook` return `Result` from `save`, `put`, `remove`, `resolve`, `forget_rule` and `clear_board`, and every caller reports through the shared `status-settings-write-failed` sentence; the book's `resolve` still answers from the adopted entry when persisting it failed, so the board keeps its waivers for the session. A waiver book that cannot be parsed is moved aside with `layout_io::keep_unusable`, reported once by `note_text` with `status-waivers-kept` or `status-waivers-keep-failed`, and a file that exists but could not be moved makes every write refuse rather than replace it. Tests: put one entry in each of the four books, write it, place a directory where the temporary goes, write again and read the old content back; and load a half-written waiver book, find it moved aside with its bytes and an empty book in memory. Command: `cargo test -p etcharion-ui --lib -- a_refused_write_keeps_the_old an_unreadable_book_is_set_aside`, debug test profile; fixture `tempfile::TempDir`, no board and no customer data; no timing |
| 0.0.943 | **done** — a paste distance stays exact past the narrow range: `perimeter` in `crates/dfm/src/rules/paste.rs` takes each nanometre span as `f64` on the `i64` difference instead of narrowing it through `i32`, so a 3 m side measures 12 000 000 000 nm where the old cast wrapped it to 5 179 869 184; the area ratio and the stencil wall on ordinary apertures are unchanged. Test: `a_span_beyond_the_narrow_range_keeps_its_exact_length`. Command: `cargo test -p etcharion-dfm --lib rules::paste`, debug test profile; no fixture and no board; no timing |
| 0.0.944 | **done** — the layer stack draws one row scaffold: `layer_row::row_scaffold` takes a `RowSpec` — the id, the theme, the dot's colour, the visibility and the name — plus the `RowTrailing` switches, draws the dot, the grip, the columns and the three areas, and returns the full row with the `RowGestures` the body, the grip and the name folded into, while a closure draws only what differs, so `part_layer_row` and `layer_row_editor` each lost about sixty lines and keep only their own cells; a click still selects, a same-row release still moves nothing and the drop still lands on the full row rect. A part row's five side-dependent values — the name key, the side word, the stack row and the visibility switch's read and write — are one table, `layer_row::PART_SIDES`, with `part_side(top)` the only branch left, so a third side is one row. The doc comment that described a layer row moved back onto `layer_row_editor` and `stencil_layers` has its own, as does `rails_row` in the panel settings. Command: `cargo test -p etcharion-ui --lib layer_row::`, debug test profile; no fixture and no board; no timing, the assertions are the table's own labels and the gesture tests from 0.0.937 are unchanged |
| 0.0.945 | **done** — a closed ring is walked in one place: `ring_edges` in `crates/dfm/src/lib.rs` is the only spelling of `(ring[i], ring[(i + 1) % len])`, `ring_segments` collects that iterator and paste's `shoelace` and `perimeter` iterate it, so the closure and the winding rule cannot drift apart; the iterator is empty for fewer than two points, matching the old `ring_segments`, and every rule result is identical. Tests: the 212 `etcharion-dfm` unit tests pass, including the 3 m paste span. Command: `cargo test -p etcharion-dfm --lib`, debug test profile; no fixture and no board; no timing |
| 0.0.946 | **done** — a Help topic's five facts are one row: `help_topics::TOPICS` in `crates/ui/src/windows/help_topics.rs` carries the group, title key, intro key, keyword key and window keys for each of the sixteen topics, `facts(topic)` indexes it by the enum's `usize` discriminant, and the five parallel `match`es are gone, so a key in the wrong arm can no longer compile. Every key, keyword and window is unchanged and the rendered Help is identical. A test walks the table and pins non-empty title and intro keys present in both locales, every window key present in both locales through `Localizer`, non-empty lowercase keywords, and that each topic's discriminant is its row index; the existing i18n check is unchanged. Command: `cargo test -p etcharion-ui --lib windows::help`, debug test profile; no fixture and no board; no timing |
| 0.0.947 | **done** — a stack row takes its control list from a table: the four answers of `layer_row::row_controls` are the constants `PLAIN_CONTROLS`, `OBJECT_CONTROLS`, `COLOUR_CONTROLS` and `FULL_CONTROLS` and the function returns the slice of one, so a row no longer builds a `Vec<RowControl>` every frame; `row_scaffold` reads the trailing columns from the `RowSpec` it was handed instead of searching that vector twice with `contains`, and `trailing_width` measures the same list, so nothing about a row is allocated or searched. A stack of eleven layers and two overlays measured 6.009 µs per frame before and 1.507 µs after in debug (three interleaved runs, medians); the old path built 13 vectors — 26 heap blocks with the regrowth — and ran 26 `contains` scans per frame, the new one builds none and scans none. Rows, columns, widths and the drop targets are unchanged, and the panel and row tests pass as they were. Command: `cargo test -p etcharion-ui thirteen_rows_measure_their_control_lists -- --ignored --nocapture` (debug, 10 runs, median) and `cargo xtask check`; the stack is thirteen rows of switches, so no board fixture is involved |
| 0.0.948 | **done** — the Info grid draws borrowed rows: `field_grid` takes `impl IntoIterator<Item = (L, V)>` with `L` and `V` read as `str`, so a part or a region hands it the row list it already built and the empty inspector and the selected object hand it their own rows without a copy; the four clone shims that collected `row.value.clone()` into a second vector are gone. The nine summary rows of a part measured 10.717 µs per frame before and 8.729 µs after in debug (three interleaved runs, medians); the deterministic saving is the nine value clones and the growing vector — three heap blocks for nine rows — which the localized label lookup in both paths partly masks. Rows, labels, values and order are identical, and no panel or object-info test needed changing. Command: `cargo test -p etcharion-ui nine_info_rows_measure_their_borrowed_pairs -- --ignored --nocapture` (debug, 10 runs, median, three invocations) and `cargo xtask check`; a synthetic part in memory, no board fixture |
| 0.0.949 | **done** — the layout module fits its file again: `crates/ui/src/layout.rs`, exactly 1000 lines against the gate's limit, becomes `layout/mod.rs` (636 lines, `Layout`, its field docs, loading and saving, the chrome constants and the file/folder helpers) plus `modes.rs` (126, the six saved enums), `side.rs` (42, `Side` and its impls), `defaults.rs` (91, `impl Default for Layout` and the serde defaults) and `geometry.rs` (143, `LeftStack` and the rect/strip helpers with their constants). Every moved item is re-exported from `mod.rs` at its old visibility, so `crate::layout::X` paths and the `pub use layout::{…}` at the crate root are unchanged; the `#[path]` wiring for `layout::tests` and `layout::load_tests` moves with the module and now reads `../layout_tests.rs` and `../layout_load_tests.rs` because module-relative paths start in `layout/`. The doc comment on the recent-list rule moved from `MIN_LAYER_LIST` onto `remember`, which it describes; no behaviour, public name, dependency or function body changed. Command: `cargo test -p etcharion-ui --lib layout`, debug test profile; no fixture and no board; no timing |
| 0.0.950 | **done** — the Stencil layer list keeps the board outline: `LayerRow::on_stencil` now answers true for `LayerKind::Outline` as well as the outer copper and paste rows, so the cut edge the stencil is aligned to sits in the list with its own visibility dot, colours and object count, and it survives a name filter like the other modes' border. Tests pin five Stencil rows on a board with paste and a border (copper, both paste sides, the border, no silkscreen), three without paste, and the visibility flags after hiding the top paste row. Command: `cargo test -p etcharion-ui --lib layer_row stack_order`, debug test profile; no fixture and no board; no timing |
| 0.0.951 | **done** — the camera HUD is a developer's instrument: `crate::dev_mode()` is true in a debug build or under `ETCHARION_DEV`, `allowed_in_build` gates the paint, and the `Вид → Интерфейс → Индикатор камеры` row and the Preferences row are not drawn in a release build, so a saved switch cannot be turned on again; the help guide says so. Tests pin the four cases of the gate. Command: `cargo test -p etcharion-ui --lib a_hud_switch`, debug test profile; no fixture and no board; no timing |
| 0.0.952 | **done** — a stencil frame is read in place and placed on the datum: `etcharion_project::read_frame` returns the drawing centred on its own origin with `width_mm`, `height_mm`, `segments` and `arcs`, and names unreadable, empty and not-Gerber failures; `frame_book` stores a Gerber entry as an absolute path plus those numbers in `stencil-frames.json` and a rectangle as four numbers with no file; the Stencil panel shows the variant-B card and a `Frame` row, and the stencil export writes `Frame.gbr` from the same datum as the paste. Tests use a synthetic Gerber in a `TempDir`: 7 reader tests, 6 book tests and the application's writer test. Command: `cargo test -p etcharion-project --lib frame`, `cargo test -p etcharion-ui --lib frame_book windows::frames`, `cargo test -p etcharion-app export::`, debug test profile; no fixture and no board; no timing |
| 0.0.953 | **done** — the Help text is checked against the code again: all sixteen topics were read back in both locales and the Russian first-run guide. The language chips are the guide's reading language only; the ribbon has no Select or Pan entry and Measure is the only one of the three on it; DFM's left dock is the hero or the result cards, its findings are the right-hand checklist and the mode has no selection filter; the camera HUD lives only in a debug build or under `ETCHARION_DEV`. The layer type column lists all 44 `LayerType` names, a row drags by its grip, name or body, and the board outline keeps its own row through a name filter in CAM, DFM, Panel and Stencil. The first `Esc` drops an armed tool and keeps the set; the parts table reads `Reference`, `Coord X`, `Coord Y`; the aperture tiles are `Outline` and `Donut`; bottom fiducials add `Fiducials_Bottom` and `Fiducials_Mask_Bottom`. Stencil gains its own page facts: the `Stencil aperture` window with the preview in the centre and the shape and compensation cards on the right, `Single`/`All with aperture` on the apply row, pair and quad on `Pads`, heel and toe as a `Creation` mode, openings that keep size and angle but not shape, a layer list of outer copper, paste and the outline with no parts, the edits that reach paste, `New aperture` arming `Open stencil aperture`, and a datum of its own. DFM gains the template store under `~/.config/etcharion/dfm-templates/` with `Choose…`/`Import…`, the `Imported … (N rows)` report, the broken file with its reason and `Delete`, and `Fill from template…`; the window is `DFM profile`, and locating a finding keeps its layer and the outline. The Reports check is the CSV save from the active tab after the folder-and-name dialog; the stencil export writes from its own datum; `Reset origins` clears that datum to absent; Preferences is the six cards with the footer, the kept `layout.json.broken-<time>` and `layout.json.prev`, and workspaces in `workspaces.json`; every pad aperture that can be offset grows; the HUD is a developer build's instrument and the empty status reads `No board open`. Command: `cargo xtask check`, debug test profile; no fixture, no board and no customer data; no timing, the change is text only |
| 0.0.954 | **done** — the twelve Help clips are redrawn from the code and six are added: zoom ends its fit at 100 % with the dashed frame on the landing rectangle and names the wheel/Shift hint in phase one; Layers drags a copper row, clears the drag bit on the drop, shows copper and outline rows and says the list is top-first while the canvas paints bottom-first; Select shows a Shift-held band replacing the set and hides the band at 1.0; Measure draws no card until both points; Trace shows the right-click/Enter placement and one 0.50 mm aperture; Trim separates the two clicks from the right-button cut and the four pieces; Panel draws three marks and six pads and names Features with the bridge; DFM is the hero/report dock with the whole checklist; Move drops the right-click and uses the three status keys; Quick part shows two pins, `Apply` closing the window and no designator before it exists; Aperture puts the rail left, the preview right and the `Apply to D14 · 256 objects` footer; Export shows the known count, three cards across, an absolute path and the closed dialog. New clips: Stencil paste rows and absent parts, the ribbon row drag, `Open stencil aperture` collecting pads, the Preferences footer with `Apply`, the datum window on the Stencil origin and the DFM filter chip. `advance_clip` carries elapsed clip time so a resume continues from the paused frame, and `clip_phase` no longer assumes a shared origin. Command: `cargo xtask check`, debug test profile; no fixture, no board and no customer data; no timing, the numbers are pinned phases |
| 0.0.955 | **done** — the Help text closes the four gaps the previous pass left in both locales and the Russian first-run guide: the Stencil page names the `Frame` card and its `Frame` row, `Library…` (`Stencil frames` with `Use`, `Reveal`, `Remove`), `Import…`, `origin centre` and the `in the export` switch, and says the frame is written as `Frame.gbr` from the paste datum; the layer type column is stated as all 44 `LayerType` names, not the eight filter buckets, in the in-app step and the guide; `New aperture` names the exact status line `Open stencil aperture: 2 pads · right-click to confirm · Esc to cancel` and the stencil export names `coordinates from: Stencil origin`; Preferences separates the automatic per-change save from the explicit `Apply`/`Apply & close`, which writes at once and prints `Saved · HH:MM`, and says Apply is enabled only while the layout differs. The Russian clip caption for Panel uses the interface's «перемычка», «реперная метка» and «поле». Command: `cargo xtask check`, debug test profile; no fixture, no board and no customer data; no timing, the change is text only |

| 0.0.956 | **done** — the datum marker follows the mode: the canvas painted `board.origins.space()` whatever the mode, so setting the Stencil origin changed the Coords readout and the export but left the cross where `Space` is, and the command looked inert. The marker now reads `origins_ui::datum(mode, origins)` — the stencil origin in Stencil when one is set, the space origin otherwise — and the empty frame card offers `Library…`, where a plain rectangle is created, beside `Import…`. Tests: the existing datum table pins the marker's input for both cases. Command: `cargo test -p etcharion-ui --lib origins_ui`, debug test profile; no fixture and no board; no timing |
| 0.0.957 | **done** — the Stencil frame section shows its card before a frame is chosen: the empty state draws the same bordered field, a placeholder contour (dashed edge, corner ticks, centre cross) in the 64-point thumbnail, the invitation and `origin centre`, with `Library…` and `Import…` at the right, so the section reads as one card whether it holds artwork or an invitation. Command: `cargo test -p etcharion-ui --lib frames`, debug test profile; no fixture and no board; no timing |
| 0.0.958 | **done** — the Stencil panel matches its mockup above the layer list: expansion and thickness print ` mm`, the recipe name is a labelled field in the same grid instead of a box with its label as a hint, and the empty frame card keeps its two actions inside the card — a short title, a wrapping hint and two 96-point buttons — where the long sentence used to clip them to `Librar y…`. Command: `cargo test -p etcharion-ui --lib stencil`, debug test profile; no fixture and no board; no timing |
| 0.0.959 | **done** — rotate, mirror and the `Origin` zoom anchor turn around the datum the mode shows, not always around `Space`: `origins_ui::transform_pivot` is `datum(mode, origins)`, so in Stencil a paste edit turns around the stencil origin once it is set and falls back to `Space` when it is absent, while every other mode is unchanged. Test: `Space` at (10, 20) and the stencil datum at (1, 2) — CAM turns around Space, Stencil around the stencil datum, and clearing it returns Stencil to Space. Command: `cargo test -p etcharion-ui --lib an_edit_turns_around`, debug test profile; no fixture and no board; no timing |
| 0.0.960 | **done** — the Stencil frame library shows the frame, not a glyph: each row draws a 40 × 40 thumbnail from the entry's own `FrameArtwork` through the same `paint_scaled` path as the panel card, on the card's field colour with a 1-point border and the centre cross, marks the chosen entry with an accent dot and accent border, and keeps a dashed placeholder with the reader's reason for a broken reference; `FrameUi::artwork` caches per entry id in a map instead of one slot, so a list of referenced frames is not reopened per frame. `New rectangle…` opens a card inside the window with labelled `Width`, `Height`, `Corner` and `Line` fields in millimetres, `RECTANGLE_DEFAULTS` 737 × 737 × 1 × 1, and `Add` / `Cancel`; `Add` closes the card. `FrameBook` gained `put_to`, `remove_from` and `add_rectangle_to` so the book can be exercised without a write, and `save` folded into those paths. Tests: the thumbnail painter draws a rectangle and a synthetic Gerber in a `TempDir`, the placeholder paints, the form starts at 737/737/1/1 and an entry added through the book validates with four corner arcs, a broken reference lists its reason and cannot be chosen, and a chosen entry is marked. Command: `cargo test -p etcharion-ui --lib -- windows::frames`, debug test profile; fixture `tempfile::TempDir` with a synthetic Gerber, no board and no customer data; no timing |
| 0.0.961 | **done** — a frame can be put aside without deleting it: `current_frame` reads only the layout's choice instead of falling back to the first entry, so clearing `stencil_frame` stops the canvas and `stencil_frame_layer` (and therefore `Frame.gbr`) and the `Frame` row leaves the layer list; the library footer gains `Don't use a frame`, the panel card gains `×`, both call `put_frame_aside`, and the status line reads `Frame set aside: %name% stays in the library`; `Use` goes through `frames_view::choose` and does nothing when the frame is already chosen, while `Remove` deletes the entry and clears the choice only for that id. The card now says that the eye on the `Frame` row hides the frame from the canvas and the export without forgetting the choice. Tests: a chosen entry is marked and put aside while the book keeps it, `Use` twice changes nothing, `Remove` clears the chosen id and leaves another id alone, and before this stage the 737 × 737 × 1 × 1 form, the rectangle/Gerber thumbnails and the broken row were pinned. Command: `cargo test -p etcharion-ui --lib -- windows::frames`, debug test profile; fixture `tempfile::TempDir` with a synthetic Gerber, no board and no customer data; no timing |
| 0.0.962 | **done** — the chosen-frame card keeps its text inside the border: the name, size, origin line and the eye hint live in a column sized to what the 64-point thumbnail and the 104-point action column leave, each line elided rather than grown, and the actions sit in fixed 96-point buttons under a 20-point `×`; the sentence that explained the eye had pushed the buttons past the card and the panel clipped them. Command: `cargo test -p etcharion-ui --lib frames`, debug test profile; no fixture and no board; no timing |
| 0.0.963 | **done** — the frame card's actions read as buttons and sit on the right edge: `Library…` and `Import…` are 96 × 22 bordered buttons in the app's own `bordered_button_sized` style, the column is pushed to the card's right edge instead of trailing the text, and the `×` is an 18-point bordered square aligned with them, so putting a frame aside no longer looks like a stray glyph. Command: `cargo test -p etcharion-ui --lib frames`, debug test profile; no fixture and no board; no timing |
| 0.0.964 | **done** — the frame card's put-aside action is a named button: `Don't use` (ru `Убрать`) sits in the same 96 × 22 bordered column as `Library…` and `Import…`, with the hint on hover, instead of an 18-point `×` whose meaning had to be guessed; the card's two columns grew to 76 points so the three actions stack without clipping. Command: `cargo test -p etcharion-ui --lib frames`, debug test profile; no fixture and no board; no timing |
| 0.0.965 | **done** — the keyboard comes back after a field: egui reports "a widget wants the keyboard" while any text field holds focus, and that suppresses every binding, so one click into `Recipe name` in Stencil left the mode without shortcuts until another widget was clicked. A press on the board now surrenders that focus, and `Esc` leaves a focused field before it does anything else (the first Esc gives the keyboard back, the next clears the selection). The panel's own hotkeys are unchanged. Command: `cargo test -p etcharion-ui --lib shortcuts`, debug test profile; no fixture and no board; no timing |
| 0.0.966 | **done** — Delete says what it did: `delete_selected_objects` swallowed the edit result with `unwrap_or(0)`, so a selection whose marks no longer named an object (a board rebuilt under the selection, a target switched between panel and source) made the whole batch fail in silence and read as a dead key. The marks that still name an object are deleted, the rest are counted and the status says `Deleted 12 objects; 3 marks no longer matched anything`, and a refused edit now reports its error instead of doing nothing. Test: one live mark and two stale ones give one target and two skipped. Command: `cargo test -p etcharion-ui --lib a_mark_that_names_nothing`, debug test profile; no fixture and no board; no timing |
| 0.0.967 | **done** — Delete arms its tool like every other command: the key and `Edit → Delete` used to act on whatever was already selected, which is the order the rule forbids, and now both arm `Pending::Delete`, whose marks are collected by clicks or a box and confirmed with the right button; Panel mode still deletes the selected tab, because a tab is not a board object. The armed state names itself and counts the picks in the status line, and the confirm path still deletes only the marks that name an object. Command: `cargo test -p etcharion-ui --lib commands shortcuts`, debug test profile; no fixture and no board; no timing |
| 0.0.968 | **done** — the Panel keys follow the document, not the mode: `tab_tools_own_document(active, has_panel)` is `active == DocumentId::Panel && has_panel`, `arm_panel_tool`, `delete_current`, the `Delete`/`R`/`Ctrl+R` shortcut branches and `Edit → Delete` all read it, so before the first Build the source board arms the board tool instead of refusing with `tab-needs-panel`. Tests: the source board (with or without a parked panel) never owns the tab tools, and only the active built panel does. Command: `cargo test -p etcharion-ui --lib panels::panel_mode`, debug test profile; no fixture and no board; no timing |
| 0.0.969 | **done** — a layer delete asks first: `layer_delete_question` and `layer_delete_report` name the layer and its object count through `layer-delete-confirm` / `layer-delete-done` in both locales, the header's minus button only sets `layer_delete`, and the question row's `Delete` runs the same one-step `delete_layer`, with `Cancel` leaving the board untouched. Tests: the English question and report name `top` and `11763`, and the Russian question names both. Command: `cargo test -p etcharion-ui --lib panels::layers`, debug test profile; no fixture and no board; no timing |
| 0.0.970 | **done** — the part delete is armed before its parts: `Pending::DeletePart` is a command like the rest, `delete_components` removes the collected indices from the highest down in one `Commit` and undo reinserts them smallest first, `toggle_part_pick` keeps the set sorted, and a canvas pad names its component by the pin it sits on. The row menu and the key arm the tool; a second click removes a part; the right button deletes and the status reports the count. Tests: the set toggles in sorted order, the ops step removes two parts with one undo restoring their order, and the UI layer test deletes two parts in one step. Command: `cargo test -p etcharion-ops --lib deleting_several_parts` and `cargo test -p etcharion-ui --lib parts`, debug test profile; a synthetic board with one pad, no customer data; no timing |
| 0.0.971 | **done** — a selected flash is outlined by its aperture, not by its box: `object_marks::outline::rings` takes the contour from `Layer::object_rings`, drops the repeated vertex where an obround's cap meets its straight side, and `closed` closes a flash, region or polygon while a trace keeps its polyline; `refresh_overlay` and `highlight_shapes` both use it, so the selection, the hover mark and a located finding follow a circle, obround, rectangle, rounded rectangle, polygon, donut, home plate and D-pack alike. Tests: an obround and a rounded-rectangle flash have no bbox corner and no zero-length segment, a circle closes, a polygon has six edges and a donut keeps every quad, and a trace follows its moved polyline. Command: `cargo test -p etcharion-ui --lib object_marks`, debug test profile; no fixture and no board; no timing |
| 0.0.972 | **done** — the aperture library's Delete is a question: pressing it stores the selected id in `ApertureLibraryUi::delete_confirm`, the row shows `aperture-delete-confirm` with the item's name and `shape_summary` and offers `Delete` / `Cancel`, and only the confirming answer calls the same `delete_library_item`. Choosing another row clears the pending question. Tests: the English question is exactly `Delete "D14 0.25 mm" from the library?`, and the Russian one names the row. Command: `cargo test -p etcharion-ui --lib windows::aperture_library`, debug test profile; no fixture and no board; no timing |
| 0.0.973 | **done** — a confirmed edit reports its count: `TabTool::changed` is set by the place, rotate and delete confirmations (rotate counts the tabs actually turned, delete counts removed placed tabs plus newly suppressed generated keys), `confirm_panel_tool` prints `status-tabs-rotated` or `status-tabs-deleted`, and `delete_report` prints `status-delete-count` after a board delete with no stale marks. Tests: the rotate test expects 2, the delete test 3 (two placed and one bridge), and the report is exactly `Deleted 7 objects` in English. Command: `cargo test -p etcharion-ui --lib tabs delete`, debug test profile; no fixture and no board; no timing |
| 0.0.974 | **done** — `Edit → Move` and `Edit → Delete` carry `tool-hint-move` / `tool-hint-delete`, and both keys now describe picking objects before the gesture; the selected-tab line says `R arms the tab rotate tool · Delete arms the tab delete tool · right-click confirms`, so it no longer describes the old first-click behaviour. Command: `cargo test -p etcharion-ui --lib shortcuts`, debug test profile; no fixture and no board; no timing, the change is text and hover wiring |
| 0.0.975 | **done** — the dead first-click trap is gone: `Shell::delete_current` is `delete_selected_tab` alone, its doc says Panel-only, and the board-path choice lives in `arm_delete`, which reads `delete::key_target` only to choose between `Pending::Delete` and `Pending::DeletePart`. No caller can reach a board delete without an arm. Command: `cargo test -p etcharion-ui --lib shortcuts delete commands`, debug test profile; no fixture and no board; no timing |
| 0.0.976 | **done** — widen follows the whole set and a tab click keeps the board's picks: `widen_many` computes each target's own width plus the step across layers and writes one `Commit`, `edit_selected` reports `status-nothing-to-adjust` for Nudge and Widen over an empty set, and `select_tab_at` / `drag_tab` no longer clear `selection` or `multi_selection`. Tests: two traces of 0.2 and 0.3 mm become 0.25 and 0.35 mm with one undo restoring both, and a tab pick stays in `TabTool` with no board pick touched. Command: `cargo test -p etcharion-ops --lib widen_changes_every` and `cargo test -p etcharion-ui --lib tabs`, debug test profile; synthetic traces, no fixture and no customer data; no timing |
| 0.0.977 | **done** — every origin draws above the board: the cross and ring left the board pass (`push_origin` removed from `render/src/grid.rs`), and `canvas/paint.rs::paint_origins` paints them in the interface overlay, so copper, pours and every layer sit under them; the active datum of the mode is a solid haloed cross with a ring, and every other origin stored on its own is dim with its own shape — `space` ring, `grid` square, `film_box` diamond, `panel_array` triangle, `stencil` hexagon in Stencil only. An origin that follows `space` because it was never set draws nothing. The size is converted to points through `View`, so it does not follow the zoom. Tests: space alone; CAM against Stencil by count; the three dim shapes; an unset stencil; the mode's datum; and a constant screen size at two zooms. Command: `cargo test -p etcharion-ui --lib origin_marks`, debug test profile; no fixture and no board; no timing |
| 0.0.978 | **done** — placing from the library is an armed tool: `Place…` and `Place footprint` arm `Pending` placement from the chosen row, the status line names the item (`Place D14 · circle Ø 0.250 mm · click the board · Esc cancels`), a board click places it as one undo step, the right button places at the pointer and leaves, and `Esc` drops the tool. With no row chosen the button is enabled and reports which choice is missing instead of going grey. Tests: arm then click is one undo step, an aperture flash is placed, `Esc` places nothing, and the missing-choice wording reaches the status line. Command: `cargo test -p etcharion-ui --lib placement`, debug test profile; no fixture and no board; no timing |
| 0.0.979 | **done** — `Panel → Reset` asks first: `Reset the panel? The specification, the built panel and both views are discarded.` with `Reset` / `Cancel`, and the status reports the reset afterwards; `Cancel` changes nothing. Tests: the question appears, cancelling keeps the spec and the built panel, confirming resets and reports. Command: `cargo test -p etcharion-ui --lib panel_mode`, debug test profile; no fixture and no board; no timing |
| 0.0.980 | **done** — every mode starts from the owner's ribbon: `ribbon::default_order` and `factory` now carry a per-mode table, separators included, with the mode's hidden set, so a fresh install opens on the arrangement the owner uses — CAM `new save open import | undo redo | move copy rotate mirror delete | origins measure trim_line align oversize quick_part | report stackup pour`, DFM `dfm checklist extract_nets net connect draw_trace trim_line via focus_copper focus_silk focus_mask`, Panel `undo redo | move copy rotate mirror delete | origins measure align | build_panel place_tab trim_line rotate_tabs delete_tabs`, Stencil `undo redo | move copy rotate mirror delete | origins measure align trim_line | generate_paste new_aperture aperture_library collect apply save_recipe labels`. A stored arrangement is read first and a layout written before the change keeps its own ribbon byte for byte; commands missing from a table stay in the editor's catalogue. Tests pin the four orders and hidden sets and the survival of a stored CAM ribbon. Command: `cargo test -p etcharion-ui --lib ribbon`, debug test profile; no fixture and no board; no timing |
| 0.0.981 | **done** — About credits the author by name: `Viktor Kunavin` replaces the nickname and links to `https://github.com/YumiShiroma`; the build identity lines are unchanged. Test: the name and the URL are both on the line. Command: `cargo test -p etcharion-ui --lib about`, debug test profile; no fixture and no board; no timing |
| 0.0.982 | **done** — the stackup preview is built from the artwork: each copper row's face is the layer's own objects — trace and arc bands, aperture-shaped flash rings, region rings with their holes, polygon bands — instead of the outline plate, while dielectric rows stay plates and mask/silk-linked rows become a 0.05 mm skin; plate heights follow the row thickness, inner copper darkens with depth, and a mid-board trace stays its own small shape. The outline is the largest real contour plus its internal cutouts, sampled at 200 points per contour (32 cutouts), never a hull or a bounding box; the rectangle remains only the no-outline fallback. Caps: 256 plates, 400 drill hits, 6 000 faces, and the cache key follows the stackup and the board. Tests: one copper face per copper row, row elevations from the stackup, a cutout as a hole, and a mid-board trace as a small shape. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.983 | **done** — the stackup preview cuts the board's holes through every plate: a drill hit of 0.25 mm or more gets projected cylindrical walls through each slab, so the hole is visible in the side walls and in the plates below, and only vias below that threshold stay marks on the top face. Tests: the side walls of a hit are present, a hole appears in the lower plate, and the cache follows a changed board. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.984 | **done** — the aperture library is a list and a card: each row carries a 34-point preview of the aperture's real geometry (from `ApertureShape::outline`, so a circle, a rectangle, an obround, a polygon, a donut and a D-pack all read as themselves), `D-code · name`, the size in mono and the object count; the selected row gets a 158-point preview on a 14-point grid with `D-code`, `Shape`, `layer · N objects` and the first place it is used, and an empty selection shows a prompt. Tests: three shapes give three distinct outlines, the card shows size and count, the first use is named, the empty state is localised. Command: `cargo test -p etcharion-ui --lib aperture_library`, debug test profile; no fixture and no board; no timing |
| 0.0.985 | **done** — the aperture library filters by shape family: `All`, `Circles`, `Rects`, `Obround`, `Polygons` carry live counts, the active one is accented, and the chips apply together with the search; the footer keeps `Place…`, `Delete` (behind its question) and `Collect from board`. Tests: family counts, search plus chip narrowing both ways. Command: `cargo test -p etcharion-ui --lib aperture_library`, debug test profile; no fixture and no board; no timing |
| 0.0.986 | **done** — the stackup preview reads as a board cut into layers: every dielectric row is the real outline plate with a darker side wall and sits between the foils, each plate carries a one-point edge in its own colour, and the stack is exploded by a fixed 3-point offset per row while the elevations stay proportional, so the `0.740 mm` reading stays true. Copper keeps its two depth tones, laminate is a warm grey-green, masks and silk keep their layer colour, and a height bar spans the material only. Tests: monotonic and proportional offsets, dielectric between two foils, the dielectric face following the outline rather than the artwork, copper edge differing from laminate, the bar equalling the stackup total, and the cache key. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.988 | **done** — the stackup preview offers a cutaway: a `StackView` toggle (cutaway by default, the `PREVIEW` caption switches it) removes the near-right quadrant, and the exposed section is built from each plate's own projected outline clipped at the two cut lines — `quadrant_piece` — lifted to the plate's elevation and triangulated in the wall colour, with a one-point foil rule per copper row; nothing protrudes past the board silhouette. The depth axis became one constant, `DEPTH = [0.78, 0.58]`, so the section reads instead of running edge-on. A hole on the cut line shows its kept half; a hole inside the removed quadrant goes with the plate. The exploded view keeps the 12-point gaps and fans each row 10 points. Tests: the cut face is the plate clipped at the cut lines, the fan is monotonic, the cut span follows the view, and the default is cutaway. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.989 | **done** — Help pages are built from blocks: a title and intro, then two to four thematic blocks, each a lead paragraph and two to four numbered steps, then the check line, a two-column glossary at the page foot and the windows list. The one-line sections (HUD, units, mode chip, zoom anchor, datum, stackup, netlist, recipe, snap) moved into the glossary, and the search indexes block prose plus glossary terms and meanings. Tests: page/block/step counts inside the bounds, a glossary row for each concept removed from the blocks, and a word that exists only in a glossary meaning found by the search. Command: `cargo test -p etcharion-ui --lib windows::help`, debug test profile; no fixture and no board; no timing |
| 0.0.990 | **done** — every gesture has its own clip: twenty-six clips across the sixteen topics, nothing fused — Window carries three camera clips (pan, zoom, fit), Edit seven (trim line and cut, move, trace drawing and placing, quick-part pick and apply) — and each caption reads `gesture  2 / 3 · 2.4 s`, naming the step and its duration. A topic with no honest animation keeps none rather than inventing one. Tests: one clip per gesture with the step bounds, three separately captioned camera clips, and the type scale holding every run. Command: `cargo test -p etcharion-ui --lib windows::help`, debug test profile; no fixture and no board; no timing |
| 0.0.991 | **done** — the Russian guide follows the block structure: its chapters use the same thematic blocks, steps and glossary as the window, so the guide and the Help page cannot describe the same thing in two shapes. Command: `cargo xtask check-links`, no board; no timing |
| 0.0.992 | **done** — the shipped logo carries the mark the owner drew: the origin is a ring behind the E — centre (143, 200), outer 195, inner 153, axes 16 units past the ring — cut by the letter's own box so nothing of the mark shows inside the glyph. The wordmark grows to 1800 × 520, the mark is a 512 tile of the same construction, the monochrome pair keeps one ink, and every icon size plus `etcharion.ico` are re-rasterised from it; `WORDMARK_ASPECT` follows (520/1800). Test: the wordmark texture keeps the new aspect. Command: `cargo test -p etcharion-ui --lib brand`, debug test profile; no fixture and no board; no timing |
| 0.0.993 | **done** — the About window gives the brand more room: the wordmark takes 68 % of the card width (was 60 %), and the credit lines grow with it — name 12.5, handle 10, role 10.5, the credits rows and their glyphs 11.5. The layout tests and the gate pass unchanged. Command: `cargo test -p etcharion-ui --lib about`, debug test profile; no fixture and no board; no timing |
| 0.0.994 | **done** — the Stackup window opens on a **real 2D section**: bands in the stackup's order, each height from its row thickness with a 2-point floor for copper, name and kind on the left, thickness and material on the right, copper edges and its own thin mask/silk bands; a ruler carries `0 … mid … total` and the pane's `pt/mm`. The strip is cut at mid-Y of the plate, so a drill hit whose radius reaches that line becomes a full-height gap at its board x with plating walls, and a hit off the line is dropped; the sample is the one the plates use. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.995 | **done** — the 2.5D view is drawn from the board: plates from `outline.rs`, copper inlays from `artwork.rs`, one foil line per copper row crossing the cut at its own depth, and a hole on the cut kept as its half; `2D | 2.5D` switches the projection, `Cutaway | Exploded` the 2.5D pair, and `Real heights`, `Gaps` and `Names` shape both. The height exaggeration is raised so a 0.74 mm stack reads at the default size. Tests: section order and the copper floor, a hit on the line against one off it, equal rows with `Real heights` off, `Gaps` in both views, foils equal to the copper rows, toggles reaching the preview, cache key. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.996 | **done** — the stackup preview reads the board in front: `Shell::board` is the panel when the panel is active, every top-level outline ring becomes a body and the panel frames are skipped, so a 2×2 panel yields four outlines in the section and a 413 × 313 body in the cutaway instead of one 200 × 150 board. The section counts every drilled flash, plated tools get walls, the line starts at the busiest row of hits — the header reads `section at Y 80.0 · 6 hits` — and drags to another Y; a line crossing nothing says so. Tests: four bodies and four columns for 2×2, the busiest-line count, a moved line, the empty note and via plating. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.997 | **done** — the section is one continuous strip and the 2.5D follows the mockup's numbers: bands run the whole width with a hole as a gap at its own document x (labels once left, thickness once right), and the cutaway uses the approved projection — depth shears `0.54` across and `0.36` down per millimetre, thickness at 100 pt/mm so 0.74 mm is 74 pt, a 40-point fit margin, the cut at 55 % of the width and 45 % of the depth, one foil line per copper row on **both** cut faces, plating kept for cut holes and a 4-point wall for the rest, `Names` written at each foil line with an 11-point collision skip, and `Exploded` as the same plus 12 pt per row. Tests: one band rather than one per body, gaps at their own x, the cut as the complement of the removed quadrant, two foil lines per copper row, skipped colliding names, the mockup margin. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.998 | **done** — a copper row reads as copper: its face is the flat amber plate at the row's depth, with the layer artwork laid over it in one darker tone (0.62×) and the drill holes kept as marks, so a dense pour looks like a copper plane with texture instead of speckle; mask and silk stay skins, laminate keeps its tone, and the 2D band and the cut-face foils use the same copper. Tests: one solid face plus one darker artwork overlay. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.999 | **done** — the section merges the hits it crosses: gaps within `MERGE_GAP` = 3 points become one `SectionGap` that remembers `hits` and whether any was plated, is painted as one fill with exactly one 1-point wall per side and nothing inside, and the header appends the counts (`×4`); the bands now share boundaries in one mesh with a single 1-point `BAND_EDGE` and no rect stroke, so no gutters stripe the strip. Tests: hits within three points merge, bands touch with a one-point edge. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.1000 | **done** — the 2.5D stackup preview gains a transform: `ViewTransform` (`stackup_zoom.rs`) is a scale about the pane's centre plus a pan, applied while painting. The plates stay in board millimetres, so a wheel notch rebuilds no slab and the cache key is unchanged. A wheel or a touchscreen pinch zooms about the pointer, clamped to 1×…8× and using the app's own `input::WHEEL_STEP`; a primary or middle drag pans with `Grab` and `Grabbing`; `Fit` beside the toggles and a double click on the pane reset it, and the current zoom is printed there as `1.6×`. The pan clamp keeps a quarter of the body on screen — a quarter of the body, or of the pane once the body outgrows it at 8× — and `resolve` refuses every gesture in `StackView::Section`, whose drag is the section line. Tests: the clamp at 1× and 8×, the point under the pointer staying there, a quarter of the body kept by the pan clamp, `Fit` and the double click restoring the identity, the chip and readout through kittest, and the 2D section ignoring the transform. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.1001 | **done** — a copper row no longer drifts from its plate when the stackup zooms: `row_metrics` (`stackup_render.rs`) turns elevation, explode seam and thickness into screen points once, and `Row` hands that shift and drop to the face, its edge, the artwork, the holes, the cut face and the foils; the cut face used to rise by the raw depth while everything else scaled it, so each row drifted by `elevation × (zoom − 1)` and the error accumulated down the stack. Tests: a row and its plate share one transform at 1×, 2× and 4×; a foil lies on its plate's cut edge at every zoom; the explode seam moves plate, face and foils together; a zoom still rebuilds no slab. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.1002 | **done** — the zoomed copper face reads as copper: the plate stays a flat amber plane and each trace, pad and region outline is drawn as a 1-point closed stroke in the darker tone instead of a fill, so a dense pour no longer dithers; 256 strokes per plate are drawn and the header says `artwork thinned` once when the cap bites. A hole is a real-size dark ellipse with a 1-point plating rim and no wall at fit; the wall appears above 2× at the plate's thickness, and a hole shorter than 1.5 points is skipped rather than painted as a dot. Tests: strokes only, the cap and its note, the rim, the wall above 2×, the small-hole skip. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no fixture and no board; no timing |
| 0.0.1003 | **done** — the 2.5D stackup view leaves the product: the window keeps the 2D section with `Real heights`, the section-line drag and its hit counts, the table and `Rebuild from board`, and drops the `2D / 2.5D` switch, `Cutaway`, `Exploded`, `Fit`, the zoom readout, `Gaps`, `Names` and the clickable caption, together with `stackup_render.rs`, `stackup_zoom.rs` and their tests — 3 598 lines out, 225 in. The section needed `stackup_preview/line.rs` and `outline.rs`, which stayed. The eight orphaned locale keys are removed in both locales; the code and the last renders live in the private `design/stackup/2.5d-prototype/` if the view comes back. Command: `cargo xtask check`, no board; no timing |
| 0.0.1004 | **done** — the project archive is written beside the file and renamed into place: `write_project` writes `.etchio.tmp`, syncs it and renames over the old archive, and every error removes the temporary and leaves the previous project intact; the project, the panel and the board-with-panel writers all go through it. Test: a temporary that cannot be created leaves the old file untouched. Command: `cargo test -p etcharion-project`, debug test profile; no fixture; no timing |
| 0.0.1005 | **done** — closing an edited board asks first: `CloseRequested` is cancelled while the board is dirty, the menu `Quit` takes the same path, and the question offers `Save and quit` / `Quit without saving` / `Cancel`; the save must succeed before the window closes, and a clean board closes silently. Tests: the question, `Cancel`, save-then-close, a failed write staying open. Command: `cargo test -p etcharion-ui --lib unsaved`, debug test profile; no board; no timing |
| 0.0.1006 | **done** — opening a file over an edited board asks first: the dialog, the Recent list and dropped files offer `Save and open` / `Open without saving` / `Cancel`, a `Cancel` leaves the board alone, and `Open without saving` writes the recovery copy first; a refused copy keeps the old board and reports. Command: `cargo test -p etcharion-ui --lib unsaved`, debug test profile; no board; no timing |
| 0.0.1007 | **done** — the aperture library no longer scans the board every frame: the rows are an `Arc<Vec<LibraryRow>>` keyed on `(SharedBoard::identity(), revision())` and rebuilt only when that key moves. Test: one rebuild per revision. Command: `cargo test -p etcharion-ui --lib aperture_library`, debug test profile; no board; no timing |
| 0.0.1008 | **done** — the paste editor survives a stale target: layer and object indices are read with `get`/`get_mut`, a gone target clears with `stencil-paste-target-gone`, and a refused nudge reports `stencil-paste-shift-refused` instead of recording a shift that never happened. Command: `cargo test -p etcharion-ui --lib stencil_aperture`, debug test profile; no board; no timing |
| 0.0.1009 | **done** — a Help clip asks for its 16 ms frame only while it is on screen and its page is open, so Help left open no longer holds the app at 60 fps. Test: a hidden or scrolled-off clip requests no repaint. Command: `cargo test -p etcharion-ui --lib help`, debug test profile; no board; no timing |
| 0.0.1010 | **done** — release panics unwind: `panic = "unwind"` in `[profile.release]`, `panic_guard::guard` turns a worker panic into the sentence its caller reports at the writer, the io slot and the loader, and `cargo xtask check-panics` fails when the profile and `AGENTS.md` disagree or when an aborting profile sits beside a `catch_unwind`. Tests: a panic becomes a sentence, a value passes through untouched, a payload without a message is named. Command: `cargo test -p etcharion-ui --lib panic_guard` and `cargo run -p xtask -- check-panics`, debug test profile; no board; no timing |
| 0.0.1011 | **done** — a part deletion confirms the picks it counted: `confirmation_refusal` reads the collection each command applies, so the right button accepts a `part_picks` set instead of the board slots and `delete_selected_parts` runs. Tests: an armed part delete removes both collected parts in one history step, and a part delete counts the part set, not the board slots. Command: `cargo test -p etcharion-ui --lib parts` and `--lib commands`, debug test profile; no board; no timing |
| 0.0.1012 | **done** — every entry point arms the same command: the ribbon, the menu and the keys go through `arm_delete()` and `arm_rotate()`, so a built panel turns tabs on all three instead of the ribbon refusing a board command, and switching the document to Source cancels an armed panel tool. Test: none new — the three call sites now share one helper. Command: `cargo test -p etcharion-ui`, debug test profile; no board; no timing |
| 0.0.1013 | **done** — `Copy` copies the whole collected set as one step: `copy_selected` uses `selection_list()` like every other multi-target command, and the confirmation counts the same list. Test: two objects copied in one history step. Command: `cargo test -p etcharion-ops --lib transform`, debug test profile; no board; no timing |
| 0.0.1014 | **done** — the panel tab tools stop sharing one key: `Tool::DeleteTabs` has no binding, `Delete` stays with `Tool::Delete`, and `Select tabs` is visible in the panel arrangement so a fresh install can select tabs; Help and `docs/shell.md` describe the arming the key does. Test: the factory row carries the tab tools. Command: `cargo test -p etcharion-ui --lib ribbon`, debug test profile; no board; no timing |
| 0.0.1015 | **done** — the confirmation counts what the filter shows: `confirmation_count` reads `selection_list()` for Copy/Rotate/Mirror/Oversize/DrawFlash, so a picked object on a hidden layer is refused with `status-filter-hides-picks` instead of confirming a move that never happens. Test: a filtered command counts what the filter shows. Command: `cargo test -p etcharion-ui --lib commands`, debug test profile; no board; no timing |
| 0.0.1016 | **done** — a folded ribbon row keeps its submenu: `Origins` and `Mirror` in the narrow More menu open the same submenus they have on the full row instead of running an empty action. Test: none — the folded row is a plain menu button, while the full row goes through the `cam_menu` helper. Command: `cargo test -p etcharion-ui --lib ribbon`, debug test profile; no board; no timing |
| 0.0.1017 | **done** — the catalogue names every tool it stores: `Tool::NewFootprint` is in `RibbonAction::ALL`, `Tool::Delete` shows its armed state, Place has one label, and the sentences that said "around the selection centre" and "deletes immediately" are gone. Test: the panel factory row. Command: `cargo test -p etcharion-ui --lib ribbon`, debug test profile; no board; no timing |
| 0.0.1018 | **done** — the stackup survives a save: `write_project` serialises `board.stackup` into the manifest instead of `[]`, and `apply_stackup` reads it back, leaving the default for an older archive. Test: a non-default thickness, material and copper weight round-trip through write and read. Command: `cargo test -p etcharion-project --lib project_tests`, debug test profile; no board; no timing |
| 0.0.1019 | **done** — the stencil settings and the DFM profile live in `Layout`: `stencil_expansion_mm`, `stencil_thickness_mm` and `dfm_profile` are serialised with `serde(default)` and restored, so a reopened project no longer computes the area ratio against 0.0/0.12 and DFM does not start at "No profile yet". Test: non-default values survive a restart. Command: `cargo test -p etcharion-ui --lib layout`, debug test profile; no board; no timing |
| 0.0.1020 | **done** — a built panel inherits the source's datum and stackup: `crates/ops/src/panel.rs` copies both onto the built board instead of starting from `Board::new()`, so a stencil export from a panel uses the datum the operator set. Test: the panel's stencil datum and stackup equal the source's. Command: `cargo test -p etcharion-ops --lib panel`, debug test profile; no board; no timing |
| 0.0.1021 | **done** — a datum edit on a built panel is refused with a reason instead of moving a marker the next Build drops: both the pick path and the Datum window check `panel_read_only()`. Test: both entry points refuse and leave the datum alone. Command: `cargo test -p etcharion-ui --lib datum`, debug test profile; no board; no timing |
| 0.0.1022 | **done** — the stencil export tells the truth: the count includes `Frame.gbr`, the layer table offers only the stencil layer set, a drill layer is refused under the stencil scope, and the NC Drill progress units follow the drill layers instead of the whole board. Tests: `file_count`/`progress_units` against the writer plan, and the stencil scope's layer list. Command: `cargo test -p etcharion-ui --lib export`, debug test profile; no board; no timing |
| 0.0.1023 | **done** — leaving the panel cancels its tool: switching the document to Source drops an armed Place/Rotate/Delete-tabs tool instead of letting it eat clicks on the source board. Test: the switch predicate names Panel → Source as the switch that cancels the tool. Command: `cargo test -p etcharion-ui --lib documents`, debug test profile; no board; no timing |
| 0.0.1024 | **done** — one bad entry no longer destroys a book: the profile, recipe, workspace and frame books keep the readable entries and set the unreadable file aside with a stamp, as the waiver book already did. Tests: four salvage cases, each keeping the others and leaving the copy. Command: `cargo test -p etcharion-ui --lib book`, debug test profile; no board; no timing |
| 0.0.1025 | **done** — a workspace applies the side stacks, the window rectangles and the panel camera: language, recent files, folders, shortcuts and the stencil frame stay as they are, and the workspace book goes through `Privacy::scrub_layout`. Tests: the settings it does not own survive an apply, and a saved workspace carries no home path. Command: `cargo test -p etcharion-ui --lib workspace`, debug test profile; no board; no timing |
| 0.0.1026 | **done** — DFM stops offering a tool it cannot run: measure is cancelled when the mode turns to DFM, the DFM factory carries no measure entry, and the stencil summary is cleared when the target or the document changes. Test: DFM's ribbon row has no measure. Command: `cargo test -p etcharion-ui --lib ribbon`, debug test profile; no board; no timing |
| 0.0.1027 | **done** — the layout loses the fields nothing read: `status_h`, `layer_types`, `layer_side` and the left/right splits are gone with the Type and Side switches that changed nothing, every remaining field has `serde(default)`, and the test lists every field in `CLASSIFIED_FIELDS`, keeps `DEAD_FIELDS` empty and removes each key in turn to prove the `serde(default)` path. Test: a trimmed layout file still opens, and every key can be removed except `version`. Command: `cargo test -p etcharion-ui --lib layout_tests`, debug test profile; no board; no timing |
| 0.0.1028 | **done** — an archive with one unreadable `board/` member opens from its sources: a skipped member makes the reader parse the sources instead of returning a board with layers missing. Test: a broken member still opens with the layers recovered. Command: `cargo test -p etcharion-project`, debug test profile; no board; no timing |
| 0.0.1029 | **done** — the stencil aperture is its own command: `Tool::StencilAperture` (`stencil_aperture`) arms `Command::StencilAperture`, carries the label `action-new-stencil-aperture` and sits in the Stencil factory, while `Tool::NewAperture` no longer branches on the mode and always opens the aperture editor. Tests: the tool is catalogued, the Stencil factory carries it and not `new_aperture`, a stored `new_aperture` key still loads. Command: `cargo test -p etcharion-ui --lib ribbon_stencil`, debug test profile; no board; no timing |
| 0.0.1030 | **done** — the palette is built from the command catalogue: `palette::catalogue()` returns the mode rows, every `RibbonAction::ALL` entry and the window commands as static data, a row runs `run_ribbon_action` so the palette and the ribbon cannot behave differently, search matches the label, the tool key and the binding, and nothing is filtered by mode. Tests: one row per ribbon action, unique labels, every label key present in both locales, the row's action equals the ribbon's for its key. Command: `cargo test -p etcharion-ui --lib palette`, debug test profile; no board; no timing |
| 0.0.1031 | **done** — the palette expands the two submenus and reaches the anticlockwise turn: `Origins` and `Mirror` are headers, their children are the rows (five datum kinds, the Stencil datum only in Stencil, `Mirror X`/`Mirror Y`), and `Rotate −90°` gets the row it never had. Test: every ribbon entry is either one row or a header whose children are all rows, and the mirror axes and the anticlockwise turn arm their commands. Command: `cargo test -p etcharion-ui --lib palette`, debug test profile; no board; no timing |
| 0.0.1032 | **done** — every edit command has a row: `DeletePart` and `DrawFlash` are reachable from `Ctrl+P` through a general "arm this command" row, so the test needs no excused commands, and `help-rotate` says the turn is around the mode datum. Test: each `Command::ALL` variant arms from a row, and the menu-only commands are rows without a binding. Command: `cargo test -p etcharion-ui --lib palette`, debug test profile; no board; no timing |
| 0.0.1033 | **done** — the layer table text describes the row the panel draws: no Type or Side switch, the type is a cell that changes the layer's own type, and the outline row is named in CAM, Panel and Stencil only, with DFM's profile-and-findings columns stated instead. Command: `cargo xtask check`, debug test profile; no board; no timing, the change is text only |
| 0.0.1034 | **done** — measure and the stored origins are described where they are: measure has a ribbon button in CAM, Panel and Stencil and none in DFM, the grid origin anchors the grid while the film-box and panel-array origins only mark their place and are saved, and the shell page names the Help and About windows. Command: `cargo xtask check`, debug test profile; no board; no timing, the change is text only |
| 0.0.1035 | **done** — the stencil frame is documented: the Stencil Help page, its keywords and the guide name the `Frame` card, `Library…` opening `Stencil frames`, `Import…`, the centre origin, the "in the export" switch and the `Frame.gbr` file written from the paste datum, matching `docs/stencil.md`. Command: `cargo xtask check`, debug test profile; no board; no timing, the change is text only |
| 0.0.1036 | **done** — deleting a part and the footprint editor are documented: the Edit page and the guide name the part deletion from the key, the menu and the row's context menu, and `New footprint` gets the page it never had, with its search keywords. Command: `cargo xtask check`, debug test profile; no board; no timing, the change is text only |
| 0.0.1037 | **done** — the Help text cannot drift silently: a test collects the title key of every window from its call sites and requires each to be named in some topic, so a window without a sentence fails the gate. Test: every window title is named in a topic. Command: `cargo test -p etcharion-ui --lib help`, debug test profile; no board; no timing |
| 0.0.1038 | **done** — the ribbon lights for every armed command and stops drawing the tooltip below it: `ribbon_active` delegates to a pure `armed_action(action, pending)` that covers Copy, Rotate, Mirror, Align, Oversize and Quick part beside the tools, and the ribbon buttons no longer call `on_hover_text` (the thirteen `tool-hint` keys that only fed it were gone at this step; `0.0.1040` restored them, so read this row with `0.0.1039` and `0.0.1040`). Test: each pending arm lights its own action and is dark for `None` and for another arm. Command: `cargo test -p etcharion-ui --lib toolbar`, debug test profile; no board; no timing |
| 0.0.1039 | **done** — the layout is written once the change settles: `frame_end` marks it dirty and a pure `layout_io::due(now, last_write, dirty)` holds the write until 400 ms pass without another change, while the explicit Apply, `on_exit` and quit still write at once; the DFM finding list is built once per frame instead of once per caller, and 34 redundant `to_owned()` calls on `tr()` values are gone. Tests: nothing before the window, a write after it, and a second change moving the deadline. Command: `cargo test -p etcharion-ui --lib frame_end`, debug test profile; no board; no timing |
| 0.0.1040 | **done** — the ribbon explains its icons again and the setting-less strip is gone: `tool_hint` and the `tool-hint-*` keys are restored, so hovering a button shows its name and its description or binding; the tool-options strip no longer opens for Measure (nothing to set) or Trim (the Object/Line choice moved to `Edit → Trim`), while the six drawing tools keep their width, aperture and flow rows. Tests: `strip_for` returns none for measure and trim with a zero band, and a drawing tool still gets its strip. Command: `cargo test -p etcharion-ui --lib tool_strip`, debug test profile; no board; no timing |
| 0.0.1041 | **done** — the strip's dead parameters are gone: `strip_for` no longer takes the measure and trim flags that were left as placeholders when those two tools lost their band, and the tests call the shorter signature. Behaviour is unchanged. Command: `cargo test -p etcharion-ui --lib tool_strip`, debug test profile; no board; no timing |
| 0.0.1042 | **done** — the DFM rules decide in one place what counts as copper: `copper_layers` yields `(index, layer)` and the four copper loops and three drill counts use it instead of repeating the same kind test. No rule, threshold or message changed; the rule tests are untouched and pass. Command: `cargo test -p etcharion-dfm`, debug test profile; no board; no timing |
| 0.0.1043 | **done** — the UI tests build one English locale: `test_support::english()` replaces 43 identical `Localizer::new("en")` setups, while the tests that load Russian or a parameterised locale keep their own. Command: `cargo test -p etcharion-ui`, debug test profile; no board; no timing |
| 0.0.1044 | **done** — a save marks only the edits it wrote: the worker records the undo depth beside the board snapshot when the job starts, and completion stores that number instead of the live depth, so an edit made while the archive was written keeps the board dirty and the close or open that follows still asks. Test: a save started at depth N with an edit during the write leaves the marker at N. Command: `cargo test -p etcharion-ui --lib write`, debug test profile; no board; no timing |
| 0.0.1045 | **done** — File → New and a replacing Import ask before they drop the open board: both go through the same question as Open (`Save and …` / `… without saving` / `Cancel`), and Cancel leaves the board untouched. Tests: New on a dirty board asks; a replacing import asks; Cancel keeps the edits. Command: `cargo test -p etcharion-ui --lib unsaved`, debug test profile; no board; no timing |
| 0.0.1046 | **done** — the waiver book keeps its readable entries: one invalid waiver no longer empties the book, the valid ones stay and the unusable file is set aside with its stamp, as the other four books do. Test: one bad waiver keeps the others and leaves the copy. Command: `cargo test -p etcharion-ui --lib waiver`, debug test profile; no board; no timing |
| 0.0.1047 | **done** — the stencil frame is counted once: the footer, the progress and the writer ask one `export_frame`, so a frame whose source cannot be read is neither promised nor written, and the count matches the files. Test: a missing frame source gives the same count, the same progress and the same files. Command: `cargo test -p etcharion-ui --lib export`, debug test profile; no board; no timing |
| 0.0.1048 | **done** — one predicate answers whether the panel is in front: the dead `has_panel` argument is gone and the datum writer, the document switch and the export scope ask the same function, behaviour unchanged. Test: flipping the state moves every call site through it. Command: `cargo test -p etcharion-ui --lib panel`, debug test profile; no board; no timing |
| 0.0.1049 | **done** — two tests that could not fail are rewritten: the idle frame test reaches the repaint decision, and the strip test feeds the real armed states instead of "no tool". Command: `cargo test -p etcharion-ui --lib frame_end` and `--lib tool_strip`, debug test profile; no board; no timing |
| 0.0.1050 | **done** — the panic gate counts boundaries by their call: `check-panics` matches the guard call rather than the substring in any `.rs`, so its own comment and source no longer count and a deleted boundary is still an error. Command: `cargo run -p xtask -- check-panics`, debug test profile; no board; no timing |
| 0.0.1051 | **done** — the last two panic boundaries use the shared guard: the shell's refresh and the reader render the same sentence as the other workers instead of their own "unknown panic". Command: `cargo test -p etcharion-ui`, debug test profile; no board; no timing |
| 0.0.1052 | **done** — the records that contradicted the code are corrected: the metrics rows whose claims no longer matched their commits, the `Side` comment that still named a removed split, and the Russian sentence that did not say `Don't use` removes the frame row. Command: `cargo xtask check`, debug test profile; no board; no timing, the change is text only |
| 0.0.1053 | **done** — the 3D view is out of the shipped build: the orbitable solid, its `view3d` switch and camera, the `SharedBoard` artwork cache that existed only for it, the View row, the five locale keys and the two screenshot baselines are gone; the stackup section and the OBJ/STL `export-3d` converter stay. The sources, the two baselines and a README naming every wiring point and the restoration recipe live in the private repository under `design/3d-view`. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1054 | **done** — About names the development stage: the application build script reads the last row of `docs/metrics-log.md`, passes it as `ETCHARION_STAGE`, and the build line reads `<stage> · <hash> · <date> · <profile>`, so two development builds are told apart while the product version stays `0.0.1`. Test: the build line starts with the stage, then the commit and the date. Command: `cargo test -p etcharion-ui --lib about`, debug test profile; no board; no timing |
| 0.0.1055 | **done** — About reads the development stage as its version: the title line says `Etcharion 0.0.1055`, the second line keeps `hash · date · profile`, and a source tree without the log falls back to `0.0.1` instead of `unknown`. Test: the version is the stage and the build line starts with the commit. Command: `cargo test -p etcharion-ui --lib about`, debug test profile; no board; no timing |
| 0.0.1056 | **done** — About prints a release version when there is one: the build script settles the printed version as the workspace version once it moves past the placeholder `0.0.1`, and as the development stage while it stays there; the rule is in `AGENTS.md`. Test: the version is what the build settled and the build line starts with the commit. Command: `cargo test -p etcharion-ui --lib about`, debug test profile; no board; no timing |
| 0.0.1057 | **done** — the command palette is a narrower bar under the ribbon: 380 points wide, anchored just under the stage's top edge and centred on the stage instead of the window, so collapsing a side stack does not move it off the board. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1058 | **done** — the measurement is a dashed accent line that follows the pointer: the first click starts the line from that point to the snapped cursor, the second click keeps the same dashes between the two points, and the pattern is set in screen points through the camera scale so it stays readable at any zoom. Tests: the dashes reach both ends, zooming in fits more of them, and a point has none. Command: `cargo test -p etcharion-ui --lib canvas::paint`, debug test profile; no board; no timing |
| 0.0.1059 | **done** — Esc drops the measurement with the tool that owns it: `leave_measure` ends the measure tool, clears the pair and repaints the overlay, and `toggle_measure` is the single arm-or-drop used by the key, the ribbon button and the Tools item; Select, Pan and a switch to DFM take the same exit. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1060 | **done** — a Windows development package is named after its stage: `build.sh` reads the last log row while the workspace version is `0.0.1`, names the artifacts `<stage>-dev`, passes the numeric stage to the NSIS resource version and points the README at the commit instead of a tag that does not exist; a release still takes the workspace version and its tag. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1061 | **done** — the Windows installer upgrades instead of stacking: a hidden first section reads the recorded install folder, runs that installation's own uninstaller silently, waits for it and removes the leftover uninstaller and folder, so the program's files and shortcuts are replaced while `%APPDATA%\etcharion` and the projects stay untouched. Verified under wine: a sentinel registry value planted before a second silent install is gone afterwards, the settings file survives the upgrade and the uninstall, and one installation directory remains. Command: `packaging/windows/build.sh`, debug packaging; no board; no timing |
| 0.0.1062 | **done** — the Origins list offers the stencil datum in every mode: it is stored with the board and read by the stencil export, so it is set from where the operator is; only its marker belongs to the stencil stage, and the palette row loses its mode filter. Test: every mode lists the row and it carries no mode restriction. Command: `cargo test -p etcharion-ui --lib palette`, debug test profile; no board; no timing |
| 0.0.1063 | **done** — the camera HUD belongs to development builds by construction: `crates/ui/build.rs` fixes the channel from the workspace version — the placeholder `0.0.1` is a day's build and carries the HUD, its Preferences switch, its View row and its glossary entry; a raised version is a release, where the switch and the row are not drawn and the guide does not mention them, whatever the environment says. The shared Help sentences that named the HUD are rewritten without it. Command: `cargo test -p etcharion-ui --lib help`, debug test profile; no board; no timing |
| 0.0.1064 | **done** — Shift+wheel pans horizontally on Windows: the platform turns the gesture into a horizontal scroll before egui sees it, so the mouse profile now pans on a horizontal delta after the vertical branch, which keeps a drag's noise beside a real wheel step reading as a vertical pan. Tests: a horizontal scroll pans across with and without Shift. Command: `cargo test -p etcharion-ui --lib input`, debug test profile; no board; no timing |
| 0.0.1065 | **done** — no corner of the board loses its D-code labels: the flash query's two-thousand-anchor cap truncated inside the tree walk, so a dense view dropped whichever pads the index reached last; the cap is gone, the label buffer is bounded by the screen spacing rule, and the overlap test uses a grid instead of a list, which keeps the walk linear. Tests: three thousand spaced pads keep every label, a label inside the gap is dropped. Command: `cargo test -p etcharion-ui --lib label_cache`, debug test profile; no board; no timing |
| 0.0.1066 | **done** — the panel Reset question is clickable: it grew as a second row under the pinned footer and the dock cut it off, so Reset looked dead; the question now replaces the Build and Reset buttons while it waits and the steps area reserves its height. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1067 | **done** — the View menu stays open while a toggle changes: egui closes a menu on any click inside it, so each checkbox in Annotations was a one-shot; the View menu now closes on a click outside or on a command row, which closes it itself. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1068 | **done** — a problem report from inside the program: `Help → Report a problem…` shows the description field, an opt-in document name, and the exact payload as a preview, then `Copy`, `Save…` or `Open GitHub issue` (the browser form, body truncated by dropping log lines before the description). The payload is the build identity, system and GPU, mode, document kind, zoom, units, counts, view switches, the last 30 startup-log lines and the user's text; no geometry, no layer, net or part names, no file paths, and every free text passes the privacy redaction while a line that still looks like a path is dropped. The Help page "If something went wrong" gains a three-step section and the guide mirrors it. Tests: the payload names the build, mode and description, the name appears only when switched on, a path is redacted and a path-only log line dropped, and the URL keeps the description when it must drop log lines. Command: `cargo test -p etcharion-ui --lib report`, debug test profile; no board; no timing |
| 0.0.1069 | **done** — a rubber band takes only what its geometry touches: the bounding box became a prefilter and the decision is the object's own shape — a flash by its aperture box, traces and arcs by their centreline grown by half the stroke, a filled region also when it encloses the band. Tests: a diagonal beside the band stays out, a trace crossing it is taken, a region around it is taken, an object outside it stays out. Command: `cargo test -p etcharion-ui --lib picking`, debug test profile; no board; no timing |
| 0.0.1070 | **done** — a mechanical `.gm` stands in for a missing board outline: a set with no border at all takes its first `.gm` mechanical layer as the border, because the panel, the stencil export and the DFM checks read the outline, while a set with its own `.gko` or X2 profile keeps it as a drawing. Tests: the gm becomes the border, an existing outline is kept, another mechanical extension is not adopted. Command: `cargo test -p etcharion-app --bin etcharion-app cli::load`, debug test profile; no board; no timing |
| 0.0.1071 | **done** — the empty template list names where the examples really are: the message pointed at `docs/templates/rezonit-rigid.json`, a path only the source tree has, so an installed build claimed files it does not own; it now says the examples ship in the repository, and the test checks the folder rather than one file. Command: `cargo test -p etcharion-ui --lib profile::editor`, debug test profile; no board; no timing |
| 0.0.1072 | **done** — an installed copy can add the example templates: the five fabricator tables are compiled in, and `Examples…` beside the empty list copies the missing ones into `dfm-templates/`, leaving an edited file alone and reporting how many were written; the import path stays for a fabricator's own table. Tests: every carried example parses as a template, a first pass writes them all, a second writes none and keeps an edit. Command: `cargo test -p etcharion-ui --lib template`, debug test profile; no board; no timing |
| 0.0.1073 | **done** — the projects folder exists before the first save: the launch creates an empty `Documents/Etcharion/Projects`, so a fresh install has the folder the operator looks for, and a failure to create it never stops the start. Test: the folder is created under a temporary Documents and a second launch accepts the existing one. Command: `cargo test -p etcharion-ui --lib files`, debug test profile; no board; no timing |
| 0.0.1074 | **done** — Altium's level export is classified by its name token: `gtl_lev.gbr`, `l2n_lev.gbr`, `gts_lev.gbr` carry the function in the stem while the extension is a plain `.gbr`, so a real fabrication set was classified entirely as `Other`, with no copper, mask, silk, paste or inner layers and an empty stackup; the classic tokens now map to their kinds and `l<number><n\|s>` is inner copper. Tests: top and bottom copper, mask, silk and paste tokens, two inner-plane names, the mechanical token and a plain `.gbr` left `Other`. Command: `cargo test -p etcharion-gerber --lib`, debug test profile; no board; no timing |
| 0.0.1075 | **done** — D-code labels are spaced by the text they carry: the gap was a constant 18 by 10 points, narrower than an eleven-point four-digit code, so a row of pads sharing a code printed a solid band of overlapping glyphs; the gap is the label's own box from its digit count and the interface scale, and the neighbour grid follows a reach instead of one cell. Tests: a wider code needs a wider gap, dense fields keep every label, a closer label is dropped. Command: `cargo test -p etcharion-ui --lib label_cache`, debug test profile; no board; no timing |
| 0.0.1076 | **done** — clear polarity is resolved through a grid: a real Altium mask layer took 30.2 s because 28 531 clear objects (arcs, traces, regions) were tested against 4 681 regions, an aperture outline was rebuilt for every clear flash and containment was asked point by point over the whole set; a two-millimetre grid of clear-ring boxes, one outline per code and a deduplicated ring list brought the whole two-file test set from 58 s to 14.6 s — silkscreen 27.9 s → 0.09 s, the mask layer 30.2 s → 8.2 s, the rest already below a second. Tests: a ring spanning cells is offered once, a clear before the object is ignored, a point inside a clear is covered. Command: `cargo test -p etcharion-gerber --lib`, debug test profile; no board; no timing |
| 0.0.1077 | **done** — the naming corpus is pinned and a rotated pad is checked corner by corner: the layer-name test covers KiCad, CAM350 and OrCAD spellings beside Altium's level names, and the rotated-rectangle round trip compares every corner instead of counting them, so a 30-degree pad that came back axis-aligned fails. Command: `cargo test -p etcharion-gerber --lib`, debug test profile; no board; no timing |
| 0.0.1078 | **done** — an import says when it could not type a layer: when none of the known name spellings matched, the layer stayed `Other` and the picture was quietly wrong; the load summary now names how many layers are untyped and asks for their function. Test: a board with an `Other` layer notes it, a typed one stays silent. Command: `cargo test -p etcharion-app --bin etcharion-app cli::load`, debug test profile; no board; no timing |
| 0.0.1079 | **done** — a repeated clearance stroke is offset once: a soldermask draws the same clearance arc tens of thousands of times, and the polarity pass ran the stroke kernel on every copy; the offset now keys on the width and the path relative to its first point, and a translated copy costs an addition per point. The Altium test set opens in 2.6 s instead of 14.6 s (mask 8.2 → 1.0 s, the second mask 6.6 → 1.4 s). Test: a moved copy of a clear stroke is the same rings shifted. Command: `cargo test -p etcharion-gerber --lib`, debug test profile; no board; no timing |
| 0.0.1080 | **done** — the polarity grid is proven to change nothing but the speed: a property test draws any placement of clear rings, any query box and any object order, and the rings the grid offers are exactly the ones the old linear scan found, compared by their points; a missed ring or a duplicated one fails. The stroke cache is covered by a second test: a translated copy of a clearance is the same rings shifted, with integer nanometre arithmetic. Command: `cargo test -p etcharion-gerber --lib`, debug test profile; no board; no timing |
| 0.0.1081 | **done** — several layers can be picked at once: Shift takes the range between the anchor and the clicked row, Ctrl adds or removes one, a plain click starts over; the active layer stays the last click for new objects, picked rows carry an accent bar beside the active frame, the eye toggles the whole picked set at once, and the minus button asks about all of them with their object count. A new board, a drag reorder or a delete clears the set. The row code moved to `panels/layers/row.rs` to keep the panel under the line limit. Tests: a plain click, a Ctrl toggle in and out, a Shift range in both directions, and a Shift without an anchor. Command: `cargo test -p etcharion-ui --lib selection_tests`, debug test profile; no board; no timing |
| 0.0.1082 | **done** — a picked layer row is a translucent accent band behind its content instead of a bar on the left edge: the bar ran over the visibility dot, which is why the dots of a multi-layer selection looked covered; the dot, the type, the name and the swatches keep their contrast, and the active row's frame still reads above the band. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1083 | **done** — the selection band is drawn only while the primary button is dragging: a release outside the canvas never reaches the canvas widget, and the band used to paint a stale rectangle across the whole view; Esc also drops it with the floating state. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1084 | **done** — crossing drill rings never reach the triangulator: a mask opening is cut by the drills under it, and two holes can cross or nest under one pad; earcut on crossing rings is invalid and left a wedge of the pad unpainted, which is the artifact seen with the soldermask and one drill layer together. A ring whose box meets a ring already taken is dropped — the drill disc covers that opening and the shared lens is all that is lost. Tests: a pad with a drill keeps its ring area, a nearly coincident 0.775 mm hole in a 0.8 mm opening, two identical holes, and two crossing holes. Command: `cargo test -p etcharion-render --lib`, debug test profile; no board; no timing |
| 0.0.1085 | **done** — every drill reports its copper span: `netlist::spans` reuses the connectivity pass's copper index and landing test, so a hole says which copper layers it joins in stack order, its class (`through`, `blind`, `buried`, `npth`, `open`) and its `L1–L4` range, and the UI caches the report on the board's identity and revision instead of rerunning the join while the window is open. Tests: a four-copper board with through, blind, buried and non-plated holes gives one of each class and the right spans, plus an open plated hole. Command: `cargo test -p etcharion-netlist`, debug test profile; no board; no timing |
| 0.0.1086 | **done** — the stackup window follows the approved mockup: top `2D — section` pill, natural-thickness chip and a `2D \| 2.5D` segment with 2.5D disabled until the owner asks; a left card with copper and dielectric totals, layer and drill counts, the transition block and the total; a centre `Kind \| Name \| Thickness` table with colour chips, roles and the editable thickness; the section on the right with its ruler, per-layer captions, outline size and total; and the explanatory footer. No mask row is invented: the model has no mask thickness. The 2.5D cutaway stays out. Tests: the summary content, the window labels and the existing stackup editing. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no board; no timing |
| 0.0.1087 | **done** — the stackup summary card stacks its rows: the window's three columns are a horizontal layout, and the card's frame inherited that direction, so the summary rows and the transitions block were painted on one line and overlapped — and the card grew past its 250 points. The card now states its own vertical layout. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no board; no timing |
| 0.0.1088 | **done** — the stackup section takes the wider column: it was capped at 380 points, so a wide window left the drawing in a narrow strip with empty space beside it; the column now takes 46% of the body, between 340 and 620 points, and the editable table keeps its width. Command: `cargo test -p etcharion-ui --lib stackup`, debug test profile; no board; no timing |
| 0.0.1089 | **done** — the stackup thickness labels are a column: a 0.035 mm band is a few points tall, so labels at band centres overlapped each other and the section header on a 27-layer stack; the labels keep a minimum spacing, are pulled back inside the strip at the bottom, and are joined to their bands by a short leader. Only the thickness is printed — the material repeats every second row and stays in the table. Test: twenty-seven bands in 420 points keep at least a line height between labels and stay inside the strip. Command: `cargo test -p etcharion-ui --lib stackup_section`, debug test profile; no board; no timing |
| 0.0.1090 | **done** — the stackup section line is fine-tuned with the wheel: dragging jumps between pads, so a point between two close holes was unreachable; a notch now moves the line 0.2 mm and Shift a tenth of it, in the wheel's direction, and the hover names the gesture. Test: a notch moves up 0.2 mm, Shift 0.02, the opposite notch moves down. Command: `cargo test -p etcharion-ui --lib stackup_section`, debug test profile; no board; no timing |
| 0.0.1091 | **done** — measure and an armed command replace each other: measure could be armed over Delete, both stayed armed, the ribbon lit both buttons and the status line kept the first command's hint, so a click and the right button meant different things. Arming a command now drops the measure tool, and arming measure drops the pending command, the drawing tools and a panel tab tool. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1092 | **done** — one armed state owns the next click: a single `disarm_all` runs before every armer (commands, flash, text, trace, polygon, round, library, origin, Move, measure, panel tab tools) and on a mode or document switch; Pan and Select drop the armed command instead of leaving it lit but unconfirmable; the panel lights the tab tool it really arms and shows the reason on the rows it refuses; status, ribbon, palette and cursor read one `armed()` answer, the palette row carries the state and a cancel; counts use the same filtered set the edit applies and refused rotates/nudges are reported. Tests: the `Owners` helper (second arm replaces first), the ribbon and palette arming tables, panel refusals, trim and Help-clip ordering; a real Shell transition is not testable without a GPU, the helper seam is. Command: `cargo test -p etcharion-ui --lib`, debug test profile; no board; no timing |
| 0.0.1093 | **done** — Gerber polarity round-trips: the writer wrote a negative layer under `%LPC` and every object under the layer's polarity, while the reader resolves polarity and drops clear objects, so a project save emptied a negative plane; artwork is now always written dark with `%LPD`, each clear object toggles `%LPC`, and layer inversion stays in `FilePolarity`. Tests: a negative layer with a flash reopens intact; a clear region over a pour reopens as a cut hole. Command: `cargo test -p etcharion-gerber`, debug test profile; no board; no timing |
| 0.0.1094 | **done** — an object rewrite keeps its attributes and arc: film compensation grew pads through a path that reset `attributes` and `arc`, stripping `.N` net names and arc hints. The rewrite now carries both through, and the snapshot path still restores snapshot values for undo. Test: a compensated arc keeps its net and arc spec. Command: `cargo test -p etcharion-ops`, debug test profile; no board; no timing |
| 0.0.1095 | **done** — IPC-2581 writes what its reader parses: pads of polygon/outline/macro shapes were referenced but never emitted, stroked polygons were written as filled ones, region holes were never written and the reader deduplicates apertures by shape instead of one per pad. Single-ring shapes go out as contours, unsupported multi-ring shapes are counted and their pads withheld rather than silently dropped, stroked polygons stay polylines, cut-outs are written. Tests: a polygon pad, a stroked polygon, a pour hole, a skipped donut and four pads sharing one aperture. Command: `cargo test -p etcharion-ipc2581`, debug test profile; no board; no timing |
| 0.0.1096 | **done** — Excellon writes routed arcs, polygons and milled regions as G02/G03 and closed routed contours with cut-outs; before, any object that was not a flash or a trace vanished from a saved drill layer. Test: a quarter-circle arc and a milled square reopen at their geometry. Command: `cargo test -p etcharion-excellon`, debug test profile; no board; no timing |
| 0.0.1097 | **done** — aperture macros stop losing geometry silently: primitives the evaluator cannot model are counted per file and reported in the parse stats instead of vanishing, and a rounded-rectangle macro takes its rotation from the tenth parameter or zero rather than from a corner coordinate. Tests: the thermal primitive is counted; the nine-parameter fixture stays axis-aligned with its 1.3 mm corners. Command: `cargo test -p etcharion-gerber --lib`, debug test profile; no board; no timing |
| 0.0.1098 | **done** — board exports subtract the Space origin: the dialog and the CLI passed `datum: None` while the Help promised the Space origin, so a moved datum left every written coordinate absolute. Gerber, NC Drill, ODB++ and IPC-2581 now shift by `origins.space()`, a zero origin writes the raw value, and the Help says it once. Test: a non-zero origin offsets the written coordinate by exactly that origin. Command: `cargo test -p etcharion-app`, debug test profile; no board; no timing |
| 0.0.1099 | **done** — `release` writes the built panel when a spec is present: it gated the panel spec but wrote the source board's layers, so the package carried single-board artwork under a panel manifest. The release now panelizes through the GUI path and writes the panel's layers and drills with the datum rule; the manifest describes what was written. Test: a spec produces the panel's layer count and the manifest agrees. Command: `cargo test -p etcharion-app`, debug test profile; no board; no timing |
| 0.0.1100 | **done** — `export --format` is dispatched and validated: any value that was not ODB++ or IPC-2581 fell through to the Gerber writer, so `ncdrill` and `dxf` silently wrote every layer in the wrong format. Each supported format now reaches its writer and an unknown value is refused before anything is written. Tests: DXF writes one file, NC Drill writes drill layers only, an unknown format fails without writing. Command: `cargo test -p etcharion-app`, debug test profile; no board; no timing |
| 0.0.1101 | **done** — a CLI save keeps the panel and the film: `write_board` built default extras, so `project write`, `library import`, `edit` and the crash recovery dropped the panel spec and the film; they now use `write_board_with` with the extras the load carried. Test: a CLI save round trip keeps both. Command: `cargo test -p etcharion-app`, debug test profile; no board; no timing |
| 0.0.1102 | **done** — `--profile` resolves the app store: the CLI accepted only a file path while the usage and the DFM guide promised the GUI profile store. An identifier or name is looked up in `dfm-profiles.json` before a path is tried, and a missing name fails with the store path named. Tests: a stored profile resolves by name; a missing name names the store. Command: `cargo test -p etcharion-app`, debug test profile; no board; no timing |
| 0.0.1103 | **done** — the Help's datum rule names every board format it covers, DXF included, and the DXF writer subtracts the Space origin like the others. Command: `cargo fmt --all`, debug test profile; no board; no timing, the change is text only |
| 0.0.1104 | **done** — session state survives a restart: the selection filter (categories, per-layer flags, switched-off D-codes and nets) and the stackup section line live in `Layout` — the filter is fitted to the installed stack so a removed layer is dropped and a new one is pickable, the line is clamped to the board — and a scrubbed layout now counts as a change and is written on load, so a home path leaves `layout.json`. `topbar_h`, `toolbar_h` and `show_hud` default to 44, 50 and false instead of zero and true, and the four books read `{}` as an empty book rather than quarantining it. Tests: filter round trip and removed layer, section round trip and clamp, trimmed layout defaults, `{}` per book, home path absent after save. Command: `cargo test -p etcharion-ui --lib layout`, debug test profile; no board; no timing |
| 0.0.1105 | **done** — the documentation matches the program: `docs/shell.md` drops the removed `View → Show`, the old ribbon composition, the vertical split, the wrong `M` key and the missing Library window; `docs/stackup.md` names `View → Chrome → Stackup preview` and describes the role column, the transitions block, the disabled 2.5D and the wheel; `docs/dfm.md` says the examples ship and are compiled in, the CLI reads the profile store, and the rule ids are `via.*`; the guide gains the layer multi-select, the transitions block, the section wheel and the radius wording, and the in-app Help does the same in both locales, including which windows remember their place. Command: `cargo xtask check`, debug test profile; no board; no timing, the change is text only |
| 0.0.1106 | **done** — connectivity and spans are one answer: the netlist joined copper at exact contact while DFM used 2 µm, and DFM derived a hole's span from flash centres while the stackup used the copper geometry, so the same pair and the same hole had two answers. One 2 µm tolerance, one bounds index and one span core live in the netlist and DFM consumes them; a slot uses every point of its shape, not the first. Tests: a 1 µm pair is one conductor in both; a slot landing only at its far end is landed; a region-land pad gives one span. Command: `cargo test -p etcharion-netlist -p etcharion-dfm`, debug test profile; no board; no timing |
| 0.0.1107 | **done** — test points find their nets through the board's index: IPC-D-356 scanned every object per record and every net member per lookup, about 10^9 comparisons on 10 k records over 100 k objects; the reader now queries the spatial tree and a map from object to net. Test: the same records land on the same nets. Command: `cargo test -p etcharion-netlist --lib ipc356`, debug test profile; no board; no timing |
| 0.0.1108 | **done** — ODB++ surfaces keep their meaning: every contour after the first was a hole, so a two-island surface lost one island, and `IB/IS/IE` inner boundaries were never read; islands and holes are now told apart by the records the format defines, the writer round-trips both, and a missing `features` file keeps the matrix layer and its ordinal instead of shifting the stack. Tests: two islands, island plus hole, missing features. Command: `cargo test -p etcharion-odbpp`, debug test profile; no board; no timing |
| 0.0.1109 | **done** — a Gerber block keeps its meaning: replay hardcoded `clear=false` so clear content turned dark, copied attribute ids from the block's discarded pool so `.N` could vanish or point at another object, and never applied the outer `LM/LR/LS` transform to the block's points. Per-object polarity, a remapped attribute set and the transform now survive. Tests: a clear object in a block, an attribute, a mirrored block. Command: `cargo test -p etcharion-gerber --lib`, debug test profile; no board; no timing |
| 0.0.1110 | **done** — a mechanical name keeps its kind: the Gerber classifier called `.gm1` Mechanical while `Layer::new` degraded an unqualified mechanical name to `Graphic`, so the parser test passed and the layer did not. The two agree, and a `.gm1` layer built through `Layer::new` is Mechanical. Command: `cargo test -p etcharion-model --lib`, debug test profile; no board; no timing |
| 0.0.1111 | **done** — the project fallback applies `%TF.FileFunction`: re-parsing sources after a damaged archive member lost the X2 function, so an extensionless mask opened as `Other`. The fallback applies the attribute, tested with a mask that has a FileFunction and no telling extension. Command: `cargo test -p etcharion-project`, debug test profile; no board; no timing |
| 0.0.1112 | **done** — the netlist index is built once per object: one R-tree segment per outline vertex (64 per circular flash) made about 6.4 M segments on a 100 k-pad board; a 20 022-pad, 1 281 408-vertex board now extracts in 0.39 s instead of 17.35 s in a debug build. The connectivity result is unchanged, guarded by the existing netlist tests. Command: `cargo test -p etcharion-netlist`, debug test profile; no board; no timing |
| 0.0.1113 | **done** — object net names survive IPC-2581 and ODB++: both formats dropped the `.N` attribute on save, so a saved netlist lost its names; IPC-2581 writes `<Set net>` on the feature and ODB++ writes the `eda/data` net table with `FID` references, and both read the name back into the same attribute key. Tests: a two-net board round-trips through both formats; an object without a net stays without one. Command: `cargo test -p etcharion-ipc2581 -p etcharion-odbpp`, debug test profile; no board; no timing |
| 0.0.1114 | **done** — one arc sampler and axis-correct offsets: the Gerber parser sampled arcs with its own 8–128 step rule while the model used 2–256 and 50 µm spacing, so the same arc had different points per format; Gerber and the panel now call the model sampler, and `%OF`/`%IO`/`%SR` read each axis's own integer and decimal counts instead of the X format for both. Tests: a quarter arc from Gerber and IPC-2581 has the same vertices; an asymmetric `%FSLAX46Y25` offset lands on the right Y. Command: `cargo test -p etcharion-gerber -p etcharion-ipc2581`, debug test profile; no board; no timing |
| 0.0.1115 | **done** — IPC-2581 component placement is schema-shaped: `<Component>` blocks were written inside `<DictionaryStandard>`, which this reader accepted and a conforming one will not; they now sit in the Step-level placement section, the reader still accepts both layouts, and the written document carries no component under the dictionary. Test: references, positions and pins round-trip and the dictionary is clean. Command: `cargo test -p etcharion-ipc2581`, debug test profile; no board; no timing |
| 0.0.1116 | **done** — aperture macro primitives 6, 7 and 22 are drawn: moiré (concentric rings with a crosshair), thermal (a ring with four spokes and a gap) and lower-left line (a rectangle from its corner with rotation) were counted as dropped; they now emit `MacroShape` geometry sampled with the shared arc sampler, and the dropped counter no longer counts them. Tests: a thermal has its spokes, a moiré its rings, a lower-left line its rectangle. Command: `cargo test -p etcharion-gerber --lib`, debug test profile; no board; no timing |
| 0.0.1117 | **done** — Export, Print, Film compensation, Workspaces and Stencil frames remember where they were: they used bare window builders and reopened centred, while only the stable windows wrote `Layout.windows`; each now has a stable key, restores its rect, saves it on move or resize and clamps a restored rect to the current screen. Tests: the five keys round-trip in the layout, an off-screen rect is clamped; the Help sentence listing the windows that remember their place names them. Command: `cargo test -p etcharion-ui --lib layout`, debug test profile; no board; no timing |
| 0.0.1118 | **done** — the cursor names the armed tool: only Move set an icon, so Measure, Delete, Trim, the origin pick, flash and placement showed the plain arrow while they owned the next click. One `armed::cursor` table maps every armed state — crosshair for the picks and draws, copy for flash and library placement, move and grab for Move, pointing hand for panel tab tools — and the canvas applies it in one place. Test: the full table, with no armed state falling silently to the default arrow. Command: `cargo test -p etcharion-ui --lib armed`, debug test profile; no board; no timing |
| 0.0.1119 | **done** — a legacy grid origin no longer returns: `origin_mm` is the grid origin of layouts older than the board's own origins, read once and adopted when the board has none; nothing wrote it, so every save kept the old number and a board whose grid origin was reset to zero adopted it again. The field is still read for migration but never serialised. Test: an old layout with `origin_mm` opens and adopts it, while a written layout has no such key. Command: `cargo test -p etcharion-ui --lib layout`, debug test profile; no board; no timing |
| 0.0.1120 | **done** — CLI `edit --rotate` turns around the Space origin like the window, not around the object's bounding-box centre; the same command no longer gives different coordinates headless and on screen. Test: a trace whose box centre differs from the datum lands where the datum turn puts it. Command: `cargo test -p etcharion-app`, debug test profile; no board; no timing |
| 0.0.1121 | **done** — the Panel ribbon stops offering edits the panel refuses: Copy, Mirror, Move, Align, Trim and Add placement are gone from the factory (Rotate and Delete stay, they arm the tab tools), and the factory and arrangement tests follow. Command: `cargo test -p etcharion-ui --lib ribbon`, debug test profile; no board; no timing |
| 0.0.1122 | **done** — the palette's cancel row is at the top of the list, reachable without scrolling. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1123 | **done** — the completion note follows the dialog's file plan: ODB++ one folder, IPC-2581 and DXF one file, Gerber and NC Drill one per layer, instead of the writer returning a layer count while the dialog said `Files: 1`. ODB++ and DXF notes are tested. Command: `cargo test -p etcharion-app`, debug test profile; no board; no timing |
| 0.0.1124 | **done** — three tests that could not fail now can: the Gerber round trip compares coordinates, aperture codes and region holes instead of a count and an idempotent byte string; the block-flash budget test replays a block and asserts the refusal; the Excellon rounding test writes 1.234567 mm and reads back its rounded nanometres. Command: `cargo test -p etcharion-gerber -p etcharion-excellon`, debug test profile; no board; no timing |
| 0.0.1125 | **done** — stale prose corrected: the ODB++ reader no longer claims surfaces and arcs are unimplemented, the Gerber writer no longer claims sampled arcs are written as polylines, and `docs/windows.md` lists `stencil-frames.json` among the state files. Command: `cargo xtask check`, debug test profile; no board; no timing, the change is text only |
| 0.0.1126 | **done** — the stencil has a fiducial layer type: `LayerType::Fiducial` (kind `Other`, no side, its own name in both languages and a neutral colour), so the layer is a real part of the board and is saved with the project. Command: `cargo test -p etcharion-model --lib`, debug test profile; no board; no timing |
| 0.0.1127 | **done** — the fiducial layer is created and filled as one undoable operation: `ensure_fiducial_layer` adds the layer on the source board, `collect_fiducials` copies each picked flash with its exact aperture shape and point, reusing one target aperture per shape and skipping a non-flash or an aperture-less pad with a count, and `panel_to_source` maps a panel point back through the instance that contains it so the layer stays in source coordinates. Tests: one shared aperture with two objects, skip reports, a panel offset and a point outside every instance. Command: `cargo test -p etcharion-ops`, debug test profile; no board; no timing |
| 0.0.1128 | **done** — the Stencil mode offers the two tools: `Fiducial layer` creates and selects the layer, `Collect fiducials` arms click and rubber-band picking; when a built panel is in front the source is asked once per session (`Board` or `Panel`), and the layer appears in the Stencil list and in the export scope. A built panel inherits the layer and its objects. Tests: the question, the list membership and the panel inheritance. Command: `cargo test -p etcharion-ui --lib stencil`, debug test profile; no board; no timing |
| 0.0.1129 | **done** — the stencil package carries the fiducials in their own file: `Fiducials.gbr` is written from the stencil datum beside the selected layers and `Frame.gbr`, and the dialog's file count and progress include it when the layer exists, is visible and holds objects. Tests: the file appears and is counted; without the layer nothing extra is written. Command: `cargo test -p etcharion-app`, debug test profile; no board; no timing |
| 0.0.1130 | **done** — the feature is documented: the Stencil Help page names both tools, the source question and the extra file in both languages, and `docs/stencil.md` does the same. Command: `cargo xtask check`, debug test profile; no board; no timing, the change is text only |
| 0.0.1131 | **done** — the fiducial collection arms and creates its layer: it went through `arm_pending`, which refuses every command while a built panel is in front, so with the panel open the tool did nothing and the status kept the Select hint; the fiducial command writes the source board and is now exempt. Confirming the picks also creates the fiducial layer when it is absent, and the tool has its own fiducial icon instead of the aperture outline. Command: `cargo test -p etcharion-ui --lib`, debug test profile; no board; no timing |
| 0.0.1132 | **done** — the Stencil layer list reorders by dragging: the list discarded the drag state, so its rows could not be arranged like the CAM stack although the order is the board's own; a grip drag lands on the row under the pointer and moves the layer to that board index as one undo step. Command: `cargo test -p etcharion-ui --lib ribbon`, debug test profile; no board; no timing |
| 0.0.1133 | **done** — the hint band takes the height its rows need: it kept four rows and scrolled anything longer, so an armed command, a wrapped hint, the source question and the saved note crowded into a bar at the bottom. The band is placed from the height it drew last frame, pays for the growth out of the panels above (Coords moves up, the layer list keeps what is left, never under its minimum), and scrolls only past that cap; a repaint closes the one-frame lag and a point of slack keeps the bar from flickering. Command: `cargo test -p etcharion-ui --lib layout::geometry`, debug test profile; no board; no timing |
| 0.0.1134 | **done** — choosing the fiducial tool takes the click: `Collect fiducials` asked Board/Panel and returned before arming, so a command chosen earlier kept the right button and the confirm opened a Stencil aperture with no fiducial layer. The tool now disarms first, `Fiducial layer` does the same, and the ribbon row lights while the collection waits for picks. Command: `cargo test -p etcharion-ui --lib toolbar`, debug test profile; no board; no timing |
| 0.0.1135 | **done** — the connectivity pass waits for a mode that reads it: `refresh_nets` ran after every edit in every mode, so a fiducial layer made in Stencil started a board-wide extraction (the status line read "extracting the nets") that the cut job never uses. Stencil and Panel now skip it unless the net-name labels, the net gate of the selection filter or the dock's Nets tab are on; CAM and DFM are unchanged. Tests: the tab helper. Command: `cargo test -p etcharion-ui --lib sections`, debug test profile; no board; no timing |
| 0.0.1136 | **done** — confirming a fiducial collection no longer leaves an empty layer: the layer was ensured before the picks were copied, so a set every pick was refused for produced the row and nothing else. The collection writes the layer itself, and only when it has objects; an empty set now reports added 0 and skipped N on the unchanged board. Command: `cargo test -p etcharion-ui --lib fiducial`, debug test profile; no board; no timing |
| 0.0.1137 | **done** — the Fiducial layer tool arms the collection: it only made the row and selected it, so pressing it showed the note for a moment, rebuilt the scene and left Select armed. It now brings the layer forward and arms the pick in one step, the confirm writes the layer with the pads, and a press on a board that already has the layer asks for no rebuild. The tool hint, Help and `docs/stencil.md` say so. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1138 | **done** — `H` stands the cursor on the middle of the job: the hand tool moves to `P`, since the owner pans with the wheel, and `H` puts the middle of the outline (the panel when one is built, else the visible layers) under the pointer by panning the camera, so an armed origin needs one click; off the canvas the view centres and asks the warp for the cursor. Tests: the hidden-layer and outline centres, the key split. Command: `cargo test -p etcharion-ui --lib canvas`, debug test profile; no board; no timing |
| 0.0.1139 | **done** — the Stencil ribbon carries one fiducial tool: `Collect fiducials` creates the layer on confirm and adds to an existing one, and `Fiducial layer` (the empty row without picking) stays switched off in the catalogue. Help and `docs/stencil.md` name the one tool. Command: `cargo test -p etcharion-ui --lib ribbon`, debug test profile; no board; no timing |
| 0.0.1140 | **done** — `H` moves the cursor, not the board: the first cut panned the camera so the centre landed under a still pointer, which reads as the layers sliding away. The command now centres the view on the middle of the outline and asks the cursor to join it; that one request may use the pointer helper with the Input setting off, since pressing the key is the operator asking for the move, while typed coordinates keep following the setting. On Wayland with no helper the view still centres and only the pointer stays put. Tests: a forced request runs the helper with the setting off. Command: `cargo test -p etcharion-ui --lib pointer`, debug test profile; no board; no timing |
| 0.0.1141 | **done** — `H` leaves a fitted board alone: recentring the camera as well moved the layers under a cursor that was already near the middle, which read as the key doing nothing to the cursor. The aim point is the outline's middle on the current screen; when it is on the canvas only the pointer moves, and the camera recentres only for a point off screen or in a zoomed view. Tests: a visible centre keeps the camera, an off-screen one recentres and aims at the middle. Command: `cargo test -p etcharion-ui --lib canvas`, debug test profile; no board; no timing |
| 0.0.1142 | **done** — Enter in a coordinate field moves the cursor: the commit warped only while the Input helper was allowed, and its target was the window centre rather than the canvas centre, so the pointer could land beside the figure. The target is now the canvas centre, where the camera draws the point, and Enter uses the same forced helper as `H`; a release that ends the edit by itself still follows the setting. The Preferences hint says which commands move the pointer regardless. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1143 | **done** — coordinate entry no longer moves the board while it is typed: the follow step centred the camera on every changed digit, so the layers panned under the field. The card now remembers the figure and the commit (Enter, release or focus loss) applies it once - camera to the point, pointer to the canvas centre - and Enter is the direct cursor command. The card's hint and the shell guide say so. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1144 | **done** — a typed coordinate is exact: the helper lands within a pixel, so at a deep zoom the readout showed 0.0002 for a requested 0, and a click sampled that difference, while object snapping could pull the point to a vertex 0.1 mm away. The camera is now nudged by the landing residual so the figure sits exactly under the pointer, and the first click at that spot commits the figure instead of the snapped point. Tests: the click tolerance. Command: `cargo test -p etcharion-ui --lib committed_figure`, debug test profile; no board; no timing |
| 0.0.1145 | **done** — a stored Stencil ribbon loses the second fiducial tool once: one logical pass per commit, `ribbons` keeps an arrangement a file already holds, and adoption had appended both tools to the owner's row, so the factory change of 0.0.1139 never reached it. The load now drops `fiducial_layer` into the hidden list when the stored order carries both, records the run in `ribbon_fiducial_merged`, and leaves a deliberate re-add alone on later starts. Tests: the merge and its second run, the full UI suite. Command: `cargo test -p etcharion-ui --lib`, debug test profile; no board; no timing |
| 0.0.1146 | **done** — the stencil datum leaves no project outline behind: the marks drew the project origin dim whenever it was not the datum, so after setting the stencil origin Stencil still showed a ring at `space`. The project origin is now drawn only when it is the datum; in Stencil the stencil marker is the one solid cross and the dim shapes are the mode's own others. Tests: space and stencil in both modes, grid/film/panel dim markers. Command: `cargo test -p etcharion-ui --lib origin`, debug test profile; no board; no timing |
| 0.0.1147 | **done** — Help follows the keys and the coordinate card: the window and navigation pages still called Pan `H`, the reference terms listed `V` / `H`, and the Coords page did not say that a typed figure is applied on Enter. Both locales name Pan `P`, `H` as the key that puts the middle of the board under the cursor, and the Coords page says the view stands still while a value is typed and `Enter` takes the camera and the cursor to it. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1148 | **done** — the dependency lock is refreshed after the system and Rust update: `cargo update` moved the patch levels (wgpu 30.0.1 → 30.0.2, zip 9.1 → 9.9, zstd, image, uuid, zerocopy and the rest), and the yanked `async-executor` 1.14.0 became 1.14.1, so `cargo deny` no longer warns about it; advisories, bans and licenses stay green. The toolchain is the pinned 1.99.1, not the system's, so the compiler the program builds with did not change. Per-crate suites: model 116, geom 17, gerber 87, excellon 33, odbpp 48, ipc2581 26, project 57, ops 245, netlist 19, dfm 214, diff 16, render 59, i18n 9, ui 1068, app 108 — 2114 passed, 0 failed. Command: `cargo test -p <crate>` for each member, debug test profile; no board; no timing |
| 0.0.1149 | **done** — the export options are stored: `ExportOptions` (units mm/mil, Gerber names as-is/Protel, X2 attributes, drill zeros, one or separate drill files, routed or G85 slots, DXF units) lives in `layout.json` with serde defaults that equal the bytes the writers produce today, so nothing changes until a control is added; a layout from before the key opens on those defaults, and a file written by a later build that gains a key still reads. Test: the round trip, the trimmed file and the stored names. Command: `cargo test -p etcharion-ui --lib layout`, debug test profile; no board; no timing |
| 0.0.1150 | **done** — Gerber export reads its first two options: `Protel` names each file by the layer's canonical extension (`.gtl/.gbl/.gts/…`) instead of `.gbr`, and turning the X2 attributes off writes the same artwork with only `FilePolarity` and `GenerationSoftware`, so a consumer that refuses attributes still gets a valid file. The dialog passes the saved options through the export hook; the CLI still runs on the pinned defaults until its flags land. Tests: the Protel names, the stripped attributes, and the unchanged default path. Command: `cargo test -p etcharion-app`, debug test profile; no board; no timing |
| 0.0.1151 | **done** — the inspector keeps the mode's own panel: a library row picked by `Add to library` in the aperture editor (the "Custom pad" card) was tested before the DFM checklist and the Stencil and Panel summaries, so it replaced them in every mode and no action cleared it. The mode panels now come first, and a library row is a selection like any other: Esc, a board click, a command that collects objects or a mode change leaves it. Command: `cargo test -p etcharion-ui --lib`, debug test profile; no board; no timing |
| 0.0.1152 | **done** — Move and Copy land on the snap: the drag read the raw pointer and the board was translated by a float delta, so grid and object snapping did nothing and a move could only be eyeballed. Both ends of the gesture now go through `snap_point`, the same rule a measure or a trace follows, so a grabbed point and its drop are grid nodes (or the object under the pointer) and the translation between them is a whole step when only the grid is on. The preview and the status delta show the snapped figure. Command: `cargo test -p etcharion-ui --lib`, debug test profile; no board; no timing |
| 0.0.1153 | **done** — a Move or Copy lands the grabbed point on a grid node: the first cut snapped both ends, so the translation was a whole step but the selection kept its fractional offset and still stopped between nodes. The grab now keeps the raw point the operator took hold of and only the drop is snapped, with the grid alone — the selection is still in the pick index during the drag, so object snap would grab the pointer with the selection's own vertices. Tests: the full UI suite. Command: `cargo test -p etcharion-ui --lib`, debug test profile; no board; no timing |
| 0.0.1154 | **done** — the grid origin is the working datum: the film box, the panel array and the stencil datum follow it until each is set on its own and follow it again after a reset, while an explicit origin keeps its point; the grid itself still follows Space until set. The stencil export and its status key read from the stencil origin, else the grid, else Space. Tests: the fallbacks and overrides in the model, the datum key in Stencil. Command: `cargo test -p etcharion-model --lib origins`, debug test profile; no board; no timing |
| 0.0.1155 | **done** — the export options live in the layout: the dialog already read `layout.export_options`, but the field itself was left out of the tree, so the choices were forgotten between runs and the tree at that commit did not build. The key is `serde(default)`, so a layout written before it opens on the pinned bytes. Tests: a round trip, a file without the key, and the stored names in `layout_load_tests`. Command: `cargo test -p etcharion-ui --lib layout`, debug test profile; no board; no timing |
| 0.0.1156 | **done** — a stencil frame can be exported alone: the frame is tooling and is not a row in the layer list, so unticking the paste left the run button disabled and the dialog refused with "выберите хотя бы один слой". The frame now counts as the selection for the stencil Gerber run, and an empty tick list with a readable frame writes just `Frame.gbr`. Tests: the run predicate with and without a frame, and the empty-selection refusal without one. Command: `cargo test -p etcharion-ui --lib export`, debug test profile; no board; no timing |
| 0.0.1157 | **done** — an export never replaces a file already in the folder: `Frame.gbr` from the job or an earlier run stays, and the new file takes `Frame-1.gbr`, then `Frame-2.gbr`. The writer used to call `fs::write` straight on the target, so exporting a stencil into a customer folder silently destroyed its own `Frame.gbr` — and a viewer that had the old frame loaded showed it beside the newly written paste. Tests: the first and second step-aside, the untouched original, and a free name used as is. Command: `cargo test -p etcharion-app --bin etcharion-app an_existing_file_is_not_replaced`, debug test profile; no board; no timing |
| 0.0.1158 | **done** — the export report names the datum point, not only its origin: `координаты от: Начало трафарета · 179.252 · 149.910 mm`. Every format writes from a datum, and a job that already holds the board at another origin needs that vector to shift the import; the note for a board export now carries it too. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1159 | **done** — Excellon units and zero suppression: `mm`/`mil` and `decimal`/`leading`/`trailing`. A mil file is an `INCH` document with four decimals, so the last digit is 0.1 mil and the geometry is never rounded to a mil; a fixed file states `;FILE_FORMAT=3:3` (mm) or `2:4` (in) and suppresses the end its header names, which the reader pads back. The defaults are the bytes of before, so the golden tests did not move. Tests: a round trip of all six format pairs, the inch header and a 0.0315 in tool, and the LZ/TZ fields. Command: `cargo test -p etcharion-excellon`, debug test profile; no board; no timing |
| 0.0.1160 | **done** — the export dialog opens at 800 × 560, the height of its content, instead of 680: a board with five layers left a band of empty window under the buttons, and the layer table already scrolls when a board has more rows than fit. A remembered 800 × 680 was never dragged and is replaced once; any other remembered size is kept. Tests: the default and the one-time replacement. Command: `cargo test -p etcharion-ui --lib export`, debug test profile; no board; no timing |
| 0.0.1161 | **done** — Gerber coordinate precision 4:4, 4:5 or 4:6: the integer part stays four digits, the fraction is four, five or six, and the coordinates are rounded to that unit (0.1 µm, 0.01 µm, 1 nm). Aperture sizes are decimal millimetres and do not depend on the format. 4:6 is the default and the bytes of before; the choice lives in `export_options.gerber_precision` and reaches the writer through the dialog and the CLI hook. Tests: all three headers and the rounded coordinates read back through the parser. Command: `cargo test -p etcharion-gerber`, debug test profile; no board; no timing |
| 0.0.1162 | **done** — Gerber units `mm` or `mil`: a mil package is an inch file (`%MOIN`), with coordinates *and* aperture sizes in inches, because an aperture definition is in the file's unit. The precision stays 4:4/4:5/4:6, so a 4:6 inch file rounds to 1e-6 in (25.4 nm); a 1 mm tool reads back within 1 µm of its size. Millimetres are the default and the bytes of before. Tests: the inch header, a 0.039370 in tool, a 25.4 mm point exactly, and the tool read back within tolerance. Command: `cargo test -p etcharion-gerber`, debug test profile; no board; no timing |
| 0.0.1163 | **done** — an imported layer is named without the artwork extension: `sample.GTP.gbr` becomes `sample.GTP`, so a later export does not write `sample.GTP.gbr.gbr`. Only the format suffixes (`.gbr`, `.drl`, `.txt`) are dropped; Altium's function extension is part of the name (`sample.GTP`) and stays. Tests: the four suffixes and the function extension. Command: `cargo test -p etcharion-app --bin etcharion-app a_layer_is_named_without`, debug test profile; no board; no timing |
| 0.0.1164 | **done** — a function extension becomes part of the layer name instead of staying an extension: `sample.GTP` is the layer `sample-GTP`, `panel.gm1` is `panel-gm1`, and `sample.gtp.gbr` is `sample-gtp`. The file is classified from its real name before the rename, so `.gtp` still means Paste Top; a `%LN` name in the file wins over both. Tests: the format and function suffixes, the lowercase pair, and an extension-less name. Command: `cargo test -p etcharion-app --bin etcharion-app layer_name`, debug test profile; no board; no timing |
| 0.0.1165 | **done** — NC Drill can write one file for the whole board: the tools of both plating kinds share a table, `;TYPE=PLATED` and `;TYPE=NON_PLATED` stand above their groups in the header, and the file is named after its folder (`board.drl`). Slots can be `G85`: a straight two-point slot becomes one `X..Y..G85X..Y..` line, while arcs, polygons and regions stay routed. Separate files and routed slots are the defaults and the bytes of before. Tests: the G85 line reads back as a slot, the merged file carries both sections and both types, the writer puts one file in the folder. Command: `cargo test -p etcharion-excellon`, debug test profile; no board; no timing |
| 0.0.1166 | **done** — DXF units `mm` or `mil`: `$INSUNITS` is 4 or 9, and a mil drawing writes every coordinate in mils (1 mm = 39.3701). The reader now understands a `9` unit too, which it used to read as millimetres. Millimetres are the default and the bytes of before. Tests: the header and a 2 × 3 mm point at 78.7402 × 118.1102. Command: `cargo test -p etcharion-app --bin etcharion-app mil_drawing`, debug test profile; no board; no timing |
| 0.0.1167 | **done** — the CLI export reads the same options as the dialog: `--units mm|mil` (Gerber and drill), `--gerber-names as-is|protel`, `--gerber-precision 4:4|4:5|4:6`, `--no-x2-attributes`, `--drill-zeros decimal|leading|trailing`, `--drill-files separate|single`, `--drill-slots routed|g85` and `--dxf-units mm|mil`. Flags override the defaults; without flags the bytes stay the pinned ones, and an unknown option or value is refused with exit code 2. Tests: the whole flag set reaches `ExportOptions`, a wrong unit and an unknown option are refused. Command: `cargo test -p etcharion-app --bin etcharion-app export_flag`, debug test profile; no board; no timing |
| 0.0.1168 | **done** — the export dialog carries its options: a quiet line under the format cards with segmented choices — Gerber units, `4:4/4:5/4:6` precision, names and X2 attributes; NC Drill units, zeros, one-file mode and G85 slots; DXF units. The line is shown only for the formats that have options, and the file count and progress read one file when the drill is written as one document. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1169 | **done** — the export options are documented where the formats are: a writer-options table in `docs/formats/gerber.md` and `docs/formats/excellon.md` (units, precision, names, X2; units, zeros, one file, G85), the Help text for the dialog in both languages, and the export section of `docs/help-guide.md` (the options line, the one-file drill, and files that step aside instead of being replaced). Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1170 | **done** — a third naming choice, `KiCad`: `sample-GTP` becomes `sample-F_Paste.gbr`, copper is `-F_Cu`/`-B_Cu`/`-In1_Cu`, masks, silkscreen and `-Edge_Cuts` follow the same table, and a drill layer is `-PTH.drl` or `-NPTH.drl` from its tools. The picker offers it beside `как у слоя` and `Protel`, and the CLI takes `--gerber-names kicad`. Tests: a four-layer package with the KiCad names. Command: `cargo test -p etcharion-app --bin etcharion-app kicad`, debug test profile; no board; no timing |
| 0.0.1171 | **done** — the drill field format is a choice: `авто` (3:3 in millimetres, 2:4 in inches), `2:4` or `3:3`, applied to the `;FILE_FORMAT` header and to the fixed field itself; a decimal file writes that many fraction digits too. `авто` is the default and the bytes of before; the dialog shows the group after the zeros, and the CLI takes `--drill-format auto|2:4|3:3`. Tests: a 2:4 file states its format and reads 10 × 20 mm back. Command: `cargo test -p etcharion-excellon the_field`, debug test profile; no board; no timing |
| 0.0.1172 | **done** — the documentation names the two new choices: the Gerber names table lists `KiCad` with the `-F_Cu`/`-Paste`/`-Edge_Cuts`/`-In1_Cu` forms, and the Help and the guide name it beside `как у слоя` and `Protel`. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1173 | **done** — the project instructions are in English and carry the rules that were kept in the session notes: export defaults are the committed bytes, `mm`/`mil` only, Gerber `4:4/4:5/4:6`, drill `2:4/3:3/auto`, `;TYPE` sections and `G85`, never overwrite an export file, import names lose the format suffix, and everything is built from the datum; build and delivery, subagents and the way to answer the owner are written down too. `check-panics` now looks for the English sentence the file carries. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1174 | **done** — Stencil is a document of its own. Entering the mode copies the target, `Source` or `Panel`, and every paste, opening, fiducial and drawing edit lands in that copy; CAM and DFM keep editing the source and never see it. The copy is written into the project beside the board (`stencil/` members and a manifest block) and restored on open, a CAM import carries it through unchanged, each document has its own undo stack and saved-depth marker, and closing the compiled changes asks about an unsaved stencil edit. The export scope follows the document in front. Tests: a stencil document with a paste layer and a stencil origin round-trips beside an unchanged board; the export scope names each document; the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1175 | **done** — a stencil block whose member is missing or whose side-car cannot be read is dropped instead of failing the archive; the board still opens, and a project without a stencil reads with none. Tests: the project suite. Command: `cargo test -p etcharion-project`, debug test profile; no board; no timing |
| 0.0.1176 | **done** — the panel is stored in the project as the array it was built into: `panel/` members with a layer side-car, its origins and library, and the summary and metrics frozen with the build. The reader shows the stored array and falls back to rebuilding from `board.panel_spec` for older archives; the source revision check still marks it stale in the session and Build replaces it. Saving and the recovery copy write both derived documents. Tests: a stored panel with six V-cut seams round-trips with its summary and metrics beside an unchanged source; the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1177 | **done** — the connectivity pass is documented where it is asked for: the frame, a load, a document switch and a panel build, with its three early exits (mode does not read nets, cached board revision, same board already running) and the separate `Extract nets` job in DFM. No behaviour changed. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1178 | **done** — connectivity is built only when `Extract nets` in DFM is pressed. The frame, a load, a document switch and a panel build now only forget answers whose board moved; nothing starts a pass by itself. The answers carry the exact board identity and revision, a finished pass is dropped if the board moved while it ran, and an edit clears the cache so the net gate never uses a stale net. `JobKind::Nets` and the separate count job are gone; the extractor worker serves the command. Tests: the cache drops an edited board's answers and a new board at revision zero gets its own; the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1179 | **done** — the workspace moves to Rust 1.100.1 from the pinned 1.99.1. 1.100.1 is the stable point release that fixes the `Iterator` inference regression in 1.100.0; the 1.100 Cargo work on build-directory layout and cache collisions is the reason to move, not a language feature. The pin, all nine CI toolchain rows, the README and the environment table now name 1.100.1; the MSRV stays 1.95 because no new API is used. The new `needless_range_loop` clippy lint found one index loop in a DFM drill test, now an `iter_mut().take`. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1180 | **done** — the stored panel is a full board: move, copy, mirror, align, trim, oversize, quick part, drawing, placement and the aperture tools edit it, the read-only guard, the top-bar badge and the ribbon refusals are gone, and the project saves those edits. Each document (source, panel, stencil) has its own undo stack and saved-depth marker, so a panel edit is never replayed on the source and a close asks about any unsaved document. Build replaces the array, resets its steps and marks the project dirty; undo in Panel takes the last tab step or, when there is none, the last board edit. Tests: the datum edit on a stored panel is accepted, Panel keeps the board edits its old ribbon saved, and the trim row applies in all four modes; the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1181 | **done** — Trim's `Object` mode is the CAM gesture: a click removes the piece of a trace or arc between its two nearest crossings with other visible line objects, ends stay on the crossings and the whole span is one undo step. A piece without a crossing on both sides opens the `Cut trace` form, a region keeps its two-click `Cut region` slit, and a flash is refused. The tool stays armed for the next segment; the right button leaves it, and the status line says how many pieces came back. Tests: two guides bound a horizontal trace and the middle is removed with one undo, while a single guide records nothing. Command: `cargo test -p etcharion-ops trim`, debug test profile; no board; no timing |
| 0.0.1182 | **done** — Trim is one tool with one click gesture: a click on a trace, arc or region removes the piece between its two nearest crossings, and a click on empty space starts a cut line that the second click ends. The `Object | Line` menu and strip are gone, the right button applies a finished line or leaves when none started, and a piece without two crossings is refused in the status line instead of opening a form. A span bounded only by the object's own ends removes the whole object, so a stray V-cut seam can be deleted. The typed cut form stays in the command list. Tests: a span between guides, a single guide that records nothing, and a seam bounded only by its ends; the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1183 | **done** — the built panel's Info card is the whole Info: the generic object rows no longer follow the summary and mix two styles, and the scroll area takes the width it actually has instead of letting its bar cover the text. The object under the pointer is still named in the status line. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1184 | **done** — Trim prefers a trace or arc over a region at the same point: a pour or a cutout covers the cursor, but a click aimed at a line trims the line. A region is chosen only when no line is under the cursor. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1185 | **done** — Trim picks its target at the raw pointer, not at the snapped point. Object snap could land on the nearest edge, so a click aimed at a V-cut line trimmed the rail border instead; the chosen world point is still used for a cut line, where grid snap is wanted. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1186 | **done** — a region's cutout holes now bound a Trim span. A V-cut seam crossing a routed opening was unbounded because only the region's outer ring was read; the hole rings, including their closing edge, are scanned too, so the part of the seam over the opening can be removed. Tests: a seam crossing a rectangular hole is cut at the two hole edges. Command: `cargo test -p etcharion-ops trim`, debug test profile; no board; no timing |
| 0.0.1187 | **done** — a V-cut seam is clipped to material before it reaches the panel. Each full-width scribe is split at the source outline edges and a span is kept only where a probe just inside the stroke on both sides is board material; a top-edge notch or an internal cutout therefore leaves a gap in the score instead of a line across air. The source outline is read as its segment soup, because a Gerber edge is often a run of two-point strokes rather than one closed ring. The inner border is not treated as material, since it can cross the air a cutout leaves. Tests: a 2 x 2 panel of a notched board has no seam across either notch and keeps the scored parts around them; the panel suite. Command: `cargo test -p etcharion-ops panel`, debug test profile; no board; no timing |
| 0.0.1188 | **done** — the panel edge follows the rails. `Panel_Outline` is a full rectangle only when rails surround the field; with rails on one axis it is one U per rail, and a side without a rail is left to the source outlines instead of a straight frame through air. `Panel_Inner_Border` omits a box side on a panel edge without a rail for the same reason; internal sides and sides against a rail stay, and rails-all arrays keep their full rectangles. Tests: a 2 x 2 V-cut array with top and bottom rails has two rail U's and no box side framing the field edges; the panel suite. Command: `cargo test -p etcharion-ops panel`, debug test profile; no board; no timing |
| 0.0.1189 | **done** — the rectangular `Panel_Inner_Border` is gone. It was a workaround for scoring a non-rectangular board along the cell edge, but a box side over an inset or a cutout was a line through air and duplicated the V-cut where material existed. The scribe's material clipping is the one rule now; `Boxed` stays zero and its Info row disappears. Tests: the panel suite. Command: `cargo test -p etcharion-ops panel`, debug test profile; no board; no timing |
| 0.0.1190 | **done** — Panel's Info reads like CAM and Stencil: the hero card and the plain grid with Instances, Fiducial, pads, V-cut, Size and Boxed are gone, and the field table (Layers, Findings, Netlist, Parts, Board, Drawing) is the one body. The panel build numbers stay in the Panelize panel, where the array and result cards already show them. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1191 | **done** — the rail's inner edge is back. Removing `Panel_Inner_Border` entirely (0.0.1189) left the rails open where the clipped scribe stopped at a board notch; the border now draws only the sides against a rail, where the rail is material even over the notch. Internal sides and sides on a no-rail panel edge stay absent, so the extra line and the outer frames do not return. Tests: a 2 x 2 V-cut array with top and bottom rails has two outline U's, four rail inner sides and no vertical frame at the field edges; the panel suite. Command: `cargo test -p etcharion-ops panel`, debug test profile; no board; no timing |
| 0.0.1192 | **done** — Delete keeps the tabs already selected. Pressing Delete or the Delete-tabs row after a Select used to arm a fresh tool and throw the pick set away, so only one tab could be chosen; the picks and the last clicked tab are now handed to Delete, and all of them are suppressed or removed in one step. A box over several generated bridges then Delete still carries every key. Tests: a box selection carried into Delete suppresses every picked bridge as one undo step; the tab suite. Command: `cargo test -p etcharion-ui a_selection_carries`, debug test profile; no board; no timing |
| 0.0.1193 | **done** — Delete follows the rule again: the command is armed first, the tabs are picked second and the right button confirms. A selection made with Select is no longer carried into Delete. The reason several tabs looked unavailable was the overlay: it outlined only the last pick, although the tool held the whole set. Every picked tab is outlined now, so a Delete set of generated bridges reads as a set and the right button removes all of them in one step. Tests: two point picks add two derived bridges to the Delete set; the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1194 | **done** — `Panel_Rails` and `Panel_Route` take the outline colour set, so the rail rectangles and the routed array edge read in the same yellow as `Panel_Outline` and the V-cut/mouse-bite marks instead of the generic mechanical grey. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1195 | **done** — `serde_json` 1.0.154 -> 1.0.157 for RUSTSEC-2026-0649 and RUSTSEC-2026-0650, which the gate began reporting against the locked version; no API or behaviour change in the workspace. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1196 | **done** — ODB++ hole contours are cut out of their island. Some writers give a hole as `OB x y H` instead of an `IB` inner boundary; the reader took every `OB` for a new island, so a letter's counter or a pad opening was painted over the shape. `H` outer boundaries now attach to the island before them as holes, and their `OS` segments extend the hole. On the real sample ODB++ archive the top silkscreen goes from 4 998 flat regions to 3 islands carrying 7 cut-out counters, and the top copper carries 128 holes that used to be separate filled regions. Tests: a hole outer boundary becomes one hole of the island, not a second region; the reader suite. Command: `cargo test -p etcharion-odbpp`, debug test profile; no board; no timing |
| 0.0.1197 | **done** — ODB++ holes are placed by containment. The hole contours of a surface (`IB` and `OB ... H`) do not follow their island: a writer may collect every hole at the end, after all islands, so attaching each to the last island put the counters of `0`, `P`, `D`, `A` outside their glyph and left them filled. The holes now wait until `SE` and join the island whose outer ring contains them; a hole no island contains is dropped rather than painted outside. On the real sample archive all 7 letter counters of the top silkscreen land inside their glyph, and the `0`, `P`, `D` and `A` render open. Tests: a hole written after two islands joins the containing one, not the last; the reader suite. Command: `cargo test -p etcharion-odbpp` plus a `shot` of the real silk at 1200x1800; debug test profile and release renderer; one board; no timing |
| 0.0.1198 | **done** — A panel cell follows the board outline. The cell was measured by the source drawing, so the sample top-silkscreen marker past the right edge widened a 1 x 2 array from 177.04 to 197.61 mm and put the marker in the rail; the cell now takes `outline_bounds` and falls back to the drawing only when the board has no outline. An object that is not wholly inside the outline is not copied into an instance, so a line crossing the edge is dropped rather than left hanging over the rail; a flash is placed by its centre so a castellated pad at the edge survives. Altium's ODB++ board shape (`KEEP-OUT_LAYER__BOARD`, written as `TYPE=DOCUMENT`) is typed as the outline so the archive has a border at all. Tests: a 20 x 10 outline with a silk marker at 25..30 mm makes a 20 x 10 cell and drops both marker lines; the existing panel suite; `KEEP-OUT_LAYER__BOARD` classifies as outline. Command: `cargo test -p etcharion-ops` and `cargo test -p etcharion-odbpp`, debug test profile; no board; no timing |
| 0.0.1199 | **done** — disclosure markers come from the bundled icon face. The DFM Setup row drew `⌄` once open, which no text face carries, so the marker became an empty box; the export group and the inspector's pins row used `▸/▾`, which fall back the same way. All three use `ICON_CHEVRON_DOWN` / `ICON_CHEVRON_RIGHT` now. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1200 | **done** — the Reports footer is pinned below the table. The table was given a fixed slice of the window and Save/Print was drawn after it, so the table's column dividers ran through the footer and the detail line; the footer is a bottom panel now and the table takes exactly the height that is left. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1201 | **done** — the Selection Filter's Parts table sorts by column. A double click on a caption walks board order, ascending, descending and back; reference and name compare naturally (`C2` before `C10`), positions and angle numerically, side as Bottom, Inner, None, Top. The order applies after the search and is cached with it. Tests: the caption cycle, natural digit runs, and a column order that returns to board order. Command: `cargo test -p etcharion-ui parts_table`, debug test profile; no board; no timing |
| 0.0.1202 | **done** — the colour set for the board edge is named `Border` (ru: `Граница`), matching the layer type; it read `Outline` while every other place calls it the border. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1203 | **done** — a resting control keeps a surface and an edge in every theme. Buttons and combo boxes were flat until the pointer hovered them, so in Dark a control disappeared into the panel; the field fill and the panel stroke now read at rest. Tests: the theme test asserts a non-transparent surface and a visible edge for Dark, Midnight and Light. Command: `cargo test -p etcharion-ui a_resting_control`, debug test profile; no board; no timing |
| 0.0.1204 | **done** — the toolbar placement setting works. The band was always centred; `Full`, `Left` and `Centered` now mean a full-width band at the left margin, a row-width band at the left margin, and a row-width band in the middle. `Full` is the default, so a stored layout that chose it gets the full-width band; `Centered` keeps the old floating look. Tests: the placement spans, hugs and centres at 1424 points. Command: `cargo test -p etcharion-ui the_band_follows`, debug test profile; no board; no timing |
| 0.0.1205 | **done** — Report a problem shows the log it has. The preview carried 30 lines and the window left a band of empty space under the buttons; it now carries 200 lines, says how many it actually kept, opens at the newest line, and the actions are a bottom panel so the preview fills the window. Runtime notes and failures already go to `startup.log`; the report now exposes enough of it to see them. Tests: the log block counts its lines; the report suite. Command: `cargo test -p etcharion-ui report`, debug test profile; no board; no timing |
| 0.0.1206 | **done** — Reports `Print` opens a preview first. The preview shows the fixed-width sheet the printer receives, its Print sends it to CUPS, and without CUPS the preview still opens with Print disabled. The printed table pads its columns instead of relying on tab stops, so the preview and the spooled file are the same string. Tests: the fixed-width table; the reports suite. Command: `cargo test -p etcharion-ui reports`, debug test profile; no board; no timing |
| 0.0.1207 | **done** — Midnight and Light get their own palettes. Midnight was almost Dark; it is a cooler navy now (background, panel, field, hover and press all blue-shifted, panel stroke lighter). Light moves the panel to white, the canvas to a cooler grey and the text a step darker, so a control, its edge and its label separate without hover. Amber stays the accent. Tests: the three theme contrast tests still pass. Command: `cargo test -p etcharion-ui theme`, debug test profile; no board; no timing |
| 0.0.1208 | **done** — the Reports footer covers the table's rules. A bottom panel reserved the space but the table paints its column rules to the parent's full height, so they still ran through the detail and Save/Print rows. The table is given `available - 84` and the footer is drawn after it over a filled frame, which covers the rest of the window; an empty table reserves the same height so the footer stays at the bottom. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1209 | **done** — Report a problem lists the session's last 20 finished actions. Applied commands, an opened document, a saved project, an exported package and a printed report add a line such as `command: Delete` or `opened a document`; the ring is in memory and resets with the launch. The issue URL drops the actions before the log and the description, and a path-carrying line is filtered like a log line. Tests: the report text names the actions; the report suite. Command: `cargo test -p etcharion-ui report`, debug test profile; no board; no timing |
| 0.0.1210 | **done** — a full toolbar spreads its groups. `Full` gave the band the whole window but left the buttons packed at the left; the spare width is now divided between the group separators, so the row reaches the right margin instead of leaving a tail of empty panel. Left and Centered keep their measured width. Tests: the spread calculation at 1000/600, an exact fit, no groups and an overflow. Command: `cargo test -p etcharion-ui a_full_band`, debug test profile; no board; no timing |
| 0.0.1211 | **done** — Preferences uses the chosen page layouts: Editing A, Files B, Performance A. Editing is two columns with pointer, zoom, selection and snapping on the left and a searchable shortcut list on the right; snapping adds grid, objects and a step. Files is four cards: recent projects with open/remove/clear, the projects/exports/imports folders, the recent count and the current export defaults. Performance is two columns with V-Sync, panel cache, adapter, frame median and fps, objects, drawn instances and undo depth, plus a frame-time graph. Autosave, MSAA, render scale and adapter switching from the mockups are not wired: they need recovery or restart work. Tests: the preference key tables and the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1212 | **done** — the Editing shortcut heading and search stay above the list. The whole right column was inside the scroll area, so the heading and the search field scrolled away with the bindings; only the binding list scrolls now. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1213 | **done** — the chosen preference pages fit the window, and Files and Performance gain the deferred functions. Editing, Files and Performance stack their two columns below 720 points; the long pointer-helper sentence is a wrapped hint and shortcut key buttons shrink to the column, so the content no longer widens the frame. Files has **Autosave**: interval, copies kept, the newest copy and **Restore latest**, writing real `autosave-<stamp>.etchio` copies under the state folder and pruning older ones. Performance has a **GPU** choice (discrete, integrated, software) applied at the next launch; the current adapter is shown read-only. MSAA and render scale still need a renderer pass and are not faked. Tests: the preference key tables, layout fields, autosave pruning and the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1214 | **done** — the Files export defaults are editable and slider rails are visible. The card uses the same `units_group`, `precision_group` and `names_group` controls as the Export dialog, so Gerber units, precision and naming can be changed in Preferences and feed the next export. A slider painted its rail from `bg_fill`, which was the field colour and vanished into the panel; the rail is now the panel stroke, the hover rail the tertiary text and the active rail the accent. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1215 | **done** — a restart keeps the settings. The relaunch command carried `--lang`, `--gpu`, `--zoom`, `--labels` and `--no-vsync` from the process that started it, so a language, GPU, zoom, label or V-Sync change made since was overridden by the stale flag. The relaunch saves the layout and starts `view` with only the document and the `--no-recent` privacy flag; the child reads the saved layout. Affects the manual Restart the renderer and the resume/recovery relaunch. Tests: the relaunch command carries no setting flags; the relaunch table. Command: `cargo test -p etcharion-ui relaunch`, debug test profile; no board; no timing |
| 0.0.1216 | **done** — the soft accent fill is one opaque colour. It was translucent, so a selected row read `#2b291b` over a field but `#302d20` over a panel; it is `#302d20` in Dark and Midnight now (and `#f7eee8` in Light), so row bands, selected cards, chips and text selection are the same tint wherever they sit. Tests: the theme suite and the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1217 | **done** — the primary Apply button is amber and selected items share one edge. `Apply` was the soft surface with default ink; it now takes the accent fill and the background as ink while there is something to write, and falls back to the soft surface when disabled. Selected chips, focused fields and row bands used the translucent accent line while the open card used solid amber, so the same selection read as two different edges; all four use solid amber now. Tests: the footer and table suites, and the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1218 | **done** — the theme colours are unified across the chrome. `Theme` gains `info`/`info_soft`, `ok_soft`, `warn_soft`, `danger_soft`, `scrim` and `ghost`; hardcoded panel, amber, blue, green, red, grey and black values in the command palette, export cards, aperture preview/state, stackup validation, topic captions, panel-mode badges/overlay, top-bar DFM chips, canvas HUD, DFM/trace labels, origin marks and the stencil dialog now read those tokens. The Preferences page sets its selection fill and edge explicitly to `accent_soft`/`accent`, so a selected chip and the open card above it are the same pair; a test paints a selected label and asserts the soft accent. Layer colours stay in the model's per-layer table. Tests: the theme, footer, table and preference suites, and the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1219 | **done** — the Files page is a compact 2 × 2 grid. Recent projects and Folders share the top row, Autosave and Export defaults the bottom, each card with a fixed minimum height so the rows line up. Units, precision and naming in Export defaults are one horizontal group each instead of three stacked option columns, so the card no longer runs past its frame. Tests: the preference and full gate suites. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1220 | **done** — the Files cards in a row have the same height. The Recent card's list, count and hint were taller than the 260-point minimum, so the left column's second card started lower than the right one; both top cards reserve 300 points and both bottom cards 210, which fits the tallest content in each row and keeps the two rows aligned. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1221 | **done** — the zoom slider's filled part is amber. egui fills a slider from `selection.bg_fill`, which is the soft surface used behind selected text; the Coords zoom slider now overrides it with the accent for its own draw and restores it after, so the travelled part is `#fbbf24` in Dark/Midnight and the track stays neutral. Tests: the full gate. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1222 | **done** — the canvas draws through an offscreen multisampled target, with render scale. `CanvasTarget` in `etcharion-render` owns a resolve texture, an optional 4x/2x multisampled attachment and the blit; `BoardGpu` keeps one pipeline set per sample count; the UI callback renders in `prepare` and blits in `paint`, scaling camera, viewport, labels, cursor and overlay by the achieved factor while picking stays on the screen rectangle. Preferences → Performance gets **Render scale** (1.0/1.5/2.0) and **Multisampling** (Off/2x/4x, default 4x), saved in the layout; unsupported counts fall back 4 → 2 → 1 and the target is clamped to `max_texture_dimension_2d` with its aspect kept. Tests: sample and size selection, the scaled-camera identity, the layout defaults and the preference key tables. Command: `cargo xtask check`, debug test profile; no board; no timing, the gate ran without a GPU |
| 0.0.1223 | **done** — the canvas sample ladder follows the adapter's exact format capabilities. wgpu validates multisample counts against the WebGPU minimum set unless `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` is enabled, and the Vulkan adapter reports two samples that the device then rejected; the device descriptor now requests the feature when the adapter has it, and `canvas: N sample(s), scale, target` is written to the startup log. Live check under X11 (`WINIT_UNIX_BACKEND=x11`, NVIDIA 940M, Vulkan, board-F_Cu): 4 samples at scale 1.5 → 2400 × 1350, 2 samples at scale 2.0 → 3200 × 1800, 12 frames each, no validation error. Command: `cargo build -p etcharion-app` and `etcharion-app view … --frames 12`; debug profile; one small board; no frame-time comparison |
| 0.0.1224 | **done** — the View and Preferences density choices were three names for one drawing: `Density` was stored and offered, but `toolbar.rs` never read it. The band is now geometry: `layout::ribbon_metrics(density, toolbar_h)` gives `Labels` a 64 × 46 cell with the icon above a two-line label in a 66-point band, `Icons` the old 30 × 28 cell in 50 points, `Compact` a 24 × 22 cell in 40 points, and `Layout::toolbar_band_h` feeds the toolbar area, the stage, the options strip and `visible_rect_with`. The tooltip is kept in all three; the label elides after two rows. Tests: the three bands and cells, the stage offset, a band never shorter than its cell, the wrap job, and the measured densest row of every mode plus the frame padding inside 1920 points. Command: `cargo test -p etcharion-ui`, debug test profile; no board; no timing |
| 0.0.1225 | **done** — ribbon captions wrap only at spaces and tuck under their icons. The Labels density broke words mid-caption and its 4-point slack read as five or six points of air; the label job breaks at spaces with a two-row ellipsis, the icon sits one point from the top and the caption starts one point inside, and the cell shrinks to the icon plus two caption rows. Tests: the wrap and ellipsis cases and the caption cell geometry. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1226 | **done** — ribbon cells follow their content and placement: a Labels cell takes the widest word plus padding, floored at 44 points and capped by the room the band has; one-line captions centre in the two-row block; Left and Centred hug the row without the 980-point cap while Full keeps the standard pitch and puts the spare width in its margins. Tests: the cell width and cap table, the centred and full margins at 1920, the wrap and elision cases, and a band equal to its row in every mode and density. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1227 | **done** — the ribbon has an icon-size step beside its density. `Layout.icon_scale` stores Small/Normal/Large, clamps to 0.8–1.25, and is offered in Preferences → Interface and the View menu; `RibbonMetrics` takes the step and scales the icon, cell, caption offset and band, with the stage and visible rect following through `Layout::toolbar_band_h`. Tests: the step storage and clamp, the preference key tables, and metrics at all three sizes. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1228 | **done** — the panel has an inner-rail topology. `PanelSpec.inner_rails` (`None`/`Columns`/`Rows`/`Cross`) grows the pitch by `inner_rail_mm` and writes the channel contour on its own `Panel_Ring` outline layer, opening the ring over each tab with a clearance so the far end of a tab stays attached; the CLI offers `--inner-rails`/`--inner-rail` and exports the ring as `Panel_Ring.gbr` only when the mode is on. A scored frame is refused. Tests: the old-JSON default, the sample array's 28 tabs and 4 refused slots, the ring openings, and the CLI summary. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1229 | **done** — ring-mode tabs come from the source board and sit on its real outline. `generated_tabs_for` walks the same grid the build places, `snap_tab_to_outline` finds the nearest outline edge within 0.6 mm and places the tab half a channel outside with the edge's normal, and the first ring mode sets two tabs per edge when the count is still zero. Tests: the generated tab list equals the build's slots, the top/right outline snaps and the refusal, and a 2 × 2 Cross build placing 28 bridges. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1230 | **done** — the panel interface offers the inner-rail topology and edits tabs on the outline. The Array step lists None/Columns/Rows/Cross and the rail width stops at the build's 20 mm limit; choosing a rail mode moves V-cut or Mixed to Tabs and clears a scored frame; the overlay, pick, rotate, delete and Place tab/drag ask `snap_tab_to_outline` for the ring mode so the ghost, placed tab and preview agree. Tests: the topology controls, the width clamp, the tab list from the source board, outline snap and drag staging. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1231 | **done** — extra cuts live in the cell band on their own outline layer. `PanelSpec.extra_cuts` transforms contours with each placed cell's origin and writes them to `Panel_Extra_Cut`, which the scribe clipping skips like `Panel_Outline`; the temporary bridge tool came and went and is not in the tree. Tests: the extra-cut contour placement, its layer and the scribe skip. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1232 | **done** — one tab click places a pattern on every board. `PanelSpec.cell_tabs` stores entries in placed-cell coordinates with `Cell::All` written by a click and `Cell::Index` as the `Cells` selector escape hatch; the build expands each entry through the same mouse-bite, ring-split and summary path as an absolute tab, and the overlay, staged set, drag and selection work on copies. Tests: the pattern expansion, one-cell narrowing, copy selection and the build summary. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1233 | **done** — a panel starts from its own origin and the datum window closes after Apply. The built panel keeps its own lower-left origin with grid, film box and array following space and no stencil datum, while the stackup is inherited; the datum window's end-of-frame state survives only when it was open and nothing was applied, so Apply and the title-bar close both finish it. Tests: the panel origin inheritance rules, per-document origins round-trip, and the datum window's applied/untouched/closed states. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1234 | **done** — the panel step badge keeps its number with a drawn tick, and the pinned footer takes its own height. The badge always shows the step number and marks done with green and a two-stroke tick after the title; the Reset question wraps above its right-aligned buttons and the footer is a bottom panel sized to its content; the footer moved to `panel_mode/footer.rs` with its tests. Tests: the four step states and tick segments, the 220-point footer probe, and the module's existing tests. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1235 | **done** — the panel's primary button reads Rebuild whenever a build exists, and the read-only bridge count moved to the result step. The first spec-comparison rule is superseded: with a panel in front the button always says Rebuild panel, and before the first build or after Reset it says Build panel; Bridges moved from the Features step to the result numbers next to rings and refused slots. Tests: the build/rebuild/reset label states and the result-step numbers. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1236 | **done** — import is encoding-agnostic. The probe judges raw bytes: only NUL rejects a file, a UTF-8 BOM is skipped, and ASCII Gerber/Excellon signatures are found directly, so a CP1251, CP1252, GBK or Latin-1 byte cannot hide a file; a signature past the 512-byte probe falls back to its known extension, the parse must yield objects, and `%LN`/`%TF`/`%TA` strings decode lossily. Tests: synthetic heads for each encoding, BOM, NUL/PDF/PNG rejection, legacy bytes in names/attributes, and the extension fallback; the customer folder was read only and is not a fixture. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1237 | **done** — fabrication-shop suffixes name their layers. The Gerber name table now reads `.cs`/`.ss` copper, `.sig2t`/`.sig3b` inner copper, `.ts`/`.bs` mask, `-tp`/`-bp` paste, `.szdrl`/`.2rd`/`.drl` drill, `.rout` profile and `.pthrou` mechanical, before the existing Altium/KiCad rules; the classifier moved to `naming.rs`. Tests: every suffix maps to its kind and side, case-insensitively, with X2 function still winning. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1238 | **done** — the loader verifies a layer's type and mask polarity from its objects. A Gerber named drill becomes a drill only when every object is a circular flash with no draws or regions and gets one tool per aperture; a single closed contour is the profile and separate contours are a route (one contour surrounding the rest is a profile with cutouts); mask layers are read as openings unless they cover the outline, in which case the complement becomes opening regions, and a solid paste layer is read as mask coverage; a mask with no outline is reported, not silently left solid. Tests: synthetic drill/copper/artwork, profile/route/cutouts, solid-mask inversion, paste-as-mask and missing-outline cases. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1239 | **done** — a non-circular aperture draw sweeps its outline as a Region. A linear D01 with a rectangle, obround, polygon or other non-circle aperture emits the convex hull of the aperture outline at both endpoints, zero-length draws keep the ring at the point, and arcs hull the sampled path (leaning outward of the curve); the hull is built in file coordinates and transformed per vertex. Circular apertures stay traces/arcs, shapes without an outline fall back, and stats/attributes keep counting. `ApertureShape::stroke_width` no longer reports a rectangle diagonal. Tests: rectangle bounds and area, zero-length, obround stadium, circular trace, arc sweep bounds, turned draw and attributes. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1240 | **done** — every menu command is in the ribbon catalogue. Draw to flash, Add flash/text/polygon/circle/ellipse/arc, Recognise apertures, Parts, Film compensation, Find, Save as, Export, Print, Workspaces and Preferences are RibbonAction entries with their labels, icons, shortcuts, hints and applicability; the round tools' Armed state carries the kind so each lights its own row, and the window entries share `open_ribbon_window` with the menus. The new keys are hidden in the factory lists so fresh ribbons keep their look, adopted at the end of existing ribbons once and recorded in ribbon_seen; palette extra rows shrink accordingly. Tests: names in both locales, icons from the set, key round-trips, armed state, window mapping, factory hidden sets and end adoption. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1241 | **done** — the build identity watches the branch ref, not only `.git/HEAD`. A commit on the same branch left `ref: refs/heads/...` unchanged, so the build script did not rerun and About kept the old commit; it now resolves the HEAD file and the branch ref (and `packed-refs` when present) through `git rev-parse --git-path`, safe for worktrees and submodules, and falls back to `.git/HEAD` without git. Tests: the full gate, then a release rebuild after the commit checked the embedded commit and stage. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1242 | **done** — adopting a new catalogue command follows the factory's visibility. An unseen command the factory keeps hidden is recorded in each applicable mode's hidden list instead of being appended to its order, so an existing ribbon keeps the same visible rows and the new names are available in Preferences; a command the factory shows is still appended, and a layout that already lists one keeps it visible. `ribbon_seen` still makes the repair run once. Tests: a pre-change layout gets the new commands hidden, a shown command is appended, a listed command stays visible, and the owner's cam order shows the same ribbon after adopt. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1243 | **done** — the in-app Help matches the current program in both languages. Panel now documents `Inner rails` (None/Columns/Rows/Cross, 0–20 mm, ring on the real outline, hand-off with V-cut/Mixed), per-cell tab patterns with `Cells: All/This one`, the panel's own `(0, 0)` origin, `Rebuild panel`, the pinned Reset question and the full panel layer set with no Bridge tool; Preferences names the icon-size steps, render scale, multisampling, GPU, autosave, folders/export defaults and the expanded ribbon catalogue with hidden-by-default new commands; Origins/Datum says the panel starts from its own origin and Apply closes the window; Files gains an import chapter for any source encoding, fab-legacy suffixes, content-verified drill/profile/route/mask polarity and non-circular aperture sweeps; Edit adds Draw to flash and the Parts window; Limits and Trouble reflect stored panel documents and the built-in browser. Tests: the help suite including the new current-behaviour assertion. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1244 | **done** — a topic window saved at the default size at a moved origin opens centred. `stable_rect` compared the snapped default against the saved size, so an exact 860 by 700 Help (or Preferences) rectangle left at x=70 equalled itself and kept the old top-left; a size within `SIZE_SNAP` of the default now always opens at the default and centred, while a size the owner resized is still kept where it was saved. Tests: an exact default off-centre rect and the Help rectangle at 70 open centred; a chosen size stays. Command: `cargo test -p etcharion-ui --lib topic_window`, debug test profile; no board; no timing |
| 0.0.1245 | **done** — a named board outline keeps its separate closed contours. The content pass demoted any Outline layer with several non-nested closed loops to Mechanical/Assembly Top as a milling route; a layer whose name or extension says board outline outright (Border, Edge_Cuts, Outline, Profile, `.gko`/`-gko`, through `LayerType::looks_like_border`) now stays Outline/Border however many board contours it carries, while the ambiguous fab `rout` name with several contours still demotes and a `pthrou` Mechanical route stays mechanical. The Mechanical one-wide-contour promotion is unchanged. Tests: Border, Edge_Cuts and `.gko` names with three separate rectangles stay Outline/Border; a 15-contour `pthrou` stays mechanical; existing `rout` two-contour demotion and cutout tests stay green. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1246 | **done** — rotating selected pads turns their apertures with them. `rotate_many` and `rotate` pass a right-angle quarter turn into `transform_targets`; each `Flash` looks up its layer aperture, rotates its shape with `ApertureShape::rotated`, and reuses an identical shape or allocates a new D-code on that layer's cloned table, written back before the objects. Quarter turns are normalised into `[0, 360)` so four turns return the original shape and D-code; non-multiples of 90° leave apertures as before, circles keep their code, and a rotated subset leaves other flashes on the old D-code. Undo/redo restore the old/new D-code through the snapshot; the created aperture stays in the table unused like `draw_to_flash`. Tests: rectangle 2×1 turns to rotation 90 on a new code, four turns restore the original shape, a mixed circle/rectangle/obround layer turns the non-symmetric flashes only, a subset leaves the other same-code flashes untouched, undo/redo and the single-layer rotate path pass. Mirroring remains a gap: the model has no general `ApertureShape` mirror operation. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1247 | **done** — compilation and tests leave one logical CPU free on the four-thread laptop: `.cargo/config.toml` caps `[build] jobs = 3` and sets `[env] RUST_TEST_THREADS = "3"` for test binaries and `cargo run` children (not forced, so a real environment variable wins). Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1248 | **done** — mirroring a selection reflects flash apertures too. `mirror_many`/`mirror` now pass a mirror axis into the shared `transform_targets`: `horizontal == false` is `Mirror::X` (x → −x) and `horizontal == true` is `Mirror::Y` (y → −y). A new model `ApertureShape::mirrored(axis)` and `MacroShape::mirrored(axis)` reflect circles, rectangles (composing the stored field mirror and rotation, with a half-turn when the field is opposite the axis), rounded rectangles/obrounds/polygons/donuts/thermals/D-packs/home plates by the canonical `X: 180°−θ`, `Y: −θ` rule, outlines point by point and macro shapes recursively, normalising angles so a double mirror returns the original shape; unsupported shapes stay as they are. `mirror_aperture` reuses an identical shape or allocates a D-code on a cloned per-layer aperture table and writes it back before restoring objects, so undo restores the old D-code and redo reapplies it; created apertures stay unused like rotate/draw-to-flash. Tests: synthetic chamfered and rotated rectangle outlines against point reflection plus double mirror, HomePlate cut side, triangle polygon, outline and macro (circle/rectangle/polygon) points, every rotary shape's canonical mirror rule, and edit-level mixed layer, subset, undo/redo and double-mirror code reuse. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1249 | **done** — rotate is discoverable in both directions across the interface. The ribbon keeps its `Rotate 90°` caption but gains a `hint-rotate` tooltip naming `Ctrl+R` clockwise and `Shift+Ctrl+R` anticlockwise; the Edit menu offers adjacent `Rotate 90° clockwise` (`Ctrl+R`, arms +90°) and `Rotate 90° anticlockwise` (`Shift+Ctrl+R`, arms −90°) rows using the existing `Icon::Rotate` (the icon set has no reverse-arrow icon); the armed status line names the direction from `Pending::Rotate(degrees)` via `pending_key`; the palette keeps its anticlockwise row with the renamed label; and the Shortcuts window gives the two bindings distinct `help-rotate-cw`/`help-rotate-ccw` descriptions in English and Russian. Tests: rotate hint key present and resolved through the ribbon hint helper in both locales, Kittest Edit-menu rows showing the right shortcuts and returning +90/−90, status-line direction keys for 90° and −90°, palette labels in both locales, shortcut help keys and localized descriptions, with i18n and style gates clean. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1250 | **done** — Fit after an edit fits the rotated board. Two causes were confirmed: `fit`/`fit_window` read `frame.bounds` while the scene worker was still building the edit, so an immediate Fit framed the previous geometry and never refit when the worker finished; and `Scene` grew bounds with unrotated `Rectangle`/`RoundedRectangle`/`Obround` half-extents, so rotated pads reported swapped extents. `FrameState` now queues `FitRequest::Stage`/`Window` while the scene worker is busy and `apply_pending_fit` fits once the worker is idle with fresh bounds (covering shortcuts, Fit window and the auto-fit paths on load, resize, panel build and resize); `push_flash` grows bounds by the rotated AABB `|hx cos| + |hy sin|`, `|hx sin| + |hy cos|` while leaving `ShapeInstance` fields unchanged. Also audited `fit_target`/`camera_after_fit`/`fit_scale` and partial selections: they use the same installed bounds and camera path, so the queued fit fixes them too. Tests: a fit requested while a worker thread is busy waits and lands on new rotated bounds, an idle fit runs immediately (`crates/ui/src/canvas.rs`); a 10×2 rectangle, rounded rectangle and obround flash rotated 90° give bounds ±[1,5], and a rotated pad at an outline edge stretches bounds to `[0,−2.5,11,7.5]` rather than the old x=15 (`crates/render/src/scene_tests.rs`). Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1251 | **done** — large selections are highlighted object by object, and the Apertures Select rule is honest. `canvas::paint::refresh_overlay` no longer collapses more than 2,000 selected hits to one bounding box: `outline::selection_segments` outlines every selected hit (the overlay buffer and `u32` instance count already accept the resulting hundreds of thousands of segments). `object_marks::highlight_shapes` no longer caps the selection at the finding mark limit, and `outline::rings` includes `Region` holes as well as outer rings, so Macro/Outline/rotated/donut/thermal/home-plate/DPack flashes and regions are all outlined (unsupported apertures and empty/deleted objects have no geometry to outline). `select_checked_apertures` now uses `aperture_selection_hits`: with every aperture checked it selects all objects of allowed visible layers including zero-D-code regions/pours; with some codes unchecked it selects matching coded objects and sets a localized status note that objects without a D-code were skipped; the button hint explains the rule. Selection filtering now goes through `hit_allowed` for `selection_list`, `selected_hits`, overlay and highlight, and filter changes (kind chips, layer Show, aperture rows/actions, Net Show) call `drop_filtered_selection` so commands and highlights agree. Tests: >2,000 selected traces produce 2,100 per-object segments rather than a 4-edge box; all supported flash shapes and a holed region outline their contours; a >64 selection highlights every object; aperture selection includes regions when all codes are checked, skips and reports them when partial, and respects visibility, layer kinds, nets and both locales. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1252 | **done** — the Stencil Info panel keeps one scroll surface, so selecting objects no longer hides the selection fields under a trapped issue list. `stencil_inspector` and `selection_summary` no longer open nested `ScrollArea`s inside the inspector scroll (the inner Stencil issues list captured the wheel); `stencil_summary_body` lists at most `STENCIL_ISSUE_ROWS = 8` issues and appends the localized `stencil-paste-more = …and { $count } more` / `…и ещё { $count }` line. The hero card and striped field row became free functions (`inspector_hero_card`, `inspector_field_row`) shared with the Kittest probe, and the inspector tests moved to `panels/inspector_tests.rs` to stay inside the file-length limit. Tests: Kittest lays out the real Stencil summary with 20 issues and selected-object rows in a 360×420 inspector, checks content fits width, the selection rows need the outer scroll, and a wheel over the issues moves the outer offset; both locales resolve the new key. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1253 | **done** — the selection filter no longer leaks from one document or project into another. `SelectionFilter` is session/document state instead of a saved layout field (old `selection_filter` keys in `layout.json` are ignored and no longer written); `install_loaded`, `ViewSnapshot::put` and an active Stencil rebuild reset the filter to all gates open with the new board's layer count, so a filter closed on one board cannot silently hide layers, kinds, D-codes or nets on the next and turn a Rotate or Select into a partial edit. `SelectionFilter::is_active` drives a `filter active` / `фильтр активен` note in the Selection filter panel header, and the Help topic says the filter starts open with each document. Tests: `reset_for_board` opens every gate and fits the layer list, `is_active` tracks each gate, and a layout carrying a stale `selection_filter` loses it on roundtrip. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1254 | **done** — Add flash takes an aperture rotation angle. `FlashDraft` gains `rotation_deg` (serde default 0 so older `layout.json` files open unrotated); the strip shows an `Angle` / `Угол` drag field (`−360…360°`) for rectangle, obround and polygon (not circle), reserves its width in `flash_row_width`, and `aperture_shape` passes the clamped finite angle to `Rectangle`, `Obround` and `Polygon` while a non-finite value becomes zero. Tests: each offered shape builds its rotation (circle stays unrotated), NaN rotation becomes zero, the draft survives a layout roundtrip with its angle, and an old draft without the key opens at zero. Command: `cargo xtask check`, debug test profile; no board; no timing |
| 0.0.1255 | **done** — Draw to flash recognises standard rectangle apertures and shares apertures by shape instead of more than any exact outline. A four-cornered region whose opposite sides match and whose adjacent sides are perpendicular becomes `ApertureShape::Rectangle` with its measured width, height and rotation (squares reduced modulo 90°); other regions become an `Outline` centred on the region and stripped of closing/repeated vertices. `matching_aperture` reuses an exact shape first, then a rectangle within 200 nm per side and 0.05°, or an outline whose cyclic vertex order matches forward or reversed within 100 nm, so Gerber rounding noise, a different starting corner or reversed winding no longer allocates a fresh D-code for every region. Tests: an axis-aligned region becomes a `Rectangle`; a rotated rectangle reports width/height/rotation 53.1301°; a translated, reordered, reversed and 1 nm-noisy copy shares its D-code; a rotated region reuses an existing standard rectangle; a 1 001 nm larger rectangle keeps a second D-code; noisy/reordered outlines share one outline aperture. Command: `cargo xtask check`, debug test profile; no board; no timing |
