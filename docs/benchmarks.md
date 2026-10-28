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

## 0.0.1 — viewer

| Scene | FPS (integrated) | FPS (discrete) | Frame build | Date |
|---|---:|---:|---:|---|
| 100k objects, fit | — | — | — | — |
| 1M objects, fit | — | — | — | — |
| 1M objects, 8x | — | — | — | — |

## 0.0.2 — model and load

| Metric | Target | Result | Date |
|---|---:|---:|---|
| 1M-object model load | < 6 s | — | — |
| Model RSS | < 250 MiB | — | — |
| Fit frame build | < 30 ms | — | — |
| Pick latency | < 5 ms | — | — |
