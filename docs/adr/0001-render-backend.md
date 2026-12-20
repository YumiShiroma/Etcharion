# 0001. Render backend: egui on wgpu with a single surface

Status: accepted
Date: 2026-10-28

## Context

The Python implementation drew the board with `QGraphicsView` and could not use
the discrete GPU. Three attempts were made:

1. **CPU / QPainter.** Correct, but the scene builds slowly and the frame cost
   grows with object count.
2. **`moderngl` inside `QOpenGLWidget`.** The widget stayed black: `moderngl`
   creates a private context, only detects GLX on Linux, and Qt on niri uses EGL.
3. **Qt Quick / QSG backdrop.** The probe presented correctly (41 FPS on the
   Intel iGPU, 76 FPS on the 940M at one million objects), but the application
   path stalled at 28–33 FPS because a translucent `QQuickWidget` was composited
   under a repainting `QGraphicsView`. Removing the CPU paint pass broke the
   scrollbar bookkeeping.

The root cause in all three is the same: **Qt owns context creation, so the
application cannot choose the GPU.** `DRI_PRIME=1` on native Qt EGL falls back to
`llvmpipe`; the NVIDIA device is only reachable through XWayland GLX, which is
the path we are trying to leave.

The machine exposes both devices to a single Vulkan loader:

```text
GPU0  Intel HD Graphics 520   INTEGRATED_GPU
GPU1  NVIDIA GeForce 940M     DISCRETE_GPU
```

## Options

| Option | Cost | Risk |
| --- | --- | --- |
| egui + `wgpu`, custom board pass in the same surface | immediate-mode UI means manual layout for complex tables and dialogs | egui's accessibility story is weaker than a native toolkit |
| iced + `wgpu` | retained widget tree, better for forms | younger ecosystem for CAD viewports, fewer integration points for a custom pass |
| Slint + custom viewport | strong declarative forms | two rendering worlds to keep in sync |
| GTK4 + GSK | native look, system integration | no explicit adapter selection, weak for a million instanced primitives |
| Qt via `cxx-qt` | reuse Qt skills | keeps the context-creation problem and a large foreign dependency |

## Decision

**egui 0.36 on eframe, with the board drawn by a custom `wgpu` pass through
`frame.wgpu_render_state()`, in one surface.**

Adapter selection is explicit: `wgpu` enumerates physical devices and the
application requests `DeviceType::DiscreteGpu`, falling back to integrated and
then to software. This is the capability Qt could not provide.

## Consequences

- The discrete GPU is selectable by the application, on Wayland, without GLX or
  XWayland.
- The board and the interface share one command encoder; no compositing penalty.
- The UI is rebuilt from scratch rather than translated, which is what was wanted
  anyway.
- Complex tables and modal dialogs cost more code than in a retained toolkit;
  `egui_extras` covers the tables.
- Accessibility is limited to what `accesskit` provides. Accepted for 0.0.x.
- Revisiting this means replacing the `ui` crate and keeping `render` as it is,
  because the renderer does not know about egui.
