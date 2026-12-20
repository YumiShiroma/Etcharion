<!-- markdownlint-disable-next-line MD041 -->
## What and why

<!-- What changes, and what problem it solves. Link the roadmap stage. -->

Stage: 0.0.X

## Definition of done

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `cargo xtask check-arch`
- [ ] `cargo xtask i18n-check`
- [ ] Public items documented; module docs explain invariants
- [ ] `docs/roadmap.md` updated in this change
- [ ] Parity corpus green (from 0.0.3)
- [ ] Performance number recorded in `docs/benchmarks.md` (perf changes only)
- [ ] Commits signed off (`git commit -s`)

## Architecture

- [ ] No new crate dependency outside the allowlist in `AGENTS.md`
- [ ] No `unwrap`/`expect`/`panic!` in library code
- [ ] No user-visible string literals in code
- [ ] No real fabrication data added to the repository
