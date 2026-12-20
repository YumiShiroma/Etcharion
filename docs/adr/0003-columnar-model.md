# 0003. Columnar layer storage

Status: superseded by ADR 0005 (not implemented)
Date: 2026-10-28

## Context

A real board reaches one million primitives. The Python implementation measured
the cost directly:

- native parse of one million primitives: 0.16 s;
- building one million dataclasses: 7.9 s, 98% of load time;
- peak RSS for the object model: 603 MiB;
- materialising the objects back from columns: 9.6 s.

Parsing was never the bottleneck. Object construction was.

## Options

| Option | Load | Memory | Complexity |
| --- | --- | --- | --- |
| `Vec<GraphicObject>` per layer | 7–8 s per million | ~600 MiB | lowest |
| Columnar per layer with an object view | 4.2 s per million | ~224 MiB | medium |
| Arena / index handles | fastest | low | highest; every call site changes |

## Decision

**Columnar storage per layer, with a lazily materialised object view.**

One layer holds flat arrays: kind bytes, coordinate offsets, hole offsets,
widths, D-code ids, net ids, attribute ids and optional source bounds. Read paths
iterate columns. Write paths convert the touched slice only.

Edits use copy-on-write slices: a layer is a column reference plus a sparse map
of replaced and inserted objects, so a move costs the touched objects and undo is
a stack of patches, not a board copy.

## Consequences

- A million-object board loads in about 4 s with roughly a quarter of the memory.
- Every consumer must accept two shapes: columns and objects. The view layer
  hides this, but the abstraction has to be strict or the codebase forks.
- Whole-layer operations (booleans, large transforms) materialise by nature;
  they stay on the object path and are allowed to be slower.
- Debuggability suffers; a `to_objects()` bridge stays available for tests and
  for the parity comparator.
- This is the reason `columnar` is its own crate: a leak of its representation
  into `model` would make the model unusable for the CLI and for tests.
