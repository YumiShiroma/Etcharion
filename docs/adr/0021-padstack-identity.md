# 0021. Explicit padstack identity

Status: accepted
Date: 2026-12-28

## Context

A copper pad is currently an independent object on its copper layer. Its
solder-mask opening, paste opening and drill hole are separate objects on
other layers, with no stable link between them. That is enough for viewing,
DFM checks and independent layer editing, but the CAM plan needs edits that
change one placed pad while keeping its mask, paste and drill coherent:
pad shaving, cross-layer teardrops, and clearance-aware compensation around a
track-to-pad junction. Guessing the relationship from coordinates at operation
time is ambiguous when pads are close or when several pads share a centre
across layers.

The model also has to keep the role (Pad, Via, SMD, Conductor) and the net
attribute through a de-flash into a region and through Gerber X2, ODB++, IPC-2581
and the `.etchio` archive. The owner approved an explicit identity rather than
a permanent coordinate-matching heuristic.

## Decision

Give the canonical model an optional, explicit padstack identity:

- `PadstackId` is a stable identifier carried by the placed objects that form
  one padstack: the copper pad, its mask opening(s), paste opening(s) and drill
  hit/slot. Objects without an identity keep `None`; nothing is invented for
  legacy boards.
- The board carries a padstack table mapping each identifier to its role
  (through-hole/`SMD`/via/other), its net if known, and its member objects.
  Membership is updated by edits and undo/redo like any other model data.
- Readers populate the identity only from data they can prove: ODB++ pad/via
  records and component pin geometry, IPC-2581 pin/pad structures, and Gerber
  X2 attributes where they state the pad role. A geometric fallback may group
  objects for an operation, but it reports them as unlinked and never
  persists invented ids.
- A geometry operation that must de-flash one pad into a region preserves the
  `PadstackId` and the net/role attributes; the table records the replacement
  object.
- The project manifest persists the padstack table and object ids. Reading a
  v7 project without the table yields empty padstack identities; writing the
  new data uses the next project container version when the implementation
  lands, and old files remain readable.

## Consequences

Cross-layer pad edits become explicit and testable, and a missing link is
reported instead of silently guessing. Agents and format adapters gain one
more preserving invariant to test. The cost is a model table, edit/undo
bookkeeping and a project-format version bump when the first implementation
ships; until then, operations that need linked layers stay copper-only with an
explicit warning.

## Files

- `crates/model` — `PadstackId`, padstack table, serialization hooks.
- `crates/project` — manifest member for the table and version handling.
- `crates/odbpp`, `crates/ipc2581`, `crates/gerber` — importing proven links
  and preserving roles/attributes on write.
- `crates/ops` — preserving ids through edits, de-flash, undo and redo.
