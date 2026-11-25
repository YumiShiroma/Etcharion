# Contributing

Etcharion is a CAM/DFM workstation for PCB fabrication: it reads Gerber,
Excellon, ODB++, IPC-2581 and its own project archive, shows the board on the
GPU, edits it, panelises it and prepares stencils and reports. It is written in
Rust on `egui` + `wgpu`, and the canonical model is integer nanometres.

The rules the code must follow are in [`AGENTS.md`](AGENTS.md) — they are the
project's law, not advice for assistants only. This page covers what that file
does not: how to get a working build and what a pull request has to contain.

## Building

```bash
rustup show                     # the pinned toolchain comes from rust-toolchain.toml
cargo xtask install-hooks       # DCO and the same gate as CI, once per clone
cargo run --package etcharion-app -- view
```

A bare launch opens the window with no board. To open a job:

```bash
cargo run --package etcharion-app -- view path/to/project.etchio
cargo run --package etcharion-app -- info path/to/folder/of/gerbers
```

The program has no service, no database and no network access; everything it
reads is a file you point it at.

## Before you send a change

```bash
cargo fmt --all
cargo xtask check
```

`check` is the gate CI runs: architecture, file and function size, i18n key
parity, formatting, clippy with warnings denied, the test suite, and the
dependency audit. It must print `check: all gates passed`. A change that cannot
carry a test says why in the commit body instead of leaving it to the reviewer.

## A pull request

- One logical change: either a refactor without behaviour change, or behaviour
  without a refactor. A mixed commit is reviewed whole and therefore reviewed
  badly.
- Conventional Commits: `feat(gerber): …`, `fix(panel): …`, `docs(shell): …`,
  `perf(render): …`. The scope is the crate or the area (`ui`, `ops`, `model`,
  `docs`, `build`). The body says *why*, not *what*: the diff already says what.
- `Signed-off-by` is required (DCO): `git commit -s`. There is no CLA.
- New user-visible text goes through the locale files (`crates/i18n/locales`)
  in both languages, never as a literal in the drawing code; `i18n-check` fails
  otherwise.
- New geometry behaviour comes with a test that asserts coordinates, not
  "looks right": the model is deterministic and every editing command is
  reversible, and both are contracts.
- Documentation that the change invalidates is updated in the same commit:
  `docs/roadmap.md`, `docs/metrics-log.md` and the page the behaviour lives in.

## What not to send

- Real customer fabrication data, board files from a production job, or
  anything that identifies a customer. Use a synthetic fixture; large sets are
  read from `ETCHARION_FIXTURES` instead of being committed.
- Interface mockups or work queues — the repository holds code, user
  documentation and the assets that are compiled into the binary.
- An optimisation without a measurement, or a dependency added without a reason
  in the body.

## Asking

Open an issue with the file that fails and what you expected. For a format
problem, a minimal input is worth more than a description: the parsers take
files, and a file that reproduces is a file that can become a test.
