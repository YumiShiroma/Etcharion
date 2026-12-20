# Benchmarks

Every number here carries the machine, the driver and the date. A number without
that context is deleted, not quoted.

Last reviewed: 2026-12-21. The dated sections below keep the host they were
measured on. The current host reports kernel 7.3.9-1-cachyos, NVIDIA driver
580.196.11, Mesa 26.3.2 and Vulkan loader 1.4.370; a fresh criterion run was not
recorded while an unrelated build saturated the four-thread host.

## Rules

- Measure a release build (`cargo bench` or `--profile profiling`), never a debug
  build. `cargo xtask bench` runs the criterion set; `--quick` only compiles it.
- Report the **median**, and the sample count. A single run is an anecdote.
- A performance claim in a commit message must point at a section in this file.
- A regression beyond the recorded budget is a review blocker: record it in
  `docs/metrics-log.md` and raise the budget with a written reason, or fix it.
  CI uploads the criterion report but does not compare budgets or commit
  numbers; the owner copies a number here after reading that report.
- A regression inside the budget is a note, not a blocker.

## Budgets

| Check | Budget | Measured by | Current |
| --- | ---: | --- | ---: |
| Frame, 1280×720, fabricated view | 16.7 ms median | `bench --size 1280x720` | 3.2 ms (2026-11-15) |
| Load, 29 Gerber files, OpenAir-Max | 2 s | `info` (release) | 56 ms (2026-10-29) |
| DFM, OpenAir-Max, 29 files, net-aware | 1 s | `dfm` (release) | 639 ms (2026-10-29) |
| Parse, 20 000 flashes | 10 ms | `gerber/parse/20k-flashes` | 5.05 ms (2026-11-17) |
| DFM, synthetic 4 000 pads | 200 ms | `dfm/run/4k-pads` | 77.1 ms (2026-11-17) |

A budget is a number with a date, not a feeling. Raising one is a commit with a
written reason; a regression inside the budget is a note in
`docs/metrics-log.md`, not a blocker. Anything above the budget fails review.

`not recorded` means exactly that: no number has been taken yet. A debug figure
is an upper bound and is labelled as such; it does not become a release claim by
being copied into the table.

## The criterion set, 2026-11-17

Machine: Intel Core i5-6200U (4 threads), 12 GB, CachyOS, release profile.
Command: `cargo xtask bench`, criterion's default sample, median. This is the run
that closes the perf queue (kept privately, outside this repository): the two
writers had just
learned to append coordinates instead of formatting each into a `String`, and the
DFM hole rule had just learned to ask an rstar tree instead of every other hole.

| Bench | Median | Previous | Change | Budget |
| --- | ---: | ---: | ---: | ---: |
| `dfm/run/4k-pads` | 77.1 ms | 84.3 ms (2026-10-29) | −8.5 % | 200 ms |
| `gerber/parse/20k-flashes` | 5.05 ms | 4.91 ms | +2.9 %, inside the budget | 10 ms |
| `gerber/write/20k-flashes` | 4.50 ms | 7.43 ms | −39.4 % | — |
| `excellon/parse/20k-hits` | 4.94 ms | 5.03 ms | −1.7 % | — |
| `excellon/write/20k-hits` | 10.75 ms | 15.01 ms | −28.4 % | — |

The parse figures did not move; they were not the target. The writes did, which
is what "a coordinate goes into the buffer" was supposed to buy, and the DFM
number fell with the tree. The previous column is criterion's own baseline in
`target/criterion`, taken on 2026-10-29; the two dates are the same machine.

## Frame, offscreen, 2026-11-11

A window is paced by the compositor: on Wayland a redraw waits for the monitor's
frame callback, so a window measurement reports the refresh, not the renderer.
These numbers come from `etcharion bench`, which renders the same scene into an
offscreen texture and waits for the GPU after every frame.

Command: `etcharion bench <board> --gpu <adapter> --frames 300 --size 1280x720`,
release build. Median of 300 frames, 120 for the ODB++ job.

| Board | Objects | Instances | Intel HD 520 | NVIDIA 940M |
| --- | ---: | ---: | ---: | ---: |
| board-A | 3 304 | 2 220 | 2.559 ms | 1.896 ms |
| Gerber_board-C-Universal | 4 592 | 5 875 | 1.661 ms | 1.292 ms |
| tets-odb (ODB++) | 12 462 | 5 028 | 3.114 ms | 2.191 ms |

The budget is 16.7 ms, so the largest of these leaves a factor of five on the
integrated adapter. The discrete adapter is faster on every one of them, which is
the reason it stays the default preference; a trivial probe scene inverted that
order, because there the PRIME copy to the laptop panel dominated.

## The heavy board, offscreen, 2026-11-11

`kicad/examples/jetson-agx-thor-baseboard` is the board the budget was written
for: 993 714 objects, 199 414 drawn instances.

| Adapter | 320×180 | 640×360 | 1280×720 | 1920×1080 |
| --- | ---: | ---: | ---: | ---: |
| Intel HD 520 | — | — | 71.082 ms | — |
| NVIDIA 940M | 25.146 ms | 25.247 ms | 26.266 ms | 28.591 ms |

Command: `etcharion bench <board> --gpu <adapter> --frames 60 --size WxH`.

Since 0.0.417 the report splits the frame into CPU recording and the wait for the
GPU, and prints the scene's geometry:

```text
jetson-agx-thor-baseboard, 1280x720, NVIDIA 940M
segments: 1038235, shapes: 42926, triangles: 4492611
median frame: 26.141 ms
record: 0.376 ms, wait: 25.775 ms

same, Intel HD 520
median frame: 71.097 ms
record: 0.267 ms, wait: 70.830 ms
```

Recording the frame costs a third of a millisecond; the GPU holds the frame.

Two things followed from that measurement, and both have since changed.

First, the figures were of a picture nobody sees: `bench` drew every layer while
the window opens on the fabricated ones, and the fab drawings of this board are
825 000 of its 1 038 235 segment instances. Measured the way the window draws,
the heavy board is 10.057 ms on the discrete adapter and 18.762 ms on the
integrated one at 1280×720 (0.0.524), so the discrete adapter fits the 16.7 ms
budget and the integrated one is 12 per cent over.

Second, the cost is **not fill**: 36 times the pixels add 14% to the frame. The
frame is bound by geometry — the instances and their vertices — which is why the
antialiased edge of a segment, and not the fragment work, was where the time
came back.

### Building the heavy board's scene, 2026-11-11

Opening `jetson-agx-thor-baseboard` spent most of its time in `Scene::build`, and
almost all of it in 1378 region objects. Cutting drill holes out of a pour tested
every hole's 32-point boundary against every point of the ring, and recomputed
the ring's box once per hole; a full-board pour meets a thousand drills.

| Phase | Before | After |
| --- | ---: | ---: |
| Parse, 27 Gerbers and a drill, 993 714 objects | 4.7 s | 4.0 s (four threads) |
| Scene build | 76.3 s | 41.0 s |
| — of it, cutting region holes | 75.3 s | 0.37 s |
| — of it, triangulating regions | — | 40.0 s |
| — of it, triangulating regions, four threads | — | 24.4 s |

The cut now indexes the ring once (bounds plus a height-bucketed side table) and
tests each hole against that. What remains is `earcut` over four pours of 82 000
points with 1456 holes each: 9.8 s apiece, 39 of the 40 seconds. They are now
triangulated on four threads, dealt largest first so the four do not land on one
worker: the build falls to 25.4 s, 1.6x on two physical cores.

### Four vertices instead of six, 2026-11-11

An instanced quad was drawn as a six-vertex triangle list: two shared corners
shaded twice. A four-vertex triangle strip draws the same two triangles with a
third less vertex work. Measured on the heavy board at 1280×720, 30 frames:

| Adapter | Six-vertex list | Four-vertex strip | |
| --- | ---: | ---: | --- |
| NVIDIA 940M | 26.16 ms | 21.87 ms | −16% |
| Intel HD 520 | 70.10 ms | 70.00 ms | — |
| openair-max, 940M | 3.173 ms | 2.971 ms | −6% |
| board-C, 940M | 1.293 ms | 1.244 ms | −4% |
| board-A, 940M | 1.915 ms | 1.910 ms | — |

Rendered pixels are unchanged: `verify` counts 145 221 lit pixels on board-A before
and after. An indexed quad (four vertices, six indices) measured 21.14 ms on the
940M but 74.8 ms on the Intel adapter, six percent slower than the list, so the
strip is the variant that helps one adapter without hurting the other. Removing
the per-instance colour attribute changed nothing at all (26.16 → 26.17 ms), which
says the instance data is not the bound — vertex work is.

For comparison, the board the budget table records as "OpenAir-Max, 29 files"
(`kicad/examples/openair-max`, 35 144 objects, 21 839 instances) measures 4.671 ms
on the integrated adapter and 3.183 ms on the discrete one at 1280×720, well
inside the budget.

## Development machine

| Field | Value |
| --- | --- |
| CPU | Intel Core i5-6200U, 4 threads, 2.30–2.80 GHz |
| Integrated GPU | Intel HD Graphics 520 (SKL GT2), Mesa 26.2.4 |
| Discrete GPU | NVIDIA GeForce 940M, driver 580.178.04 |
| Vulkan | 1.4.363 |
| Session | Wayland, niri (Smithay compositor) |
| Display | 1920x1080 |
| Kernel | 7.3.0-3-cachyos |

## 0.0.81 — parser and DFM budgets

Machine as above, Rust 1.99.1, `cargo bench`, criterion medians over 10 samples
with a 3 s measurement window, 2026-10-29. Figures are release builds; the
synthetic inputs are generated in the bench, so no customer board is committed.

Command:

```bash
ETCHARION_FIXTURES=…/openair-max cargo bench \
  -p etcharion-gerber --bench parse \
  -p etcharion-excellon --bench parse \
  -p etcharion-dfm --bench run -- --warm-up-time 1 --measurement-time 3 --sample-size 10
cargo xtask bench
```

| Benchmark | Median | Throughput |
| --- | ---: | ---: |
| `gerber/parse/20k-flashes` | 4.92 ms | 109.6 MiB/s |
| `gerber/write/20k-flashes` | 7.42 ms | 72.6 MiB/s |
| `gerber-corpus/parse/29 files` (OpenAir-Max) | 41.1 ms | 67.4 MiB/s |
| `excellon/parse/20k-hits` | 5.02 ms | 58.3 MiB/s |
| `excellon/write/20k-hits` | 14.96 ms | 19.6 MiB/s |
| `dfm/run/4k-pads` | 84.3 ms | — |

The whole application on OpenAir-Max, median of three runs: `info` (load and
summarise) **56 ms**, `dfm --json` (load, nets and every rule) **639 ms**. Both
are inside the budgets above, measured with `target/release/etcharion-app`.

Allocation, `dhat` in testing mode, 2 000 objects:

| Parser | Blocks | Bytes |
| --- | ---: | ---: |
| Gerber, 2 000 flashes | 43 | 361 833 |
| Excellon, 2 000 hits | 33 | 360 833 |

The tests pin 200 blocks and 1 MB, roughly twice the measured cost, so a clone
per object or a boxed node fails the build instead of hiding inside a loose
budget.

## 0.0.1 — GPU selection spike

| Check | Result | Date |
| --- | --- | --- |
| Adapters enumerated (Vulkan) | 2: Intel HD 520 integrated, NVIDIA 940M discrete | 2026-10-28 |
| Discrete adapter requested | `#1 NVIDIA GeForce 940M [Vulkan, discrete, driver 580.178.04]` | 2026-10-28 |
| Presentation on discrete | 300 frames, 1280x720, median **3.213 ms** (311 fps) | 2026-10-28 |
| Presentation on integrated | 300 frames, 1280x720, median **0.520 ms** (1924 fps) | 2026-10-28 |
| Out-of-range index rejected | `adapter index 9 is out of range; 2 adapters were found` | 2026-10-28 |

A clear-only frame is presentation-bound. The discrete path pays for a cross-GPU
copy into the compositor, so it is slower than the integrated device for an empty
frame; this is not a geometry-throughput comparison and says nothing about a real
board. The adapter choice gets revisited at 0.0.1 with the viewer, and at 0.0.2
with the million-object scene.

Command:

```bash
cargo run -p etcharion-app -- gpu-probe --gpu discrete --frames 300
```

## 0.0.1 — board viewer

board-D AGX Thor baseboard: 27 Gerber layers plus one Excellon drill file.
**958,957 parsed objects**, 0 unknown aperture macros, 0 unsupported commands,
0 failed region triangulations. The blank-frame check reports 107,501 of
262,144 pixels lit, so the board is drawn rather than a blank surface.

### Windowed shell

`etcharion view`, 1600x900, vertical sync on.

| Device | FPS |
| --- | ---: |
| NVIDIA 940M | 60.0 (display-paced) |
| Intel HD 520 | 60.0 (display-paced) |

A Wayland compositor delivers frames on its refresh cycle, so a window cannot
show more than the refresh rate whatever the present mode says. The shell number
proves the frame budget is met; it does not show the headroom.

### Offscreen throughput

`etcharion bench`, 1920x1080, one offscreen frame at a time with the GPU waited
on, so the number is independent of the compositor and of vertical sync.

| Scene | Device | Resolution | Instances drawn | Median frame | FPS |
| --- | --- | --- | ---: | ---: | ---: |
| Fabrication layers | NVIDIA 940M | 1920x1080 | 193,070 | 4.571 ms | **218.8** |
| Fabrication layers | Intel HD 520 | 1920x1080 | 193,070 | 15.040 ms | 66.5 |
| All 28 layers | NVIDIA 940M | 1920x1080 | 1,364,764 | 17.051 ms | 58.6 |

The same runs before the level-of-detail pass measured 4.978 / 16.559 /
18.587 ms, so dropping sub-pixel instances is worth about 9% on every device.

Release build (`cargo build --release`), 200 measured frames after 20 warmup
frames, `median` over per-frame timings that include the GPU wait.

Commands:

```bash
cargo run -p etcharion-app -- bench <board> --gpu discrete --frames 200 --size 1920x1080
cargo run -p etcharion-app -- view <board> --gpu discrete --frames 300
```

What the numbers say:

- The 940M clears the 60 fps target on fabrication geometry with **3.6x
  headroom** at 1080p; the HD 520 clears it with 1.1x. Both numbers are stable
  across repeated runs.
- Documentation artwork (`Fab`, `Courtyard`, `User`, `overlay`) adds 1,171,694
  instances — 86% of the scene — and costs 3.7x the frame time on the 940M. It
  is hidden by default, as in every CAM viewer, and the layer panel can bring
  any layer back.
- The offscreen path is faster than the window path on both devices (198.9
  against 140.5 on the 940M) because presenting through the compositor costs
  more than the frame itself. That is why throughput is measured offscreen.

## 0.0.2 — picking

board-D board, 958,957 objects, release build.

| Metric | Target | Result |
| --- | ---: | ---: |
| Pick index build | — | **463 ms** |
| Pick latency | < 5 ms | **0.004 ms** |
| Hits at a known pad, 50 repeats | — | 50/50 |

The index is a bulk-loaded R-tree over cached object extents. Bounds are
recorded when an object is added; recomputing them per query pushed the same
build to 4.8 s in a debug build and would have been worse in release.

The latency figure excludes the click-to-hit conversion, which is arithmetic on
two coordinates.

```bash
cargo run --release -p etcharion-app -- pick <board> --x 100 --y -100
```

## 0.0.5 — boolean kernel

board-D `F_Cu`, release build, `etcharion boolean --layer 8`.

| Metric | Result |
| --- | ---: |
| Rings in | 6,082 |
| Compounds out | 4,804 (812 holes) |
| Copper area | 4,399.295 mm² |
| Wall time | **237 ms** |

Runs on `i32` nanometres, so this is the whole board's copper as one union.

## 0.0.5 — pour

Whole-layer union including stroked traces, release build, `etcharion pour`.

| Fixture | Rings in | Regions out | Holes | Wall time |
| --- | ---: | ---: | ---: | ---: |
| board-C Universal, copper | 140 | 140 | 0 | 5 ms |
| board-A, copper | 1,484 | 48 | 1,360 | 84 ms |
| board-D AGX Thor, `F_Cu` | 12,657 | 3,170 | 786 | 431 ms |

board-A is the interesting row: a ground plane with 1,360 antipads collapses into
48 outer rings, which is what the boolean kernel is for. On the board-D board,
adding stroked traces to the union drops the region count from 4,804 to 3,170 —
pads and their traces became one piece of copper, as they should.

## 0.0.2 — model and load

| Metric | Target | Result | Date |
| --- | ---: | ---: | --- |
| 1M-object model load | < 6 s | — | — |
| Model RSS | < 250 MiB | — | — |
| Fit frame build | < 30 ms | — | — |
| Pick latency | < 5 ms | — | — |

## Part overlay, headless, 2026-11-21

The overlay builder is a `Shell` method and `Shell` needs a `wgpu::RenderState`,
so it is not callable without a window. This measures the work it does — build a
part frame, then draw its four lines and crosshair into the overlay buffer — on
the working project, `board-A`, 212 components, all with a stored outline.

Command: `cargo test -p etcharion-ui working_project -- --ignored --nocapture`,
debug build, 30 runs, median. Machine: Intel Core i5-6200U, 11 GiB, CachyOS.
A debug figure is an upper bound.

| Call | Frames built | Emitted | Median |
| --- | ---: | ---: | ---: |
| before, fit and high zoom | 212 | 212 | 20.1 ms |
| after, fit zoom, warm cache | 0 | 212 | 0.038 ms |
| after, high zoom, warm cache | 0 | 48 | 0.012 ms |

The cache fills once per board edit; after that a pan or a zoom step is one
comparison per component plus the lines of the parts that reach the viewport.

## Dock rows, headless, 2026-11-21

The Drill tab's rows are a per-frame cost that had no fixture of its own, so the
number comes from a synthetic layer: 100 000 holes across 64 tools, the shape of
a production drill file without the customer's data. `drill_rows` walks every
object once to count hits and slots per tool; the dock called it for the table
and again for the footer.

Command: `cargo test -p etcharion-ui a_large_drill_file -- --ignored --nocapture`,
debug build, 10 runs, median. Machine: Intel Core i5-6200U, 11 GiB, CachyOS. A
debug figure is an upper bound.

| Call | Rows built | Median |
| --- | ---: | ---: |
| before, `drill_rows` | 64 | 33.327 ms |
| after, `DrillRows::rows`, warm | 0 | below 0.001 ms |

Two calls per frame on the tab, so the pair was 66.7 ms and is now one key
comparison and one `Arc` clone each. The cache fills once per edit.

## Pad stack, headless, 2026-11-21

The pad stack paints a ring around each hole in view: the pad it lands in is
found through the pick index and its outline is built from the aperture. That
is board data, not camera data, and it was recomputed for up to 300 holes on
every frame. The measurement uses a synthetic board with a copper pad and a mask
opening on each of 300 holes.

Command: `cargo test -p etcharion-ui three_hundred_holes -- --ignored
--nocapture`, debug build, 10 runs, median. Machine: Intel Core i5-6200U,
11 GiB, CachyOS. A debug figure is an upper bound.

| Call | Outlines built | Median |
| --- | ---: | ---: |
| before, every frame | 300 | 18.769 ms |
| after, warm cache | 0 | 0.112 ms |

The cache fills once per board edit or visibility change and holds at most 4096
holes, so a long pan does not keep one entry per hole the board owns.

## DFM counts, headless, 2026-11-21

`Report::count` walks every finding, and four surfaces ask for two or three
severities on every frame while a report is installed; with waivers each call
also builds a set of the waived indices. The measurement is a synthetic report
of 5000 findings, twelve calls as a frame makes them.

Command: `cargo test -p etcharion-ui five_thousand_findings -- --ignored
--nocapture`, debug build, 10 runs, median. Machine: Intel Core i5-6200U,
11 GiB, CachyOS. A debug figure is an upper bound.

| Call | Walks | Median |
| --- | ---: | ---: |
| before, twelve `count` calls | 12 | 1.544 ms |
| after, twelve cached reads | 0 | 0.00039 ms |

The key is the report epoch and the waived count, so a new report, a waiver or
a cleared waiver set rebuilds the three numbers.

## Info panel sizes, windowed, 2026-11-21

With nothing selected, Info Selected prints the board's outline size and the size
of everything drawn, and `Board::drawing_bounds` walks every object of every
layer. The panel is redrawn every frame, so the owner's pan paid for the whole
board each time. `BoardSizes` keeps the two boxes keyed by board identity and
revision. Measured on the working project with a temporary per-stage timer, since
removed. Run on a release build so the figures are the ones the owner sees;
panning is driven at a fixed 4 points per frame because the harness has no
pointer.

Command: `ETCHARION_STAGE_TIMES=1 … view project.etchio --frames 200 --zoom 20
--no-vsync`, release build. Fixture: `board-A`, 11 layers, 38 063 objects,
212 parts, all layers on. Machine: Intel Core i5-6200U, 11 GiB, NVIDIA 940M,
Wayland/niri.

| Stage, ms/frame | Before | After |
| --- | ---: | ---: |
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

Figures are the median of the once-a-second stage sums over the run; the wall
clock is the median of every frame. The small rows moved within the run-to-run
spread (the same run drifts 15% from throttling), so only the inspector row is a
change and not noise. The board pass and presentation hold a ~26 ms floor for
this board in a window on this machine (38.5 fps with both panel columns
collapsed); an empty window is 16.7 ms.

The headless measurement of the same work is 6.894 ms per frame before and
0.00003 ms cached on a synthetic 38 060-object board in debug.

## Info panel sizes, headless, 2026-11-21

The same walk without a window: a synthetic board of 11 layers and 38 060
objects, the working project's shape without its data.

Command: `cargo test -p etcharion-ui a_large_drawing_measures_its_bounds_once --
--ignored --nocapture`, debug build, 10 runs, median. A debug figure is an upper
bound.

| Call | Median |
| --- | ---: |
| before, two bounds walks per frame | 6.894 ms |
| after, `BoardSizes::refresh`, warm | 0.00003 ms |

The cache fills once per board; a pan, a zoom, a selection or a unit switch
measures nothing, and a revision edit measures the new board once. Tests cover
the reuse, an edit that moves the drawing and a component-only edit that does
not.

## Parts search spellings, headless, 2026-11-21

The Parts table's search formatted `reference value footprint` and lowercased it
for every component on every frame the box was not empty.

Command: `cargo test -p etcharion-ui a_large_parts_table_measures_its_search --
--ignored --nocapture`, debug build, 10 runs, median. A debug figure is an upper
bound.

| Call, 10 000 synthetic parts | Median |
| --- | ---: |
| before, format and lowercase per part per frame | 4.503 ms |
| cold, spellings plus the row list, once per board and needle | 5.196 ms |
| after, a redraw with the same board and search | 0.00007 ms |

The names, their order and the rows they match are unchanged. The cache key is
the board identity, revision and component epoch plus the lowercased needle, so
a component edit, an undo and every keystroke rebuild exactly once; a pan does
nothing. Tests cover the three searched names, the reuse and both edits.

## Parts window rows, headless, 2026-11-21

The Parts window laid out every placed component in one unvirtualized
`ScrollArea` and formatted a `reference  value` label for each, every frame it
was open.

Command: `cargo test -p etcharion-ui a_large_parts_list_measures_its_labels --
--ignored --nocapture`, debug build, 10 runs, median. A debug figure is an upper
bound.

| Call, 10 000 synthetic parts | Before | After |
| --- | ---: | ---: |
| labels formatted per frame | 1.244 ms (10 000) | 0.00349 ms (30) |
| rows laid out per frame | 10 000 | 29 |

A 524-point body at a 20-point pitch shows 29 rows including the dock's
two-row margin, which `panels::list_band` computes from the same
`visible_rows` rule the tables use; the two spacers keep the scroll bar and
offset describing all 10 000. Labels, order and selection are unchanged.

## Board labels borrow their text, headless, 2026-11-21

`pin_labels` and `part_references` cloned every pin number, net name and part
reference they returned, up to both 400-label caps, on every frame at label
zoom.

Command: `cargo test -p etcharion-ui a_full_label_cap_measures_its_clones --
--ignored --nocapture`, debug build, 10 runs, median, both caps full.

| Call, 400 pin labels and 400 references | Before | After |
| --- | ---: | ---: |
| one frame of both walks | 0.356 ms, 800 clones | 0.070 ms, 0 clones |

`PinLabel` and `PartLabel` now hold `&str` borrowed from the board's pin and
component strings; positions, the cap, the net/pin split and the draw order are
unchanged, and a test pins each pointer to the board's own string.

## Aperture row code lookup, headless, 2026-11-21

`ApertureRows::rows` found each code's use count by scanning the layer row's
whole aperture list inside the code loop: quadratic in a layer's D-codes,
whenever the rows were rebuilt.

Command: `cargo test -p etcharion-ui
a_wide_aperture_layer_measures_its_code_lookups -- --ignored --nocapture`,
debug build, 10 cold builds, median, one layer with 4 000 D-codes each used
once.

| Call, 4 000 codes | Median |
| --- | ---: |
| before, linear scan per code | 76.933 ms |
| after, map query per code | 15.481 ms |

`LayerRow::apertures` is now the `BTreeMap<u32, usize>` it was already built
from, so the row is counted once in `for_layer` and the row build queries it.
The remaining 15 ms is the 4 000 localized shape names, built once per board
edit; the rows, labels, counts and order are unchanged.

## Stencil override list, headless, 2026-11-21

The Stencil panel collected `(layer index, code, cloned layer name)` for every
copper aperture on every frame, even while the override header was collapsed.

Command: `cargo test -p etcharion-ui
a_wide_stencil_board_measures_its_override_list -- --ignored --nocapture`,
debug build, 10 runs, median, two copper layers with 4 000 codes each.

| Call, 2 × 4 000 codes | Median |
| --- | ---: |
| before, rebuilt per frame, collapsed or not | 1.752 ms, 8 000 name clones |
| cold, once per board | 1.492 ms |
| after, a redraw and a collapsed header | 0.00005 ms, 0 built |

`StencilApertures` keys the rows by board identity and revision, and the body
asks for them only inside `CollapsingHeader::show`, so a collapsed header only
scans the copper layers for emptiness. Rows, layer names, order and the
override keys are unchanged.

## Visible layer flags, headless, 2026-11-21

The board pass, the pad stack and the label paths each ask for
`layer_row::visible_flags`, which builds a fresh `Vec<bool>` of every layer.

Command: `cargo test -p etcharion-ui eleven_visible_flags_measure_their_three_
calls -- --ignored --nocapture`, debug build, 10 runs, median, 11 layers, three
calls as a frame asks.

| Call | Median |
| --- | ---: |
| three calls × 11 layers | 0.00248 ms |

Measured and refused: 2.5 µs is 0.015% of a 16.7 ms frame, and a vector kept in
the frame state would have to be invalidated on every row visibility write, mode
switch and board load to save that. The allocation is real but below the cost of
the invalidation it would need.

## Stackup window revision churn, headless, 2026-11-21

The Stackup window's row grid wrote through `SharedBoard::DerefMut`, which moves
the board revision — the key of every per-board cache — so every frame it was
open rebuilt the nets, the sizes, the drill and aperture rows and the rest.
Debug build, upper bound. Command: `cargo test -p etcharion-ui
the_stackup_window_measures -- --ignored --nocapture`, plus a temporary bump
counter (removed; its numbers are here and in `metrics-log.md` 0.0.772).

| Synthetic board, 11 layers, 38 060 objects | Median |
| --- | ---: |
| net extraction, once per revision bump | 1 230 ms cold, 1 010–1 035 ms warm (3 rounds) |
| `BoardSizes`, once per bump | 8.6 ms cold, 5.8 ms warm |
| pin report and aperture rows, once per bump | below 0.05 ms each |
| revision advances while the window is open, before | 24 of 24 frames |
| revision advances after `edit_stackup` | 0 of 24 frames |

The window's own draw on a 19-row stackup, same harness, 24 frames, median of
five runs:

| Frame | Before | After |
| --- | ---: | ---: |
| first frame | 6.9 ms | 8.5 ms |
| warm median | 0.50 ms | 0.55 ms |
| preview slabs built on an idle frame | 19 | 0 |

The draw was never the cost: the per-frame cache rebuilds were. The first frame
now builds the cached copy once (19 slabs) and every frame after reads it.

## The edit path leaves the frame thread, headless, 2026-11-23

The click that edited the board ran the connectivity extraction, the pin report,
`Scene::build`, `BoardGpu::new` and `PickIndex::build` before the frame could
end. Both now go to a worker with an `Arc<Board>` snapshot; the frame requests
and returns.

Command: `cargo test -p etcharion-ui an_edit_measures -- --ignored --nocapture`,
and the same with `--release`; median of three, synthetic board of 11 layers and
38 060 objects, the shape of the 0.0.772 fixture. The GPU upload needs a device
and is not in the test, so the before column is a lower bound.

| One edit, 38 060 objects | Before, on the frame | After, request to worker |
| --- | ---: | ---: |
| debug | 904.2 ms | 0.062 ms |
| release | 66.9 ms | 0.043 ms |

A stubbed worker that sleeps 120 ms returns from `Worker::start` in under
16.7 ms, which is the frame budget; the test asserts it. Two edits in a row leave
only the newer answer readable, and a failed nets pass empties the answers and
reports the reason instead of leaving the previous net table on screen. What
stays synchronous: `rebuild_layers` (one row per layer, 11), `refresh_overlay`
(the selection boxes), and the status line, which is why the frame still draws
while a build runs.

## The Trim preview leaves the full walk, headless, 2026-11-23

`trim_crossings` walked every object of every visible layer, every segment of
each, once per frame while the Trim line followed the pointer. It now queries the
pick index with the line's box, rejects a segment by its own box, and sorts the
hits so the crossings and their order are the ones the walk produced.

Command: `cargo test -p etcharion-ui a_trim_line_measures -- --ignored
--nocapture`, and the same with `--release`; median of ten, synthetic dense board
of 8 layers and 32 000 small objects, one line across the 300 mm field. The test
also compares the two scans on the same fixture, and the indexed one must return
the same crossings.

| One trim line, 32 000 objects | Full walk | Index query |
| --- | ---: | ---: |
| debug | 5.781 ms | 0.331 ms |
| release | 1.364 ms | 0.065 ms |

The walk's cost is per object and per segment; the indexed scan's is per
candidate. A line laid along a dense band still returns those objects, which is
why a vertical or diagonal line costs a little more than an empty field.

## The dock's tables build only the band, headless, 2026-11-23

The aperture table, the nets table, the findings tab and the DFM window built
every row they held on every frame. Each now uses `band()` from
`panels/table_rows.rs`: the visible range, one leading and one trailing spacer
for the rest, so the scroll extent, the order and the row content stay.

Command: `cargo test -p etcharion-ui a_long_table_measures -- --ignored
--nocapture`, and the same with `--release`; egui_kittest at 420 × 700, one
frame after two settling frames, 5 000 rows of a checkbox, a code, a shape name
and a use count — the aperture table's row.

| 5 000 rows, one frame | Full list | Band in view |
| --- | ---: | ---: |
| debug | 79.781 ms | 0.408 ms |
| release | 53.534 ms | 0.296 ms |

`a_five_thousand_row_table_builds_only_the_band_in_view` pins the range: the top
of the list starts at row 0, a 300-point viewport builds 13–15 rows, the same
viewport builds the same count halfway down, and an offset past the end builds
the last page rather than an empty stretch. Row content, the Show checkboxes,
the group toggles and the row clicks are the same widgets in the same order; the
stripe a grid painted is drawn by `striped_row` so the tables keep their banded
look.

## The label buffer stops following the camera, headless, 2026-11-23

The D-code anchors were queried from the exact viewport every frame and the
buffer key hashed the anchor list, so a pan frame found a new set, rebuilt the
segments and uploaded 0.6–2 MB; the audit measured 16.2 ms of query and sort on
2 000 accepted anchors. `label_cache.rs` queries the viewport grown by a quarter
and snapped to that cell, so a pan inside a cell changes nothing, and the buffer
keys on the anchor set, the zoom and the display scale.

Command: `cargo test -p etcharion-ui a_pan_measures -- --ignored --nocapture`,
and the same with `--release`; twenty frames of a 0.05 mm pan at 40 points/mm on
a dense field of 80 × 160 flashes, 2 000 accepted anchors. The upload is counted
as segments × 32 B, the size of one instance.

| 20 pan frames, 2 000 anchors | Per-frame query | Cached |
| --- | ---: | ---: |
| debug, per frame | 20.774 ms | 0.0004 ms |
| release, per frame | 2.993 ms | 0.0001 ms |
| buffer uploaded, total | 30 000 KiB | 1 500 KiB |
| index queries | 20 | 1 |

What invalidates what: a **board edit** changes the identity and the revision,
so the labels are queried again on the new flashes; a **zoom** changes the scale,
which sets the glyph box and the spacing test, so both the query and the upload
are redone; a **layer toggle** changes the visible flags, so a hidden layer's
codes disappear at once; a **hidden drill tool** changes a fingerprint of the
dock's hidden codes. A **pan** is in the key only as the snapped box: inside a
cell it invalidates nothing, and crossing one re-queries once while the labels
keep their world positions, because the box always covers the viewport and the
spacing distance around it.

## The pad stack draws a circle, headless, 2026-11-23

The audit estimated 0.4–1 ms per frame for `paint_padstack` on 4 000 drill
objects and 300 ring `Vec`s. Neither figure reproduced: the drill walk costs
0.08 ms in debug on 8 192 objects, and the pick index the audit proposed costs
more than the walk it would replace. What the frame actually pays is the ring:
every cached outline was in nanometres and converted point by point, sixty-four
points for a round pad.

Command: `cargo test -p etcharion-ui three_hundred_holes_measure_the_pad_stack_
frame -- --ignored --nocapture`, and the same with `--release`; median of twenty
frames of one frame path, 300 holes, mask hidden so the round copper pad wins.

| One frame, 300 holes | Before | After |
| --- | ---: | ---: |
| debug | 1.0252 ms | 0.1777 ms |
| release | 0.2905 ms | 0.0162 ms |

The refusal, same command style:
`cargo test -p etcharion-ui the_index_query_costs_more_than_the_drill_walk -- --ignored
--nocapture`, 8 192 objects, 1 254 hits in the canvas box.

| Hole scan | Before, drill walk | Pick index and sort |
| --- | ---: | ---: |
| debug | 0.0793 ms | 1.3909 ms |
| release | 0.0056 ms | 0.0557 ms |

The stack keeps its holes in one buffer reused frame to frame (the second list,
`spots`, is gone), `PadOutlines` stores a round pad as a radius and draws it with
the circle primitive, and the other shapes are cached in millimetres relative to
the hole instead of nanometres. A round pad is cached as a circle whatever the
zoom; a board edit and a layer toggle invalidate the outlines by identity,
revision and visible flags, as before.
