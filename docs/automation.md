# Automation recipes

A recipe is a JSON list of steps applied to one board, in order. The point is CI
and batch runs: the same steps a person clicks must be expressible as a file, and
a failing step must stop the run unless the caller asks otherwise.

## Format

```json
{
  "steps": [
    { "op": "netlist" },
    { "op": "dfm", "profile": "jlcpcb" },
    { "op": "pour", "layer": 1 },
    { "op": "export", "dir": "out" }
  ]
}
```

| Step | Fields | Does |
|---|---|---|
| `dfm` | `profile` | runs the rule engine, fails on any error finding |
| `pour` | `layer` | unions a copper layer into regions |
| `panel` | `columns`, `rows` | arrays the board and keeps the panel |
| `netlist` | — | extracts connectivity |
| `export` | `dir` | writes every layer as Gerber or Excellon |

Steps run in order and the first failure stops the run; the report says which
step failed and why. `--dry-run` walks the recipe without touching the board, so
a recipe can be validated without side effects.

## Measured

Arduino Mega, the recipe above, debug build:

```text
ok   netlist  86 nets
ok   dfm      0 findings, 0 errors
ok   pour     86 regions, 0 holes
ok   export   19 files
passed in 85 ms
```

## Batch

```bash
etcharion batch <root> --recipe <file>
```

Every immediate subdirectory of `<root>` is loaded as a board and the recipe runs
against it. Failures print the failing step and its detail; the exit code is
non-zero when any board fails. Jobs run one after another for now.

## Not built yet

- JSON Schemas for every report envelope. `schema dfm`, `schema info` and
  `schema diff` exist and name every key those reports emit; the other reports
  (`parts`, `debris`, `testpoints`, `check-nets`, `netlist-compare`, `subtract`,
  `intersect`) have no schema yet, so a consumer cannot validate them from this
  code alone.
- Parallel batch jobs.
- A documented Rust API surface beyond the CLI; today the crates are the API.
