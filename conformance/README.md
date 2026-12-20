# Conformance

A case answers one question: does the program do what a source says it should?

```text
conformance/cases/<id>/case.json
```

```json
{
  "id": "legacy-simple-info",
  "title": "info projection of the simple fixture",
  "operation": { "kind": "info", "input": "tests/legacy/simple/input" },
  "expect": { "kind": "facts", "file": "tests/legacy/simple/report/info.json" },
  "requires": [],
  "provenance": { "origin": "legacy python corpus", "note": "regression only" }
}
```

- `operation.kind` is `info` or `dfm`; the input is a board, a directory of
  sources or an archive. `operation.profile` selects the DFM profile; without it
  the default `jlcpcb` is used.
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

## External artifacts

A case whose input is not in the repository names a path under
`target/conformance/`. The artifact is declared in
`conformance/external/manifest.json`: URL, SHA-256, archive kind, and the
directory it unpacks to. `cargo xtask conformance --fetch` downloads it, checks
the hash, unpacks it, and deletes the archive. Nothing is committed, and
`--check` refuses a document or archive under `standards/` or `conformance/`.

The fetch needs `curl`, `unzip` and `sha256sum`, all present on a normal Linux
machine and in the CI image.

## Rule cases

A `rule` case pins one DFM rule at the boundary of a cited limit:

```json
{
  "operation": { "kind": "dfm", "input": "conformance/cases/<id>/input" },
  "expect": {
    "kind": "rule",
    "rule": "copper.trace_width",
    "present": true,
    "measured_nm": 80000,
    "limit_nm": 100000
  }
}
```

The fixture is a hand-written Gerber set built for that boundary: one trace of
0.08 mm against a 0.10 mm minimum, one of 0.12 mm as its twin. Both the presence
and the measured number are checked, so a rule that fires for the wrong reason
still fails. Every pair is a violation and its clean twin — a rule that cannot go
quiet is not a rule.

## External engines

A `kicad-drc` case checks this port against KiCad's DRC on the same board:

```json
{
  "operation": { "kind": "kicad-drc", "board": "conformance/cases/<id>/board.kicad_pcb" },
  "expect": {
    "kind": "verdict",
    "kicad": { "type": "clearance", "present": true },
    "etcharion": { "rule": "copper.spacing", "present": true }
  }
}
```

KiCad reads `.kicad_pcb`, this port reads Gerber, so the case is built as "one
board, two views": KiCad runs DRC on the board and exports the fabrication set
from it, and this port checks that set. Both engines then describe the same
copper. Every such case has a twin with the same geometry and no violation: a
check that cannot go quiet is not a check.

The boards are authored here, not copied from a KiCad template, so no third-party
licence enters the repository. KiCad is used as an external process and is not
distributed. `--external` needs `kicad-cli` 8 or newer; the other modes do not.

## Known gaps

A case may carry `"known_gap": "reason"`. It still runs and must still match its
expectation, but the output says "known gap", and the expectation for such a
case pins the current shortfall — for example, the number of unsupported
commands in a file. Fixing the parser changes that number, the case fails, and
the person who fixed it updates the case: the gap cannot be forgotten, and it
cannot silently grow either.

## Commands

| Command | What it does |
| --- | --- |
| `cargo xtask conformance --check` | validates the cases and the tree, no binary needed |
| `cargo xtask conformance --local` | runs every case against `target/debug/etcharion-app` |
| `cargo xtask conformance --local --case <id>` | runs one case |
| `cargo xtask conformance --local --allow-missing` | runs the cases whose input is present, and says how many were skipped |
| `cargo xtask conformance --fetch [--force]` | downloads the declared artifacts by hash |
| `cargo xtask conformance --external [--case id]` | runs KiCad DRC and this port on the same board |

`--check` runs inside `cargo xtask check`. `--local` needs a built application,
so it stays out of the fast path and runs in CI after the build.

A case whose input is missing is a skipped case, not a passing one: `--local`
fails when it cannot find an input, so a CI job that forgot `--fetch` cannot go
green with fewer cases. `--allow-missing` is only for a local run that knowingly
has no external corpus.
