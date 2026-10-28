# Contributing to Etcharion

## Before anything else

Read [`AGENTS.md`](AGENTS.md). It is the project law: crate boundaries, unit
types, error policy, commit style and the definition of done. A pull request that
breaks it is rejected regardless of how useful the feature is.

## Sign your work

Every commit needs a `Signed-off-by` line certifying the
[Developer Certificate of Origin](DCO.txt):

```bash
git config --global format.signoff true
git commit -s
```

CI rejects a pull request with an unsigned commit. Squash merges drop the
sign-off unless the pull request description carries it, so this repository uses
rebase merges only.

## Branches and commits

- Branch from `master`, keep it short-lived: `feat/0.0.2-columnar`,
  `fix/gerber-macro-rotation`, `perf/render-lod`, `docs/render-adapter`.
- Conventional Commits, scope is the crate: `feat(gerber):`, `perf(render):`,
  `docs(roadmap):`.
- The body explains **why**, not what. The diff already shows what.
- Linear history. No merge commits.

## Definition of done

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask check-arch
cargo xtask i18n-check
```

Plus, for the change itself:

- public items carry doc comments; modules explain their invariants;
- new behaviour has a test, and geometry changes have a `proptest` case;
- user-visible strings are Fluent keys, never literals;
- `docs/roadmap.md` is updated in the same commit as the behaviour;
- a performance commit carries a number measured on a named machine.

## Adding a crate

A new crate is an architectural change. It needs the row added to the table in
`AGENTS.md`, the same table in `docs/architecture.md`, the allowlist in
`xtask/src/main.rs`, and an ADR if the decision is hard to reverse.

## Test data

Never commit real customer fabrication data. Public fixtures must be synthetic
or redistributable; real boards live in `fixtures-private/`, which is ignored by
git. Large sets are pointed at with `ETCHARION_FIXTURES`.

## Translation

Interface strings live in `crates/i18n/locales/<lang>/*.ftl`. Adding a key means
adding it to every locale in the same commit; `cargo xtask i18n-check` fails
otherwise.
