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

Jetson AGX Thor baseboard, 27 Gerber layers. `etcharion view`, 300 frames,
no vsync, full fit.

| Scene | Device | Resolution | Instances drawn | Median frame | FPS |
|---|---|---|---:|---:|---:|
| Fabrication layers | NVIDIA 940M | 1920x1080 | 189,722 | 7.115 ms | **140.5** |
| Fabrication layers | Intel HD 520 | 1920x1080 | 189,722 | 22.746 ms | 44.0 |
| Fabrication layers | Intel HD 520 | 640x360 | 189,722 | 15.165 ms | 65.9 |
| Fabrication layers | NVIDIA 940M | 640x360 | 189,722 | 6.967 ms | 143.5 |
| All 27 layers | NVIDIA 940M | 1600x900 | 1,361,416 | 20.656 ms | 48.4 |
| All 27 layers | Intel HD 520 | 1600x900 | 1,361,416 | 26.262 ms | 38.1 |

Parsed: **955,609 objects** across 27 layers, 0 unknown aperture macros, 0
unsupported commands, 0 failed region triangulations. `verify` reports 108,052
of 262,144 pixels lit in an offscreen frame, so the board is drawn rather than a
blank surface.

What the numbers say:

- The discrete GPU is **fill-insensitive** here — 143.5 fps at 640x360 against
  140.5 fps at 1080p — so it is bound by geometry submission, not by resolution.
- The integrated GPU is fill-bound: 65.9 fps at 640x360, 44.0 fps at 1080p.
- Documentation artwork dominates the cost. `Fab`, `Courtyard`, `User` and
  `overlay` layers add 1,171,694 instances — 86% of the scene — and drop the
  940M from 140.5 to 48.4 fps. They are hidden by default, as in every CAM
  viewer; `--show-documentation` draws them.
- The 940M clears the 60 fps target with 2.3x headroom on fabrication geometry.
  The HD 520 does not, which is expected for a 2015 Skylake iGPU.

Not measured yet: drill layers (Excellon is not parsed at 0.0.1, so the board
loads 27 layers against the 35 the Python oracle reports).

Command:

```bash
cargo run -p etcharion-app -- view \
  ~/Projects/openCAM/fixtures-private/kicad/examples/jetson-agx-thor-baseboard \
  --gpu discrete --frames 300 --size 1920x1080
```

## 0.0.2 — model and load

| Metric | Target | Result | Date |
|---|---:|---:|---|
| 1M-object model load | < 6 s | — | — |
| Model RSS | < 250 MiB | — | — |
| Fit frame build | < 30 ms | — | — |
| Pick latency | < 5 ms | — | — |
