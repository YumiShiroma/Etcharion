# Conformance

A case answers one question: does the program do what a source says it should?

```text
conformance/cases/<id>/case.json
```

```json
{
  "id": "legacy-simple-info",
  "title": "info projection of the simple fixture",
  "operation": { "kind": "info", "input": "tests/parity/simple/input" },
  "expect": { "kind": "facts", "file": "tests/parity/simple/report/info.json" },
  "requires": [],
  "provenance": { "origin": "legacy python corpus", "note": "regression only" }
}
```

- `operation.kind` is `info` or `dfm`; the input is a board, a directory of
  sources or an archive.
- `expect.kind` is `facts`: the report projected to the facts that must agree
  (counts, bounds, per-rule outcomes), compared to a thousandth of a millimetre.
- `requires` names requirements from `standards/`. A name that no requirement
  declares fails the check.
- `provenance` says where the input came from. A case whose input is not ours
  must say so.

## What is not committed

Specifications and test corpora from standards bodies are downloaded by URL and
hash, never committed: the project is open source and does not redistribute
them. `cargo xtask conformance --check` refuses a `.pdf`, `.zip` or archive in
`standards/` or `conformance/`.

## Commands

| Command | What it does |
|---|---|
| `cargo xtask conformance --check` | validates the cases and the tree, no binary needed |
| `cargo xtask conformance --local` | runs every case against `target/debug/etcharion-app` |
| `cargo xtask conformance --local --case <id>` | runs one case |

`--check` runs inside `cargo xtask check`. `--local` needs a built application,
so it stays out of the fast path and runs in CI after the build.
