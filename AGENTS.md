# Etcharion — project instructions

Etcharion is an open CAM/DFM workstation for printed-circuit-board
manufacturing preparation. Linux, native Vulkan, Rust. The canonical model is
integer nanometres. This file is law for any agent or person working in the
repository. If a rule here conflicts with convenience, the rule wins.

## Summary

- Run `cargo xtask check` before every commit. It covers the architecture, code
  shape, standards, conformance cases and matrix, documentation links, egui
  versions, i18n, `fmt`, `clippy` and the test suite; `cargo machete` and
  `cargo deny` run too when they are installed.
- Use Conventional Commits and sign every commit with `git commit -s`. The
  history is linear and trunk-based; `master` stays green.
- Stage explicit paths only: never `git add -A` or `git add .`. After a commit,
  read `git show --stat`; a foreign file in the commit is a mistake.
- One logical change per commit: behaviour without refactoring, or refactoring
  without behaviour. A mixed commit is not reviewed.
- The workspace version is `0.1.2-2812` for this release, and `publish = false`
  stays. Future release versions, tags and release packages are the owner's
  explicit decision, not a step the backlog can trigger.
- Never commit real customer board data or `fixtures-private/`. Large fixtures
  come from `ETCHARION_FIXTURES`, not from the repository.
- Every interface string is a Fluent key in `crates/i18n/locales/en` and
  `crates/i18n/locales/ru`; `i18n-check` fails when the key sets differ.
- Answer the owner in Russian, briefly: code or action first, explanation only
  when needed. Do not restate the task.

## Commands

```bash
cargo xtask check          # everything below in one command — required before every commit
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask check-arch     # dependency graph
cargo xtask check-style    # function and file size, nesting
cargo xtask i18n-check     # key sets in the locales
cargo xtask check-links    # relative links in the documentation
cargo xtask standards      # requirements with quotations and their link to profiles
cargo xtask conformance --check   # cases and legal cleanliness of the tree
cargo xtask conformance --local   # cases against the built application
cargo xtask conformance --external # KiCad DRC on the same board
cargo xtask legacy         # comparison with the frozen corpus
cargo xtask install-hooks  # once after cloning: pre-commit + DCO
```

`cargo xtask check` runs the static gates of the `lint` job and the tests of the
`test` job, as well as `standards`, the `conformance` cases and matrix
freshness. It takes two minutes; a full review every ten commits costs more.

`cargo xtask install-hooks` installs `.git/hooks/pre-commit` with the same
`cargo xtask check` and a `commit-msg` hook that requires `Signed-off-by`. Hooks
are not committed: they belong to the clone.

`cargo xtask legacy` compares the output with the committed corpus
`tests/legacy/` and needs neither Python nor a second checkout.
`cargo xtask conformance --external` requires `kicad-cli` and is not part of the
local gate: the fast `check` must not depend on somebody else's tool.
`cargo xtask bench` runs the criterion suite; `--quick` only builds it. A weekly
CI job runs it and stores the report as an artefact. The numbers go into
`docs/benchmarks.md` by the owner: CI does not compare them with a budget and
does not commit them.

## Architecture rules

### The dependency graph is law

Permissions run one way only:

```text
model <- geom <- ops
model <- {gerber, excellon, odbpp, ipc2581, dxf}
model <- {dfm, netlist, diff}
{model, geom, gerber, excellon, ops, dfm, netlist} <- project <- ui <- app
model <- render <- ui
ui <- update
```

`model` depends on nothing but `std`, `serde`, `serde_json` and `thiserror`.
`ui` knows nothing about parsers. This is checked by `cargo xtask check-arch`:
it walks `cargo metadata` and fails on a forbidden edge.

Allowed edges are a **ceiling, not a target**. A new edge is permissible only
when there is no way around it, and then it first appears in the table below,
in `docs/architecture.md` and in `xtask/src/main.rs`.

| Crate | May depend on |
| --- | --- |
| `etcharion-model` | — |
| `etcharion-geom` | model |
| `etcharion-gerber` | model, geom |
| `etcharion-excellon` | model, geom |
| `etcharion-odbpp` | model, geom |
| `etcharion-ipc2581` | model, geom |
| `etcharion-ops` | model, geom |
| `etcharion-dfm` | model, netlist |
| `etcharion-netlist` | model |
| `etcharion-diff` | model |
| `etcharion-dxf` | model |
| `etcharion-project` | model, geom, gerber, excellon, ops, dfm, netlist |
| `etcharion-render` | model |
| `etcharion-i18n` | — |
| `etcharion-update` | — |
| `etcharion-ui` | model, ops, dfm, netlist, project, render, i18n, update |
| `etcharion-app` | all product crates |
| `xtask` | — (a developer tool, not a product crate) |

External dependency limits:

- `model` — only `serde`, `serde_json` and `thiserror`. `serde_json` is allowed
  as `serde`'s data model: library elements keep their payload in JSON,
  otherwise foreign elements would not survive a save.
- `egui`/`eframe` — only in `ui`.
- `wgpu`/`winit` — only in `render`.
- `clap` is not used: arguments are parsed in `app/src/cli`.
- Parsers (`gerber`, `excellon`, `odbpp`, `ipc2581`, `dxf`) know nothing about `ops`.

### Units as types, not comments

`struct Nm(i64)`, `struct Deg(f64)`, `struct Mm(f64)`. A bare `i64` in public
signatures is forbidden. `Mm` lives only at the UI and render boundary. In
Python this was discipline; in Rust it is a compile error — do not miss it.

### Invariants live in constructors

`BBox::new` rejects `max < min`. `Region` requires at least three points and a
correct ring orientation. `Aperture` is validated on creation. No
"correct-by-convention" structs that can be assembled wrongly.

### Undo is an invariant

Every editing command is reversible: `apply` returns a patch, `undo` returns the
board to its state before the command. A new command without a reverse action
is not merged. The test is apply, undo, compare the object: not "looks
similar", but equal coordinates and apertures.

### Determinism is a contract, not a side effect

Rounding to nanometres, removing collinear vertices, starting a ring at the
lexicographically smallest point, holes clockwise, sorting by bbox. This is
written in `docs/geometry.md` and covered by tests on concrete inputs, not by
"whatever came out". Properties (`proptest`) check parser round-trips and the
determinism of Boolean operations; the remaining invariants are held by
examples with boundary numbers.

### Errors

`thiserror` in libraries, `anyhow` only in `app` and `cli`.
`unwrap`/`expect`/`panic!` are forbidden in libraries: `clippy::unwrap_used`,
`clippy::expect_used` and `clippy::panic` sit in `deny` at workspace level. In
tests they are allowed through `#![cfg_attr(test, allow(...))]` at the crate
root. Parsers must return `Result` on any garbage.

### CLI as a contract

- Exit code `0` is success, `1` is failure. Data on stdout, diagnostics on
  stderr.
- `--json` prints stable field names: renaming one is a contract change, like a
  public API.
- Headless commands ask no questions and open no window.
- `schema <kind>` lists what the command promises; a new JSON key is added there
  in the same commit.

### Threads

The UI thread never blocks. A board snapshot (`Arc<Board>`) goes to worker
threads, results come back through `crossbeam-channel`. `rayon` only inside pure
functions, without shared state.

### Panics

`panic = "unwind"` in release, and that is no accident: release is built with
unwinding, so a panic in a worker is caught at the boundary
(`panic_guard::guard`), turned into a report string and does not take the
unsaved board with it. The Gerber/ODB++/IPC-2581 parsers and the archive writer
work on untrusted input, and `abort` would make those boundaries dead code;
`cargo xtask check-panics` checks that the profile agrees with this rule, and
the gate treats `catch_unwind` without unwinding as an error.

### unsafe

`#![forbid(unsafe_code)]` in every crate. If it is ever needed (dlopen Vulkan,
mmap), a separate small crate with an explicit permission and a comment
explaining the invariant.

### Public API

`pub(crate)` by default. Everything `pub` is a semver commitment. `publish =
false` stays in every crate until the owner decides to publish crates.

### Size and shape of code

A long function is where a bug hides and a piece that cannot be reviewed in
parts. The limits are checked by `cargo xtask check-style`, not by eye:

| What | Limit | How it is counted |
| --- | ---: | --- |
| Function body | 120 lines | from `fn` to the closing brace |
| File | 1,000 lines | all lines |
| Nesting in a function | 7 | maximum `{}` depth |

`xtask/style-baseline.txt` is the list of current offenders with their size.
The rules:

- **new code does not enter the baseline.** If it does not fit, split the
  function; do not append a number to the baseline;
- a baseline entry only moves down. Fix it and lower the number immediately,
  otherwise `check-style` fails on the stale entry;
- `check-style --update` is for a deliberate change; its diff is visible in the
  commit and reviewed as code.

The target function size is 60–80 lines. 120 is a limit, not the norm.

Forbidden, because this is where "long chains" come from:

- a series of five or more same-shaped `if`s on one predicate instead of a
  table, an array or a `match`;
- a function that both decides and draws: data first, drawing second
  (`mode_chips` in `ui/src/widgets.rs` is the model for that split);
- an `impl` of hundreds of lines without splitting by subject: panels, windows,
  chrome and canvas live in different modules;
- manually repeating one check in ten commands instead of one shared function.

## Version control

**Trunk-based.** `master` is always green, branches are short, history is linear
without merge commits. No long-lived `dev`.

- Branches: `feat/0.0.2-lod`, `fix/gerber-macro-rotation`, `perf/render-lod`.
- Commits: Conventional Commits. Scope is the crate name: `feat(gerber):`,
  `perf(render):`, `docs(roadmap):`. The body explains why, not what.
- Stage explicit paths; never `git add -A`. After a commit, `git show --stat`
  must show only the files of that change.
- Tags: annotated `v0.1.2-2812`. The version in `Cargo.toml` comes through
  `version.workspace = true`, one for the whole workspace.
- The version in About comes from the same place: while the workspace version is
  `0.0.1`, the window prints the development stage — the last row of
  `docs/metrics-log.md`; once the workspace version is above `0.0.1` (now
  `0.1.2-2812`), it prints that. Raising the version, tagging and building a
  release package happen only on the owner's command.
- `master` is protected from 0.0.1: CI is mandatory, direct pushes are
  forbidden, `Signed-off-by` is required.
- `release/0.0.5` exists only when a hotfix after a tag is needed.

### 0.1.0

`0.1.0-2312` was the first release, declared by the project owner on 2026-12-22;
`0.1.1-2312` was the maintenance release on 2026-12-23; `0.1.1-2512` was the
bug-fix release on 2026-12-25; `0.1.2-2712` was the feature release on
2026-12-27 (the isolated update-check helper); and `0.1.2-2812` is the bug-fix
release on 2026-12-28 (KiCad ODB++/Gerber accuracy and load performance). A
bug-fix release keeps the current patch version and changes the trailing
day-month build number (`0.1.1-2512` on 25 December, `0.1.1-2412` on 24 December);
a new feature release uses the next patch version with the same date suffix
(`0.1.2-DDMM`).
Future release numbers, tags and
release packages need the owner's explicit command; remove `publish = false`
only when the owner asks. Work proceeds in `0.x` stages; everything needed for
readiness is done and recorded beforehand, but the version announcement waits
for the command. A closed backlog is not a command by itself.

## Data

`fixtures-private/` is in `.gitignore`, as it was in Python. Real boards never
enter the repository. Large test sets come through the `ETCHARION_FIXTURES`
environment variable, not through LFS.

## Standards conformance

The source of truth is not somebody else's engine but three layers, recorded in
ADR 0007:

- **format** — the free Ucamco specifications and their test sets;
- **technology** — requirements in `standards/` with an identifier, a limit and
  a source reference; the standard's text is not stored or reprinted;
- **geometry** — mathematics checked by properties and an independent KiCad DRC.

Rules that are checked, not assumed:

- every numeric limit in a profile has a requirement, and its value matches the
  profile (`cargo xtask standards`);
- a requirement has a case, and a case has a requirement (`conformance
  --check`);
- `own` in the matrix is marked ⚠ and is not called a standard;
- foreign specifications and test sets are downloaded by URL and hash into
  `target/`, but are not committed (`conformance --check` fails on `.pdf`/`.zip`
  in `standards/` and `conformance/`; `check-public` fails on any archive
  outside the allowlist).

The `docs/conformance.md` matrix is generated and checked by the gate: a
mismatch between the data and the table is a build error, not a reason to update
the table by hand.

The Python project was once the reference, but its heuristics stopped being the
contract (ADR 0007). The byte corpus `tests/legacy/` is frozen: it detects an
accidental output change, it does not prove conformance. The procedure for a
deliberate change is in `docs/legacy-parity.md`.

## Tests

A test is part of the change, not a "later" task. A commit that changes
behaviour and does not change tests must explain in its body why a test is
impossible.

### Core

| Crate | What must be covered |
| --- | --- |
| `model`, `geom` | constructor invariants, determinism, boundaries: empty, one point, overflow |
| `gerber`, `excellon`, `odbpp`, `ipc2581` | every supported element of the format; garbage returns `Err`, not a panic |
| `ops` | every editing command and its undo: undo returns the original state |
| `dfm` | for every rule, a hit and silence on clean geometry |
| `netlist`, `diff`, `project` | round-trip: save → read → compare |
| `app` | a command that writes a file is checked by the `legacy` corpus; DFM behaviour by a case in `conformance/` |

A test name is a statement (`grid_snap_uses_the_board_origin`), not a function
name (`test_snap_2`).

A test's temporary directory is `tempfile::TempDir`, not
`std::env::temp_dir().join("etcharion-…")`: `TempDir` removes it even on a
panic. A test leaves no files in `/tmp`; after a run that left 1,946
`etcharion-*` directories, this rule is checked by eye in review and by
`ls -d /tmp/etcharion*` at the end of a run.

### Interface

- Every interactive element lives in `ui/src/widgets.rs` or a neighbouring
  module as a "data → choice" function. `Shell` only applies the choice. This is
  the condition for testability: `Shell::new` requires a `wgpu::RenderState` and
  reads the user layout, so `Shell` is not dragged into tests. Snapshots are
  taken only from pure widgets and only under the `snapshots` feature.
- Every widget gets an `egui_kittest` scenario: a click and its result, the
  disabled state, a narrow and a wide toolbar.
- Hotkeys are a table in `shortcuts.rs`; a test for every combination and for
  suppression while typing text.
- A panel must have a content test — rows, numbers, format — not only a test
  that it draws.
- Screenshot regression: two references (mode chips, a DFM finding row) under
  the `snapshots` feature; a separate CI job installs lavapipe and runs them. A
  snapshot complements a scenario test, it does not replace it: behaviour is
  checked by an AccessKit query, the picture only by appearance.

## Documentation

```text
docs/
├── architecture.md      crate graph and boundary rules
├── geometry.md          units, invariants, determinism
├── render.md            pipelines, buffers, LOD, adapter choice
├── formats/             gerber.md, excellon.md, odbpp.md, ipc2581.md, project.md
├── automation.md, dfm.md, diff.md, panelization.md, roadmap.md
├── benchmarks.md        dated measurements with the environment
├── conformance.md       generated requirements matrix
├── help-guide.md        first-run guide for the Help window
├── icons.md             icon archive format
├── legacy-parity.md     how the corpus works and how to update it
├── metrics-log.md       stage journal: command, environment, result
├── security-queue.md    untrusted input and robustness checks
├── windows.md           build, installer and the Windows run log
├── libraries.md, shell.md, stackup.md
└── adr/                 0001-render-backend.md, 0002-boolean-kernel.md, ...
```

- An ADR for every irreversible decision. Format: context, options, decision,
  consequences. ADRs are not edited — only marked "superseded by NNNN".
- A README in every crate: purpose, allowed dependencies, invariants, what is
  tested.
- `#![warn(missing_docs)]` on `model` and `geom`; `//!` in every module explains
  the purpose and invariants.
- `docs/roadmap.md` is updated in the same commit as the behaviour.
- Relative links in `docs/` and the root `.md` files are checked by
  `cargo xtask check-links`; a broken link is a build error, not a "fix later".
- Every measurement is appended to `docs/metrics-log.md`: command, build
  profile, fixture, result. Summary tables go to `docs/benchmarks.md`.
- `CHANGELOG.md` is generated by `git-cliff` from commits, by stage.

## Quality and process

**Definition of Done is per commit, not per release:**

1. `cargo xtask check` is green: architecture, code size, i18n, fmt, clippy,
   tests.
2. New behaviour is covered by a test according to the tables in "Tests".
3. `docs/roadmap.md` and `docs/metrics-log.md` are updated in the same commit.
4. The commit does one thing: either refactoring without behaviour change, or
   behaviour without refactoring. A mixed commit is reviewed as a whole and
   therefore is not reviewed.
5. The diff is read in one pass. More than 400 lines in one file is a signal to
   split the change or extract a module, not "we will sort it out later".

**CI:** lint+test on every push and PR; conformance (standards, cases, hash
download, matrix freshness) on every push and PR; `conformance --external`
(KiCad DRC) on PRs and in the weekly job; legacy (frozen corpus) on every push
and PR; `ui-snapshots` on every push and PR; `cargo xwin check` for
`x86_64-pc-windows-msvc` on every PR; hygiene (`check-public` and a ban on
private paths in the change) on every push and PR; bench weekly (`schedule`) and
it only uploads the criterion report, the owner puts numbers into
`docs/benchmarks.md`; fuzz runs 50,000 inputs per target on every push and PR,
and the long release-candidate campaign is started by the owner manually
through the `fuzz-campaign` workflow.

`conformance` proves that the output satisfies the requirements in `standards/`
and opens in KiCad; the frozen corpus `tests/legacy/` proves only that the bytes
did not change accidentally. One does not replace the other: a case can pass
while the bytes moved, and a golden file can match output that violates a
requirement.

**Parser fuzzing.** `cargo-fuzz` on five targets: `gerber`, `excellon`, `odbpp`,
`ipc2581` and the project archive; input is untrusted files, the property is "no
panic, no hang". CI runs 50,000 inputs per target; the long release-candidate campaign
is started by the owner through the `fuzz-campaign` workflow, and its result
(what was found and fixed) goes into `docs/metrics-log.md`. A fuzzer crash is
closed with a test on the minimised input, not only with a corpus entry.

**Performance budgets are a measurement, not a guess.** `criterion` and `dhat`
are wired in: `cargo xtask bench` runs the suite, `--quick` only builds it; the
weekly CI job records the numbers. The measured values live in
`docs/benchmarks.md`, not in this file. A performance commit without a number is
not closed. The current frame budget is 16.7 ms at 1280×720 on OpenAir-Max.

**MSRV** is pinned in `rust-toolchain.toml` and raised deliberately.

**Dependencies:** minimum. `cargo-machete` (unused), `cargo xtask check-dupes`
(all egui-family crates at one version) and `cargo deny check` (licences,
advisory database, wildcard versions) run in CI and in `cargo xtask check`.

`cargo tree --duplicates` by itself checks nothing: it prints and exits with
zero. That is why egui version equality is held by a separate task. Other
duplicates (`syn 2`/`3`, `thiserror 1`/`2`, two `calloop`s) come transitively
from `winit` and `accesskit`; `cargo deny` reports them as warnings. Denying
them would block updates we do not choose, so `multiple-versions = "deny"` is
not set.

An advisory may be suppressed only by an entry in `deny.toml` with a reason and
the unavailability of an upgrade; there are four such entries — unmaintained
transitives of winit and accesskit. A new advisory without a review fails the
build instead of being added to `ignore` out of habit. A yanked version in
`Cargo.lock` also fails (`yanked = "deny"`): refresh the lock, do not suppress.

## Interface

- `egui` 0.36 plus a custom `wgpu` pass through `frame.wgpu_render_state()`.
  The board and the interface are drawn into one surface, without compositing
  widgets.
- GPU choice is explicit: `--gpu discrete|integrated|index:N|software`,
  diagnostics in "About".
- i18n is mandatory: no interface string in code, only keys. Resources live in
  `crates/i18n/locales/<lang>/etcharion.ftl`.
- Keys are kebab-case with an area prefix: `action-`, `panel-`, `mode-`,
  `stage-`, `field-`, `window-`. A key names the meaning, not the text:
  `panel-vscore`, not `v-score-label`.
- A new string appears in `en` and `ru` in the same commit; `cargo xtask
  i18n-check` fails when the key sets diverge.
- Literal text in drawing calls is forbidden and checked: `i18n-check` scans
  `.label(`, `.button(`, `.heading(`, `.on_hover_text(` and fails on a quoted
  word. A single letter (`X`, `Y`) is a symbol, not text.
- A command and a tool come **before** a selection. A menu item is not disabled
  without a selection; it arms a tool: objects are collected by clicks and a
  rubber band anywhere on the board, a left click adds and a second click
  removes an object, the right button confirms the set, `Esc` drops the tool and
  keeps the set. An armed tool names itself, counts the selection and says what
  the right button and `Esc` do in the status line; the menu item's hint says
  the same before the click. A command that fires on the first click is a
  mistake: a set of several objects in different places would then be
  impossible. Details are in `docs/shell.md`. The rule was added after `Draw to
  flash` and `Oversize / Undersize`: they required a selection in advance and
  fired on the first click, so several objects in different places could not be
  collected.

## Windows: the size belongs to the window, not the content

A floating window does not grow from its content. This rule appeared after four
approaches to the settings window: it opened at full height, then at full width,
because the size came from `default_rect` (egui remembers a rectangle by `Id`),
then from egui's report (which includes the title bar), then from the minimum
width of the cards.

The rule:

- every floating window has **constants** for the default, minimum and maximum;
  they sit next to the window, not derived from content;
- `max_size` is set **every frame**, while `fixed_pos`/`fixed_size` are set only
  in the first two frames after opening or a target change (`RectForce`,
  `FORCED_FRAMES = 2`): otherwise the window cannot be resized by hand, and the
  comparison with egui's report never agrees because the report includes the
  title bar;
- layout stores the **target** rectangle, clamped and snapped; if egui ignored
  the size, the actual one is recorded once and the next launch starts from it;
- content lives in `ui.available_width()` with `set_max_width`; no row widens
  the window, long labels are clipped, counters are pinned to the right;
- a layout that does not fit is **reflowed** at a width threshold (cards in two
  columns at ≥ 620 pt, one below; ribbon editor panels side by side at ≥ 520,
  otherwise one under the other), instead of asking the window to get wider;
- every window gets a test: open it, run several frames, the size matches the
  constants; a manual resize after two frames is not overwritten; reopening
  forces the size again; a narrow window produces the reflowed layout.

## The board revision does not move on a frame

`SharedBoard::deref_mut` bumps the revision, and the revision is the key of
every frame cache. Therefore drawing does not take `&mut` on the board: the
window draws from a draft or a clone, and writes through `edit_*` only on a user
action. Incidents: `quick_part` (2.4 s per click because the netlist was
recomputed), `Stackup` (1,230 ms per frame), the net field in Info. In debug,
`DerefMut` has `#[track_caller]` and remembers where the bump happened; a test
draws frames and checks that the revision did not move.

## Export and datum

Export is a contract like the project format: the defaults are the **committed
bytes**, and every new option is a separate path enabled explicitly. The golden
byte tests of the writers stay on the defaults.

### Units and precision

- Units are only **`mm` and `mil`**. There is no separate "inch" in the
  interface: `mil` is the inch form of the file.
- Geometry is **not rounded to a mil**. `mil` changes the unit and the precision
  of the record, not the coordinates. The exception is the declared Gerber
  precision `4:4/4:5/4:6`.
- Gerber: `%MOMM`/`%MOIN`, coordinates **and aperture sizes** in the file's
  unit; `%ADD10C,0.039370*%` is a 1 mm tool in an inch file.
- Gerber precision is `4:4`, `4:5`, `4:6`; the integer part is always four
  digits. `4:6` is the default and the bytes of before.
- Excellon: `METRIC`/`INCH`; zeros `decimal`/`leading`/`trailing`; fixed format
  `2:4`/`3:3` or `auto` (3:3 mm, 2:4 inch). `LZ`/`TZ` are stated in
  `;FILE_FORMAT`, and the reader pads the same end back.
- DXF: `$INSUNITS` 4 (mm) or 9 (mil), coordinates scaled; the reader must
  understand 9.

### Files and names

- Gerber: `as the layer` (`.gbr`), `Protel` (`.gtl/.gbl/.gtp/.gm1…`), `KiCad`
  (`-F_Cu`, `-B_Paste`, `-F_Mask`, `-F_Silkscreen`, `-Edge_Cuts`, `-In1_Cu`,
  `-PTH.drl`/`-NPTH.drl`).
- **Never overwrite an existing file.** A taken name gets `-1`, `-2`; a job
  folder need not be cleaned beforehand. `std::fs::write` straight onto the
  target is a mistake.
- Drill: `separate` is a file per layer; `single` is one `.drl` with
  `;TYPE=PLATED/NON_PLATED` sections, named after its folder; slots are
  `routed` or `G85` (straight two-point slots only; arcs, polygons and regions
  stay routed).
- Import: a format suffix (`.gbr`, `.drl`, `.txt`) is removed from the layer
  name; a function extension (`.GTP`, `.gm1`) becomes a hyphen
  (`sample-GTP`, `panel-gm1`). Classification reads the real file name before
  the rename; a `%LN` inside the file wins.

### Datum

- **Everything is built from the datum.** The board and the drill read from the
  space origin; the stencil from its own origin, otherwise the grid, otherwise
  the space origin.
- Export subtracts the datum; the file is written from it. An import into an
  occupied CAM job is shifted by the datum vector.
- The report after an export prints the **datum point**, not only the origin's
  name.
- The grid is the working origin: film box, panel array and stencil follow it
  until each is set separately; an explicit origin stays where it is.

## Build and delivery

- A Windows package is built **on request**; the Linux build is restarted on the
  owner's project when they ask or when a change is being shown.
- Order: `cargo build --release`; check the stage string in the binary; restart
  Linux on the project; `packaging/windows/build.sh`; remove old packages from
  `dist/windows/`; report the paths and what to check.
- `dist/` is not committed. A package is named after the stage; if a commit with
  a stage row appeared after the build, rebuild, otherwise "About" and the
  package name diverge.
- Before a release check: `cargo test --release`, an end-to-end export on a real
  project, a clean `layout.json`; the checklist is in the private `ops.md`.

## Subagents

- At most two at a time, on disjoint files.
- After an agent, `git show --stat`: the commit must not contain foreign files.
- A gate that fails on somebody else's unfinished work is waited out and rerun,
  not bypassed.

## How to answer the owner

- In Russian and briefly: code or action first, explanation only when needed.
  Do not restate the task.
- A visual change is shown as a mockup first (private repository, `design/`);
  the owner picks. A mockup is neither overloaded nor empty; the export window
  is a line of segmented controls, 800 × 560.
- Publication, future tags and release packages happen only on an explicit
  command.

## What not to do

- Do not add a crate without adding it to the table in this file,
  `docs/architecture.md` and `xtask/src/main.rs`.
- Do not bring `anyhow` into libraries, or `unwrap` anywhere but tests.
- Do not introduce global mutable state.
- Do not commit internal planning, interface mockups, or real production data.
- Do not start an optimisation without a profile, and do not close a
  performance task without a number.
- Do not change the project format without an ADR.
- Do not publish, tag or raise the version without a command.
- Do not overwrite an existing export file.
- Do not add a new option and change the default bytes.
- Do not put a literal interface string in code.

## This file

- A rule is added in a separate `docs(agents):` commit with an explanation of
  the incident that caused it. A rule without history is a rule that will be
  removed.
- A rule without a check is marked as manual. An unverifiable rule is a wish, not
  law: everything that can be checked in `xtask` is checked there.
- An obsolete rule is removed, not padded with caveats: a file that is not
  believed is not followed as a whole.
- Release rules (who and when tags, the branch order at release) are kept
  separately from this file: here is only what anyone submitting a change must
  follow.
