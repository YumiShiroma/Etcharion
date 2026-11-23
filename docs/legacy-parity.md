# Frozen parity corpus (legacy)

> **Status: frozen golden files.** The corpus under `tests/legacy/` records what
> this build wrote on a given day. It detects an accidental byte change; it does
> not prove that the output is correct. Correctness comes from `standards/` and
> the external KiCad DRC; ADR 0013 explains the decision.

## What the corpus is

`tests/legacy/<fixture>/` holds an input and the output this build produced for
it. The files are committed, so the check runs without Python, without a second
checkout and without network access.

```text
tests/legacy/
  <fixture-name>/
    input/            Gerber, Excellon, ODB++, IPC-2581 or .etcharion sources
    export/           Gerber and Excellon written by this build
    report/info.json  the facts of `info` that must not drift
    report/dfm.json   the outcome of `dfm` per rule
    report/panel.json the handling rules of the default array, per rule
    report/panel-no-rails.json  the same array asked for no rails
    report/diff-self.json       the board against itself, so no layer moved
    report/diff-<fixture>.json  the board against another fixture's input
```

The fixtures are synthetic and redistributable. A failure means "the bytes
changed", not "the bytes are wrong": an intentional change and an accidental
change look the same until a person reads the diff.

Current coverage:

| Fixture | Input | Export files compared | Info report | Result |
|---|---|---:|---|---|
| `simple` | one Gerber layer with every standard aperture and a region, plus a two-tool Excellon | 2 | matches | identical |
| `x2` | X2 file and object attributes | 1 | matches | identical |
| `arc-region` | a region whose contour has one `G03` edge and a trace drawn as an arc | 1 | — | identical |

`arc-region` exists to lock the one thing a region used to lose on the way out —
an edge drawn as an arc. Its golden is this build's own export, short enough to
read when it changes.

Both report fixtures carry a `dfm.json`: `outline.missing` on both and
`board.size` on `x2`. Both also carry two panel reports. The default array is
clean on both — nothing to report — and the second case asks for no rails, where
`panel.edge_clearance` and `panel.rail_clearance` fire. A corpus that only agreed
on an empty report would not notice a rule that never fires, which is why the
second case exists.

## What the reports compare

The committed report files are projections, not full JSON dumps. The check
compares exactly the facts in them, with a tolerance of 0.001 mm on numbers.

The `info` projection keeps `title`, `layer_count`, `object_count`,
`drill_count`, `bbox_mm` and the multiset of per-layer object counts. Names,
source paths, layer classification and field order are not compared.

The `dfm` projection keeps one row per rule: `rule`, `severity`, `rows`,
`worst_mm` (the smallest measurement, or null when the rule measures nothing)
and `limit_mm`. A measurement the golden file records as null is not compared,
because "not recorded" is not an outcome difference.

The revision projection keeps the layers that appear or disappear and how many
objects they carried. Layer names stay out: a label is not a fact about the
copper. Drill layers stay out as well, and a layer present on both sides but
changed is described too differently by the two report shapes to compare. A
self-diff guards the empty case.

The panel projection compares the rule, its severity, how many places it found
and the limit it broke, deliberately not the measured distance. Those four facts
are the ones a shop acts on.

## Running

```bash
cargo build -p etcharion-app
cargo xtask legacy
```

The task exports every fixture into a temporary directory and compares each file
with `export/`. A file that draws a circular interpolation is compared by
**shape** through `etcharion-app compare-artwork`, because this build writes an
arc as `G02`/`G03` while an older golden spells the same arc as chords (ADR
0011). Every other file is compared byte for byte. The run reports the first
differing byte, not just the file name, because a one-byte shift is usually an
attribute or a coordinate format, not garbage.

## Changing the corpus on purpose

The corpus is a golden file, and a golden file is updated only when the new
output is the one you meant:

1. Run `cargo xtask legacy`.
2. Look at the diff. The task names the file and the first differing byte; open
   both files and read what actually changed.
3. Convince yourself it is what you meant — not a rounded corner, a lost
   attribute or a shifted coordinate that happened to pass review.
4. Update the expectations in the same commit as the behaviour change.
5. Say so in the commit body: which output changed and why the new bytes are
   right.

A corpus file changed without a corresponding behaviour change is a rejected
commit. A behaviour change that updates the corpus without explaining the new
bytes is also a rejected commit.

## Where independence comes from

The frozen corpus cannot certify itself: the code under test wrote the
expectation. Independence comes from two places instead:

- `standards/` holds every numeric limit with an identifier, a unit and a
  source, and `cargo xtask standards` checks the profiles against it;
- `cargo xtask conformance --external` runs `kicad-cli pcb drc` on the same case
  board, so a second implementation checks the geometry.

Neither of those proves the byte layout. The corpus proves only that the bytes
did not move by accident.

## CI

- `legacy` runs on every pull request and every push to `master`, after building
  the app.
- A corpus change is reviewed together with the code that explains it.
- `conformance --external` runs on pull requests and on the weekly schedule.

## What the corpus does not cover

The GUI. The interface is designed in Rust, so screenshots and widget behaviour
have no golden file. UI acceptance is `egui_kittest` scenarios plus a screenshot
review. The scenarios live with the widgets they drive (`ui/src/widgets.rs`,
`ui/src/shortcuts.rs`) because the shell needs a wgpu device to exist. They click
real buttons through AccessKit: mode chips, the CAM ribbon, the tool row and its
disabled states. Screenshot regression is still manual.
