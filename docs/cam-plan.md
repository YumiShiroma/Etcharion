# CAM development plan

Status: owner-approved plan, 2026-12-28. This is a plan, not a description of
current behaviour; current behaviour lives in the other pages of this folder
and in `CHANGELOG.md`. Every completed step is recorded in `roadmap.md` and
`metrics-log.md` with its tests and measurements.

The goal is to close the fabricator's pre-tooling and shop-floor CAM gap
against CAM350 in stages, without weakening the existing viewer, DFM, panel,
stencil, netlist, project and release pipeline. The comparison is honest about
the boundary: pre-tooling, NPI and EMS preparation after Block I; direct
machine control, thieving and multi-source panels only after Blocks II and III.

## Architectural invariants

These apply to every step below:

1. **One implementation for UI, CLI and recipes.** Every operation is an
   `etcharion-ops` command with an atomic `Commit`, undo/redo, a UI preview
   with a report, a JSON recipe step and `--dry-run`. It is not complete until
   all four exist.
2. **Preserve meaning and metadata.** De-flashing a pad into a region,
   teardrops and shaving must preserve the object's net (`.N`), its
   Pad/Via/SMD/Conductor role and its aperture origin through Gerber X2,
   ODB++, IPC-2581 and `.etchio` round trips. A geometry edit that loses the
   role is a regression even when the copper looks right.
3. **Transient geometry, not a destructive rewrite.** Clearance unions,
   offsets, masks and neighbour searches run on temporary geometry built from
   the model. The editable objects and their undo snapshots stay intact.
4. **Spatial index and budgets first.** New neighbour/clearance operations use
   a shared R-tree or grid in `etcharion-geom`; no O(N²) pass over a 100k+
   object layer. Each step declares a release-mode budget on the synthetic
   bench before it is merged.
5. **Two-level gate.** After a geometry operation the UI runs a fast invariant
   check (no new clearance violation, netlist connectivity unchanged, object
   and aperture accounting); the full DFM + netlist gate runs in the background
   or at the end of a recipe. A failing gate blocks the step, never hides it.
6. **No customer data.** Real boards are verified read-only, outside the
   repository; metrics mention counts, never names or paths. Synthetic fixtures
   are generated in tests.

## Block 0 — Foundation

Complete Block 0 before any geometric modifier.

| Step | Scope and artefacts | Acceptance |
| --- | --- | --- |
| 0.1 Metadata audit | Audit what the readers/writers and project format keep for Pad/Via/SMD/Conductor, `.N`, X2 attributes and ODB++ attributes across de-flash, edit, undo, save and re-import. Fix losses; add round-trip tests. | Synthetic boards of every object role survive `read → edit → save → read` and `Gerber/ODB++/IPC-2581` round trips with attributes, net and role intact. |
| 0.2 Padstack identity (ADR 0021) | Record the cross-layer padstack decision: explicit optional `PadstackId` on copper pad objects linked to mask/paste openings and drills, with a geometry fallback and a report when layers are unlinked. Decide project container version and reader compatibility before editing the model. | ADR accepted; model and project tests for an identified padstack and for an unlinked legacy board; v7 projects still open. |
| 0.3 Geometry index and transient layer view | Shared neighbour/clearance index in `etcharion-geom`, plus a transient per-layer copper view (dark/clear polarity, net groups, holes) used by compensation, shave, teardrop and DFM. No permanent union in `Board`. | Index and transient view unit/property tests on overlapping, clear and nested geometry; 100k-object benchmark documented in `metrics-log.md`. |
| 0.4 Synthetic bench and recipe schema | Generator of BGA fields, pours with thermal reliefs and holes, arcs, clear polarity, rigid-flex stacks and panel bridges; performance budgets; versioned recipe schema with `--dry-run` reporting. | Tests run from the generator, no customer fixtures; recipe schema accepts old recipes and rejects unknown future versions with a clear error. |

## Block I — Pre-tooling copper edits

### 1.1 Terminology, UI and CLI

Separate the two processes that the current Film compensation window combines:

- **Etch compensation / Etch growth** — copper-only growth/shrink from
  `(copper + outer plating) / EF`, with the three-geometry rule below.
- **Film compensation / Film scale** — linear X/Y ppm scale of every layer
  against the chosen datum.

UI labels become **Etch & Film Compensation** / «Компенсация травления и
плёнки». `film` stays for compatibility; `compensate` and `etch` are aliases
with explicit help text. `docs/film.md`, the help guide, localizations and
tests follow.

Acceptance: existing `film` commands and projects behave identically;
`compensate` and `etch` select the same operation; localized tests cover both
section titles and the warning text.

### 1.2 Clearance-aware etch growth

Three geometries must be named in the API and the report:

- **nominal** — the desired final copper after etch undercut returns the edge;
- **phototool** — nominal grown by `u_local` per side;
- **final** — after undercut, equal to nominal when compensation is exact.

The limiting condition is on the phototool:
`initial_gap - 2 * u_local >= min_phototool_gap_nm` for copper of different
nets. Connected copper of one net is unioned in the transient view so a track
meeting its pad or pour grows without a neck; separate segments of the same
net are not silently merged — they are a warning or an explicit option. Without
a trusted netlist (no file nets and no IPC-D-356), the fallback is conservative:
every separate object is treated as another net and the report says the limit
is conservative. Thermal, donut, macro and unsupported shapes are either
offset exactly or left as drawn and listed in the report; never silently
approximated.

API: `ops::film` growth mode `ClearanceAware { min_phototool_gap_nm }`, using
`etcharion-geom` offsets and the transient layer view. Recipe step:
`compensate` (with the same `--film-*` style parameters). UI: a mode selector
and a per-layer report of applied `u`, limited objects and unsupported shapes.

Acceptance: synthetic two-track gap tests at the limit, track-to-own-pad,
same-net separate islands, thermal pour, clear polarity, a kernel refusal; DFM
before/after has no new critical findings and netlist compare is unchanged.

### 1.3 Teardrops

Detect track/arc ends entering flash pads, support non-central entries and
non-circular pads, and generate a fillet polygon/region with `max_length`,
`min_width` and a shape factor. `respect_min_gap` skips a teardrop whose
clearance to another net is below the limit. Teardrops inherit `.N` and a
teardrop/conductor role, are not created at NPTH, slots or the board edge,
and are one undo step.

API: `ops::teardrop::{plan, apply}`; recipe `teardrop` with dry-run; UI preview
with skipped-conflict list. Tests cover straight and arc entries, off-centre
entry, rectangular/rounded/obround pads, tight BGA neighbours, metadata
round-trip and a synthetic board visual snapshot.

### 1.4 Pad shaving

Find pad–trace and pad–pad gaps below the limit and shave only the affected
pad instances. A shared aperture is never resized globally: the instance is
de-flashed to a region or given a new aperture while its origin/role is kept.
Annular ring is checked against the real drill and never goes below
`min_annular_ring_nm`. Until ADR 0021 identifies linked layers, copper-only
shaving is allowed and the report explicitly states that mask, paste and drill
were not changed; an unlinked padstack is a warning with coordinates.

API: `ops::shave::{find, apply}`; recipe `shave`; UI preview; tests for shared
apertures, non-central drills, annular ring limits, role/net preservation and
a cross-layer linked-padstack case once Block 0.2 exists.

### 1.5 Slivers and acid traps

Three separate DFM classes: copper sliver (thin copper), resist sliver (narrow
gap) and acid trap (acute internal copper corner). Each has its own geometry
definition, minimum pocket depth/area filter and arc-sampling tolerance so
polygonised circles do not trigger false findings. Start with a detector rule
that reports layer, position, bbox and measurement; an opt-in repair pass is a
separate recipe step with confirmation, undo/redo and netlist compare.

Acceptance: synthetic sliver, acute angle, arc arc-tessellation and clean-board
cases; deterministic JSON report; no automatic repair without an explicit
flag or UI confirmation.

### 1.6 Pipeline and two-level gate

Canonical recipe order:

1. `shave` — open clearance in nominal geometry; targets must account for the
   phototool gap after `etch` growth (`min_phototool_gap + 2u` or an approved
   budget);
2. `teardrop` — nominal copper shape, grown together with copper;
3. `compensate` — clearance-aware etch growth once;
4. film scale — once, last, every layer including drill;
5. fast invariant check after each step, full DFM + netlist gate at the end.

Every step is a recipe operation with `--dry-run`; the report records inputs,
outputs, skipped objects and gate verdicts. `netlist-compare` is a first-class
recipe gate, not only a CLI report.

## Block II — Shop-floor NC and electrical test

### 2.1 Drill optimizer

Within each tool sort hits by nearest neighbour plus 2-opt; preserve the exact
set of holes, diameters, slots and tool assignments. Export the same Excellon
format with changed ordering; report before/after travel in millimetres and the
estimated time. Tests compare the hole multiset and tool table, parse the
output back and assert a shorter path on a grid fixture.

### 2.2 NC routing module

Add `etcharion-nc` only with the architecture-table updates in
`xtask/src/main.rs`, `AGENTS.md` and `docs/architecture.md`. Its output is a
trajectory/program, not a mutated `Board`. Scope:

- offset board outline/pockets/panels by the cutter radius inward/outward;
- order internal windows, bridges and the outer contour; support tabs so the
  panel stays held until the planned cut;
- lead-in/lead-out, plunge/lift, arcs G02/G03, units and coordinate format;
- Generic G-code and Excellon routing first; HPGL and Sieb & Meyer only when
  real machine samples are available.

Acceptance: a trajectory simulator verifies every contour/window/bridge is
covered, no path enters copper/keepout or self-intersects, the tab order holds
the panel, and path length/time drops on a benchmark panel.

### 2.3 Copper thieving, test access and coupons

- **Copper thieving**: grid/dots in free areas with clearance subtraction from
  live copper, outline, holes, keepouts and declared impedance/antenna areas;
  separate removable layer/objects; not part of netlist connectivity; DFM
  check for spacing and coverage report. Existing panel vent holes are not
  thieving.
- **Test access and output**: probe availability from mask openings, keepout,
  both sides and component data when present; neutral report plus IPC-D-356A
  and CSV; vendor Flying Probe/adapter programs only after real samples.
- **Test coupons**: IPC-2221/IPC-TM-650-style impedance and microsection
  coupons generated on panel fields from stackup parameters, with DFM and
  release-package inclusion.

## Block III — Panel model and HDI/rigid-flex

### 3.1 Combo panelization

After an accepted ADR, extend the panel model from one source board to
`PanelSource` + `PanelInstance` with transforms, namespaced net/reference
handling, per-source DFM/netlist plus a panel gate, project storage and release
export. Do not start from UI; start from model and round-trip tests.

### 3.2 HDI and rigid-flex

Extend the existing Coverlay/Stiffener/FlexArea/RigidArea types and profile
fields with rules that cite their source (IPC or a fabricator template):
coverlay openings/clearance, stiffener-to-edge/copper, bend area limits and
blind/buried microvia stack checks. In a 2D model bend radius is a geometric
rule over the FlexArea width, not a 3D structural simulation.

## Completion checklist per step

A step is done only when:

- its model/ops API exists and is documented;
- the UI has a preview, report and undo/redo;
- the CLI and JSON recipe expose it and `--dry-run` works;
- synthetic unit/property tests, format round trips and DFM + netlist gate
  tests pass;
- its release-mode performance budget is recorded in `docs/metrics-log.md`;
- `cargo xtask check` and the relevant release tests pass;
- `docs/roadmap.md` gets a done row and no customer data entered the tree.
