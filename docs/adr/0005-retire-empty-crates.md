# 0005. Retire the empty columnar and cli crates

Status: accepted
Date: 2026-10-28

## Context

ADR 0003 designed columnar layer storage as its own crate. It was never
implemented: `crates/columnar` held only the crate header, while ten crates
declared a dependency on it and no crate referenced it. `render` builds its own
`Scene` and the measured frame is not draw-bound.

`crates/cli` was also a header. The CLI lives in `etcharion-app`, because the
reference command set needs every parser and the architecture table did not
allow `cli` to depend on them. `app` declared a dependency on the empty `cli`
crate for no reason.

Meanwhile `cargo machete` was named in `AGENTS.md` but absent from CI, so the
empty edges kept accumulating. A check that only enforces a ceiling cannot see
a dependency nobody uses.

## Decision

Delete both crates. Remove their rows and edges from `AGENTS.md`,
`docs/architecture.md`, `xtask` and every `Cargo.toml`. Add `cargo machete` to
the lint job so an unused internal or external dependency fails CI.

The CLI stays in `etcharion-app` until a separate crate has a reason to exist and
a format-loading facade to depend on.

## Consequences

- The graph shrinks from 76 to the edges that are actually compiled.
- `ops` no longer depends on parsers; the dependency inversion is gone.
- Project loaders are the only place that knows formats.
- If a million-object board later needs a columnar snapshot, ADR 0003 is the
  starting point, not dead code in the tree.
- Historical notes in the roadmap and metrics log keep the old name; they are a
  record, not a contract.
