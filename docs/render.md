# Renderer and GPU selection

The board and the interface are drawn into **one wgpu surface**. There is no
widget compositing step: the board is a set of wgpu pipelines and the egui pass
is drawn on top in the same command encoder.

This is the structural difference from the Qt attempts, where a
`QQuickWidget` was composited under a repainting `QGraphicsView` and the
application could not choose the GPU at all.

## Status (2026-10-28)

`etcharion gpu-probe --gpu discrete` enumerates both Vulkan devices, requests
the discrete one by index and presents frames on it under niri/Wayland, with no
XWayland and no GLX. The fallback ladder below is therefore **not in use**; it
stays documented because a driver or compositor update can change that.

Measured on the development machine, 1280x720, 300 frames:

| Device | Median frame |
|---|---|
| NVIDIA GeForce 940M (discrete) | 3.213 ms |
| Intel HD Graphics 520 (integrated) | 0.520 ms |

A clear-only frame is presentation-bound, and the discrete path pays for a
cross-GPU copy into the compositor. That number says nothing about geometry
throughput; with a real board on screen the discrete device is three times
faster. Details in [benchmarks.md](benchmarks.md).

`etcharion view` opens the egui shell, which draws the board through the same
`BoardGpu` as `etcharion bench`. The shell is paced by the compositor to the
refresh rate, so it can prove the frame budget is met but not how much headroom
is left; `bench` renders offscreen and waits for the GPU to get the throughput
number.

## GPU selection

The application owns adapter selection. `wgpu` enumerates physical devices
directly, so the discrete GPU is a choice rather than a driver side effect:

```text
--gpu discrete     prefer DeviceType::DiscreteGpu
--gpu integrated   prefer DeviceType::IntegratedGpu
--gpu index:N      exact adapter index, for diagnostics
--gpu software     allow a CPU adapter
```

The default is `discrete`, falling back to `integrated` and then to `software`.
The chosen adapter name, driver and backend are shown in **Help > About** and
written to the log, because "which GPU am I on" must never be a guess.

The development machine exposes both devices to one Vulkan loader:

```text
#0 Intel(R) HD Graphics 520 (SKL GT2)   [Vulkan, integrated, Mesa 26.2.4]
#1 NVIDIA GeForce 940M                  [Vulkan, discrete, driver 580.178.04]
```

`--gpu index:N` refers to this enumeration order. The backends are pinned to
Vulkan: enabling the GL backend makes Mesa initialise EGL and print driver noise
on every start, and Vulkan is the only backend this renderer targets. A GL
fallback would be a separate decision, not an accident of enumeration.

## Failure ladder

Presentation on a discrete GPU under a Wayland compositor can fail for reasons
outside the application's control (dma-buf modifier negotiation between the
driver and the compositor). When it does:

1. **Direct Vulkan WSI on the discrete device.** The current, working path.
2. **Offscreen render on the discrete device, read back, upload to the
   integrated device.** Slower, still correct, still uses the discrete GPU for
   geometry.
3. **Integrated device.** Sufficient for 2D vector content with instancing and
   LOD.
4. **Software adapter.** Correct but slow; never the default.

Every fallback is logged with the reason. A fallback is a degradation, not a
failure, and it must never produce a black window.

## Board path

A parsed board becomes three buffers:

| Buffer | Primitive | Instance |
|---|---|---|
| Segments | traces and sampled arcs | start, end, half width |
| Shapes | flashes | centre, half extent, corner radius, rotation |
| Triangles | regions | position, colour |

- A trace or arc is one instance per segment. The vertex shader expands a quad
  around the segment and the fragment shader evaluates the capsule distance, so
  caps are round and edges are antialiased without CPU expansion.
- A flash is one instance. Circles, rectangles and obrounds are the same
  rounded-box shader with a different corner radius; a polygon or a macro flash
  becomes one instance per primitive or a triangulated fan.
- A region is triangulated once with `earcut`, holes included, and cached.
- Instances are grouped by layer and each layer keeps its ranges, so a frame is
  one draw per primitive kind per layer and the compositing order is explicit.

A macro aperture is evaluated once at `ADD` time, not per flash: KiCad emits one
D-code per pad size, so the expansion is shared.

### Documentation layers

`Fab`, `Courtyard`, `User` and `overlay` artwork duplicates the copper at four
times the instance count. They are hidden by default — as in every CAM viewer —
and `--show-documentation` draws them. On the board-D board the difference is
140 fps against 48 fps.

### Blank-frame check

After the buffers are uploaded the viewer renders one 512x512 frame offscreen,
reads it back and counts pixels that differ from the clear colour. A parser or
shader regression that produces an empty scene is caught without a human looking
at a window.

## Buffers

- Geometry is built once per layer and kept in static vertex and index buffers.
  Nothing is rebuilt during pan or zoom.
- Layers above a threshold are split into a square tile grid; each tile stores
  its world-space bounds for culling.
- Traces are drawn as instanced segments with a signed-distance fragment shader,
  which gives round caps and antialiasing without CPU expansion.
- Flashes are instanced quads with the aperture shape evaluated in the shader;
  custom outlines fall back to a triangulated instance.
- Regions are triangulated once, with holes, and cached per tile.
- Negative layers are resolved with the stencil buffer, not by CPU subtraction.
- Text (D-code labels, measurements) comes from a glyph atlas.

## Level of detail

Level of detail is a vertex-shader decision, not a second buffer. The camera
carries a minimum pixel size; an instance whose smallest on-screen dimension is
below it emits degenerate vertices outside the clip volume, so it costs no
fragments and no rasterisation.

The threshold is `0.9` pixels: a one-pixel trace must stay visible, but a
sub-pixel feature is a dotted mess that costs a triangle each. On the board-D
board this lifts the fabrication scene from 200.9 to 218.8 fps and the
documentation-laden scene from 53.8 to 58.6 fps on the 940M, and the integrated
GPU from 60.4 to 66.5 fps.

Tiles were the original plan and are deferred: at the sizes measured so far a
single draw per layer per primitive kind is not the bottleneck, and tiling would
buy nothing that LOD does not already deliver. When a board appears whose
off-screen geometry dominates the frame, tiles come back as a way to skip draws
rather than to skip fragments.

## Hit testing

Picking never reads the GPU. A bulk-loaded R-tree over object bounding boxes
narrows a click to a few candidates, then an exact test runs on those only:

| Kind | Test |
|---|---|
| Trace, arc | point-to-segment distance against half the stroke width |
| Region | point in polygon, plus edge distance for a near miss |
| Flash | aperture shape: radius for circles and polygons, box for rectangles |

Among the candidates that pass, the smallest bounding box wins, which is what a
user expects when clicking a pad on top of a pour. Hidden layers are skipped, and
the search radius is the click tolerance converted from pixels at the current
zoom.

Bounds are recorded when the object is added, not recomputed per query. Without
that cache the index build recomputes every polyline extent and takes nearly five
seconds on the board-D board; with it the cost is the R-tree itself.

## Budget

| Scene | Target |
|---|---|
| 1M objects, 1080p, full fit | 60 FPS on integrated, 120 FPS on the discrete GPU |
| Open a 1M-object board | under 6 s, model and geometry included |
| Interactive pan at 8x zoom | no frame above 33 ms |

Numbers are recorded in [benchmarks.md](benchmarks.md) with the machine and the
date. A budget without a measurement is a wish.
