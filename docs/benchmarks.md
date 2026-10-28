# Benchmarks

Every number here carries the machine, the driver and the date. A number without
that context is deleted, not quoted.

## Rules

- Measure a release build (`cargo bench` or `--profile profiling`), never a debug
  build.
- Report the **median**, and the sample count. A single run is an anecdote.
- A performance claim in a commit message must point at a section in this file.
- A regression beyond the recorded budget fails CI; a regression inside the
  budget is a note, not a blocker.

## Budgets

| Check | Budget | Measured by | Current |
|---|---:|---|---:|
| Frame, 1280×720, OpenAir-Max | 16.7 ms median | `view --frames 300` | 16.8 ms (debug) |
| Load, 30 Gerber layers, 35 144 objects | 2 s | `view` startup log | not recorded |
| DFM, OpenAir-Max, 30 layers | 1 s | `dfm` | not recorded |

A budget is a number with a date, not a feeling. Raising one is a commit with a
written reason; a regression inside the budget is a note in
`docs/metrics-log.md`, not a blocker. Anything above the budget fails review.

`not recorded` means exactly that: no number has been taken yet. A debug figure
is an upper bound and is labelled as such; it does not become a release claim by
being copied into the table.

## Development machine

| Field | Value |
|---|---|
| CPU | *(fill in)* |
| Integrated GPU | Intel HD Graphics 520 (SKL GT2), Mesa 26.2.4 |
| Discrete GPU | NVIDIA GeForce 940M, driver 580.178.04 |
| Vulkan | 1.4.363 |
| Session | Wayland, niri (Smithay compositor) |
| Display | 1920x1080 |

## 0.0.1 — GPU selection spike

| Check | Result | Date |
|---|---|---|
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

Jetson AGX Thor baseboard: 27 Gerber layers plus one Excellon drill file.
**958,957 parsed objects**, 0 unknown aperture macros, 0 unsupported commands,
0 failed region triangulations. The blank-frame check reports 107,501 of
262,144 pixels lit, so the board is drawn rather than a blank surface.

### Windowed shell

`etcharion view`, 1600x900, vertical sync on.

| Device | FPS |
|---|---:|
| NVIDIA 940M | 60.0 (display-paced) |
| Intel HD 520 | 60.0 (display-paced) |

A Wayland compositor delivers frames on its refresh cycle, so a window cannot
show more than the refresh rate whatever the present mode says. The shell number
proves the frame budget is met; it does not show the headroom.

### Offscreen throughput

`etcharion bench`, 1920x1080, one offscreen frame at a time with the GPU waited
on, so the number is independent of the compositor and of vertical sync.

| Scene | Device | Resolution | Instances drawn | Median frame | FPS |
|---|---|---|---:|---:|---:|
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

Jetson board, 958,957 objects, release build.

| Metric | Target | Result |
|---|---:|---:|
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

Jetson `F_Cu`, release build, `etcharion boolean --layer 8`.

| Metric | Result |
|---|---:|
| Rings in | 6,082 |
| Compounds out | 4,804 (812 holes) |
| Copper area | 4,399.295 mm² |
| Wall time | **237 ms** |

Runs on `i32` nanometres, so this is the whole board's copper as one union.

## 0.0.5 — pour

Whole-layer union including stroked traces, release build, `etcharion pour`.

| Fixture | Rings in | Regions out | Holes | Wall time |
|---|---:|---:|---:|---:|
| Flagman Universal, copper | 140 | 140 | 0 | 5 ms |
| sample-HFv3, copper | 1,484 | 48 | 1,360 | 84 ms |
| Jetson AGX Thor, `F_Cu` | 12,657 | 3,170 | 786 | 431 ms |

sample is the interesting row: a ground plane with 1,360 antipads collapses into
48 outer rings, which is what the boolean kernel is for. On the Jetson board,
adding stroked traces to the union drops the region count from 4,804 to 3,170 —
pads and their traces became one piece of copper, as they should.

## 0.0.2 — model and load

| Metric | Target | Result | Date |
|---|---:|---:|---|
| 1M-object model load | < 6 s | — | — |
| Model RSS | < 250 MiB | — | — |
| Fit frame build | < 30 ms | — | — |
| Pick latency | < 5 ms | — | — |
