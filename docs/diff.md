# Revision diff

`etcharion diff <before> <after> [--json]` compares two revisions of a board.
Both sides can be a Gerber directory, an ODB++ job, an IPC-2581 document or an
`.etchio` archive, in any combination.

## What is compared

| Part | Identity | Reported |
| --- | --- | --- |
| Layers | by name | added, removed, object counts, retyped, bounds |
| Geometry | full object (kind, aperture, width, polarity, points, holes) | multiset added and removed per layer, aperture changes |
| Components | reference designator | added, removed, changed with the list of fields |
| Pins | `reference.pin` | net gained, lost or renamed |
| Connectivity | counts only | nets and connected objects before and after |

The geometry comparison is a multiset: a moved pad is one removal and one
addition, because the model has no stable object ids. Pretending otherwise would
need ids that survive editing, saving and re-importing, which is a model change.

Geometric nets carry no names — they are connected copper, numbered by size and
position — so their identity across revisions is not defined. What can be
compared is the component pin side (the net a pin names) and the size of the
extracted connectivity.

## Text output

```text
$ etcharion diff a.etchio b.etchio
openair-max -> openair-max
layers: +0 -0 ~1
objects: +1 -1
apertures: +0 -0 ~0
components: +0 -0 ~0
nets: 78 -> 78 (3186 -> 3188 connected)
  One-Air-Max-F_Cu.gtl                850 ->    850  +1, -1, bounds
```

Component and pin lines appear only when there is something to say:

```text
components: +1 -0 ~1
  R12: value, position
  + R13.1: — -> GND
  ~ R12.2: GND -> VCC
```

## JSON

The JSON report is the serialised `BoardDiff`: `summary`, `layers`, `components`
and `nets`. Field names are stable; renaming one is a contract change, like any
other public key.

## Not compared

- Design-rule reports: two revisions can be compared by running `dfm` on each.
- Net names for geometric connectivity, for the reason above.
- Anything about a component that the model does not store: the field list is
  exactly `value`, `footprint`, `side`, `position`, `rotation`, `pins`.
