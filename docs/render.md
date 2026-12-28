# Renderer and GPU selection

The board and the interface are drawn into **one wgpu surface**. There is no
widget compositing step: the board is a set of wgpu pipelines and the egui pass
is drawn on top in the same command encoder.

This is the structural difference from the Qt attempts, where a
`QQuickWidget` was composited under a repainting `QGraphicsView` and the
application could not choose the GPU at all.

## Status

`etcharion gpu-probe --gpu discrete` enumerates both Vulkan devices, requests
the discrete one by index and presents frames on it under niri/Wayland, with no
XWayland and no GLX. The fallback ladder below is therefore **not in use**; it
stays documented because a driver or compositor update can change that.

Measured on the development machine on 2026-10-28, 1280x720, 300 frames:

| Device | Median frame |
| --- | --- |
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

`--gpu index:N` refers to this enumeration order. On Linux and the BSDs the
backends are pinned to Vulkan: enabling the GL backend makes Mesa initialise EGL
and print driver noise on every start. On Windows the loader asks for Vulkan
first and DX12 second, and an adapter's backend ranks before its device type;
see [windows.md](windows.md#gpu-backends). On macOS the requested backend is
Metal, because there is no Vulkan runtime there; see [macos.md](macos.md). A GL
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
| --- | --- | --- |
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
  Before triangulation a display-only pass refines polygonised circles and
  partial arc runs (round caps, fillets, rounded corners and clear-area holes)
  to a 200 nm chord sagitta while leaving straight edges and genuine corners
  alone; a turn of 90° or more between neighbours is a corner, not a sampled arc,
  so four corners of a rectangular notch are never rounded into a blob. Vertices
  within 2 nm of the chord through their neighbours are dropped first, and a
  pour whose cutouts total more than 20 000 vertices keeps the file sampling on
  those holes instead of refining them, which keeps hole-heavy planes fast to
  triangulate. The model, exports and edits keep the file geometry.
- Instances are grouped by layer and each layer keeps its ranges, so a frame is
  one draw per primitive kind per layer and the compositing order is explicit.

A macro aperture is evaluated once at `ADD` time, not per flash: KiCad emits one
D-code per pad size, so the expansion is shared.

### Offscreen canvas, multisampling and render scale

The egui paint callback no longer draws the board straight into the interface
pass. In `prepare` it renders into a `CanvasTarget` in `etcharion-render`, and in
`paint` it covers the callback rectangle with the resolved texture. The extra
pass buys two things the shared pass cannot give:

- a multisampled colour attachment with a single-sample resolve target. The
  sample count is pipeline state, so `BoardGpu` builds one segment/shape/region
  set for each of 1, 2 and 4 samples and picks the set that matches the target;
- a render scale. The target is the canvas in physical pixels multiplied by the
  preference (1.0, 1.5 or 2.0), and the camera handed to the board pass is
  scaled by the factor the target actually reached. The blit stretches the
  larger target back onto the same rectangle.

Picking is unchanged: `View` and the camera still use the screen rectangle and
screen pixels. Only the offscreen camera, viewport, label size, cursor glyph and
overlay stroke are multiplied by the achieved factor, so a hit test, the
selection frame and origin markers stay in screen points.

The adapter decides what is available. The device enables
`TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` when the adapter offers it, so the
counts the format reports are the counts wgpu will accept; without the feature
a Vulkan format that offers two samples is rejected for asking for exactly that.
`CanvasTarget` reads those counts, walks 4 → 2 → 1, and clamps the target size to
`max_texture_dimension_2d` while keeping the aspect. A device that offers no
multisampling therefore renders at one sample instead of failing; a target
reduced by the texture limit reports its real factor back to the camera, so the
view stays the same.

### Documentation layers

`Fab`, `Courtyard`, `User` and `overlay` artwork duplicates the copper at four
times the instance count. Mechanical and `Other` documentation layers are hidden
by default — as in every CAM viewer — and the layer list toggles them back on.
`bench --all-layers` includes them in a measurement run. In the initial 0.0.1
board-D measurement the difference was 140 fps against 48 fps.

### Blank-frame check

After the buffers are uploaded the viewer renders one 512x512 frame offscreen,
reads it back and counts pixels that differ from the clear colour. A parser or
shader regression that produces an empty scene is caught without a human looking
at a window.

## Buffers

- Geometry is built once per layer and kept in static vertex and index buffers.
  Nothing is rebuilt during pan or zoom.
- Traces are drawn as instanced segments with a signed-distance fragment shader,
  which gives round caps and antialiasing without CPU expansion.
- Flashes are instanced quads with the aperture shape evaluated in the shader;
  custom outlines fall back to a triangulated instance.
- Regions are triangulated once, with holes, and cached.
- Clear-polarity primitives are skipped by the GPU scene and counted in
  `Scene::skipped_clear`; layer polarity is preserved in the model and writers
  rather than inverted in this pass.
- Text (D-code labels, measurements) comes from a glyph atlas.

## Level of detail

Level of detail is a vertex-shader decision, not a second buffer. The camera
carries a minimum pixel size; an instance whose smallest on-screen dimension is
below it emits degenerate vertices outside the clip volume, so it costs no
fragments and no rasterisation.

The threshold is `0.9` pixels: a one-pixel trace must stay visible, but a
sub-pixel feature is a dotted mess that costs a triangle each. In the 0.0.1
board-D measurement (2026-10-29) this lifted the fabrication scene from 200.9 to
218.8 fps and the documentation-laden scene from 53.8 to 58.6 fps on the 940M,
and the integrated GPU from 60.4 to 66.5 fps.

Tiles were the original plan and are deferred: at the sizes measured so far a
single draw per layer per primitive kind is not the bottleneck, and tiling would
buy nothing that LOD does not already deliver. When a board appears whose
off-screen geometry dominates the frame, tiles come back as a way to skip draws
rather than to skip fragments.

## Suspend, resume and device loss

A Wayland window that is entirely black after the laptop wakes is not a
missing board draw: the egui pass is not reaching the compositor either, so
the panels and menus are gone as well. Two failures look like that, and the
startup log distinguishes them.

### What eframe 0.36.2 already handles

`egui-wgpu` 0.36.2 calls `WgpuConfiguration::on_surface_status` for every
acquisition that is not `Success` (`egui-wgpu-0.36.2/src/lib.rs:346-352`). The
default action map is `Outdated` → reconfigure, `Lost` → recreate the surface,
`Occluded` and everything else → skip the frame
(`egui-wgpu-0.36.2/src/lib.rs:389-413`). A recreation is deferred to the next
paint: `Painter::paint_and_update_textures` checks `needs_recreate` and calls
`recreate_surface` (`egui-wgpu-0.36.2/src/winit.rs:516-524`), which drops the
old `wgpu::Surface`, calls `Instance::create_surface(Arc::clone(window))` and
configures the new one (`egui-wgpu-0.36.2/src/winit.rs:141-168`). On Wayland
that is a new `VkSurfaceKHR` for the same `wl_surface`, so the surface path is
not the missing piece: eframe does recreate it after `Lost`, and again after
`Outdated`.

`Suboptimal` and `Success` never reach the callback, and eframe ignores the
return value of `paint_and_update_textures`, so an application cannot see a
present from the integration. That is why the log records every failure and a
watchdog records the absence of frames, rather than claiming to know every
successful present.

### What nothing handles: a lost device

eframe 0.36.2 does not read `device.lost` anywhere. wgpu 30 exposes it as
`Device::set_device_lost_callback`, not as a future
(`wgpu-30.0.1/src/api/device.rs:681-687`; the reason is `DeviceLostReason` in
`wgpu-types-30.0.1/src/lib.rs:554-558`). On the NVIDIA Vulkan driver a suspend
can lose the device: `get_current_texture` then fails or returns a buffer
nothing can write, every submit is dropped, and the compositor keeps showing
the last committed surface — black after the wake. No amount of redraw
requests helps, which is the owner's report: moving, resizing and switching
windows leave it black.

This is the suspected cause. The confirming line on the next resume is:

```text
gpu [NVIDIA GeForce 940M [Vulkan, ...]] device lost: frame 1234, surface 1600x900: Unknown: ...
```

Surface trouble without that line has a different meaning: repeated
`surface: ... Lost -> recreate surface` means the surface object keeps dying;
repeated `Outdated -> reconfigure` means the compositor keeps invalidating the
configuration; `no frame for ...` means the event loop stopped painting before
any acquisition ran. If the file ends at the last frame before sleep with none
of these lines, the process never got a frame after the wake, and the
compositor or session is the place to look.

### Detection

All of it goes to the startup log (`~/.local/state/etcharion/startup.log`,
`%LOCALAPPDATA%\etcharion\startup.log` on Windows), which is truncated at each
launch:

- `gpu [adapter] surface:` one line per non-`Success` acquisition, with the
  frame number, the surface size, the status, the action and the length of the
  failure streak. `Occluded` is written once per streak, because a hidden
  window acquires nothing on purpose and a line per hidden frame would bury the
  evidence;
- `gpu [adapter] device lost:` the reason wgpu delivered, once;
- `gpu [adapter] window:` focus lost/gained and occluded/visible transitions.
  egui 0.36 has no `WindowFocused` viewport event — `ViewportEvent` only has
  `Close` — so the shell watches `ViewportInfo::focused` and `occluded`;
- `gpu [adapter] resume:` the wall-clock gap has run at least a minute ahead of
  the monotonic gap over the same interval, logged as
  `gap N s (monotonic M s)`. Neither gap alone is evidence: a background
  window that owes no frame produces no frames, so ten idle minutes grow both
  clocks by ten minutes. Only a suspend separates them, because Linux stops
  `CLOCK_MONOTONIC` while the wall clock keeps going. A minute of skew is far
  beyond scheduler delay or a slow frame. A long idle is therefore silent, with
  no `resume:` line and no relaunch;
- `gpu [adapter] watchdog:` no frame for ten seconds while a frame was due, plus
  a repaint request so a stuck loop gets another chance. An idle window owes no
  frame, so the watchdog leaves it asleep instead of waking and rebuilding it;
- `gpu [adapter] recover: rebuilt:` every recovery rebuild, with the object
  count, the board revision and whether the device was already lost;
- `gpu [adapter] recovery file:` the copy an unsaved board was written to
  before a relaunch;
- `gpu [adapter] relaunch:` every decision: `waiting for the compositor`, the
  reason and delay a child was started with, `manual`, or `blocked <why>`.

The discriminator is the wall-minus-monotonic skew, not `CLOCK_BOOTTIME`: this
build has no direct `libc` dependency, and `std::time::Instant` is the
monotonic clock already carried by the frame. A wall clock stepped by NTP is
the remaining approximation; a one-minute step is rare, and the recovery only
starts after a board is open and its edits are preserved.

The surface callback is installed in `crates/ui/src/lib.rs` before
`eframe::run_native`; the device callback and the watchdog are installed in
`gpu_watch::GpuWatch::attach`. The series after a suspend therefore reads
`resume` → `surface ...` and/or `device lost` → `recover: rebuilt` →
`relaunch: ...`.

### Recovery

`crates/ui/src/recovery.rs` is a pure state machine: events are
`FocusLost`, `FocusGained`, `Suspend`, `Resume`, `PresentFailed { seconds }`,
`DeviceLost(reason)` and `Rebuild`; actions are `Nothing`, `Repaint`,
`RecreateSurface`, `RecreateResources` and `ShowOverlay`.

| Event | Condition | Action |
| --- | --- | --- |
| `Suspend` | wall gap − monotonic gap ≥ 60 s | `Nothing` (the gap is recorded) |
| `Resume` | after `Suspend` | `RecreateResources` |
| `FocusGained` | while still marked asleep | `RecreateResources` |
| `FocusGained` | ordinary focus change | `Repaint` |
| `PresentFailed` | focused, no device loss, ≥10 s | `RecreateSurface` |
| `DeviceLost` | any | `ShowOverlay` |
| `Rebuild` | menu, shortcut or overlay button | `RecreateResources` |

`RecreateResources` rebuilds `BoardGpu`, the scene's buffers, the label buffers,
clears the label cache and lays out the egui glyph atlas again, from
`SharedBoard::snapshot()` — never from `&mut SharedBoard`, so recovery does not
move the debug revision. The new `BoardGpu` is queued to the paint callback,
which installs it in `prepare`. It runs once per event: a repeated `Resume`
without a new `Suspend` returns `Nothing`, and the shortcut sets a one-shot
request.

### After the rebuild: wait, restart once, then ask the operator

Nothing after the rebuild can confirm that the compositor received a frame:
eframe ignores the result of `paint_and_update_textures`, and `egui-wgpu` only
calls the surface policy for a non-`Success` acquisition. A resume that leaves
a stale buffer therefore looks exactly like a working frame. A fresh device and
a fresh surface are outside every public eframe 0.36 API, so the honest answer
is a new process.

The first version of this recovery spawned that process immediately after the
gap and produced a second black window: the compositor was not ready in the
first seconds after wake. The shell therefore prepares the target at the
moment the resume is detected and logs `relaunch: waiting for the compositor`,
but spawns only when the frame clock says `SETTLE` (4 s) has passed **and** the
window has received focus and is visible. The wait drives repaints itself, so
it does not depend on the user moving the mouse; a thread sleep would block
the frame that has to observe focus.

`crates/ui/src/relaunch.rs` is the pure table. The shell supplies a
`Situation` and performs the one `Decision`:

| Board | Edits since launch | Path | Decision |
| --- | --- | --- | --- |
| none | — | — | `Rebuild` — an empty window has no work to lose |
| open | none | project or saved file | start again on that path |
| open | any | any | write a recovery copy, start again on it |
| open | any | none | write a recovery copy, start again on it |

The child is started with `ETCHARION_RECOVERED=<unix-seconds>`, the resume it
belongs to. That marker identifies the suspend in a small
`~/.local/state/etcharion/relaunch.count` file, which permits at most two
relaunches per suspend — the parent and the child. The child gets one more
attempt when either:

- it has received no focus in the ten seconds since it started, which is the
  only visible sign of a dead presentation; or
- a second resume happens, with its own ≥60 s gap.

The grandchild is blocked by the count, logs `relaunch: blocked two relaunches
for this suspend`, and only rebuilds. A spawn that fails is not counted and
does not close the window.

Two cases are excluded because a restart would destroy something the operator
cannot get back:

- **no board is open** — the empty window after a bare launch, logged as
  `relaunch: blocked no board is open`;
- **a modal is mid-entry over a dirty board with no save path** — the board has
  no file to reopen and the text being typed is not part of the undo history.
  The rebuild stays, the log says `relaunch: blocked a modal entry has unsaved
  changes`, and the status line says `renderer restarted`.

**View → Restart the renderer** (`Ctrl+Alt+R`; `Ctrl+Shift+R` is already
rotate-anticlockwise) is the operator's escape hatch. It spawns the child and
closes the window immediately, without waiting and without consulting the cap;
the log line is `relaunch: manual`. On a dirty board it still writes the
recovery copy first, so the click cannot lose an edit, and an empty window
restarts on the arguments this process was launched with.

The recovery copy is a normal version 6 archive named
`recovery-<unix-seconds>.etchio` in `~/.local/state/etcharion/`
(`%LOCALAPPDATA%\etcharion\` on Windows), beside the startup log. It is written
synchronously before the child starts, because the write must be complete when
the child opens it; the layout is saved first, so the new window inherits the
same panels. The log line for it goes through `privacy.rs`, so a private job's
folder is replaced by `a private job` exactly as in every other line.

A true device loss cannot be repaired inside eframe 0.36.2. The painter owns
its `RenderState` privately, and `egui_wgpu::winit::Painter` has no method to
replace the device or its surfaces; the `WgpuConfiguration` only offers the
surface policy. The program therefore rebuilds what it owns, draws the
device-lost panel over the stage, and says in the panel and in the log that the
program must be restarted. This is not a workaround hidden in the callback: an
in-process recovery needs an eframe change (or a fork) that exposes device
replacement, and the log is written so that decision has evidence. If the loss
is surface-only, `RecreateSurface` is enough and no restart is needed.

### The overlay and the manual escape hatch

When `DeviceLost` fires, a panel covers the board area (not the panels or
menus) with the reason, the number of rebuilds attempted, a **Rebuild the
renderer** button and the log path. The menus keep working, so a project can
still be saved and written. A lost Vulkan device will also prevent that panel
from reaching the screen; in that case the log is the artifact and the panel is
a best effort, as stated above.

The same rebuild is always available as **View → Rebuild GPU resources** and
`Ctrl+Shift+G`, with strings in both locales. It rebuilds the board pass,
labels and atlas from the current board without restarting.

When even a rebuild is not enough, **View → Restart the renderer** and
`Ctrl+Alt+R` start a new process on the same board and close the window. This
is the action the owner performs by hand today; it bypasses the automatic
relaunch cap, still writes a dirty board to a recovery copy first, and logs
`relaunch: manual`.

### What to look at after the next resume

```bash
grep -E 'gpu \[|watchdog' "$HOME/.local/state/etcharion/startup.log"
```

The first failing line names the surface status or the device loss; the last
`recover: rebuilt` line says whether the recovery ran, and the `relaunch:` line
says whether the process waited, started again or was blocked. `journalctl -k -b |
grep -iE 'nvidia|nvrm|drm'` shows whether the kernel logged a GPU reset at the
same time; `vulkaninfo --summary` after the wake says whether the adapter is
still enumerated.

## Hit testing

Picking never reads the GPU. A bulk-loaded R-tree over object bounding boxes
narrows a click to a few candidates, then an exact test runs on those only:

| Kind | Test |
| --- | --- |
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
| --- | --- |
| 1M objects, 1080p, full fit | 60 FPS on integrated, 120 FPS on the discrete GPU |
| Open a 1M-object board | under 6 s, model and geometry included |
| Interactive pan at 8x zoom | no frame above 33 ms |

Numbers are recorded in [benchmarks.md](benchmarks.md) with the machine and the
date. A budget without a measurement is a wish.
