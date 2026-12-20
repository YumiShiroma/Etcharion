# Automation recipes

A recipe is a JSON list of steps applied to one board, in order. The point is CI
and batch runs: the same steps a person clicks must be expressible as a file, and
a failing step must stop the run unless the caller asks otherwise.

## Format

```json
{
  "steps": [
    { "op": "netlist" },
    { "op": "dfm", "profile": "profiles/shop.json" },
    { "op": "pour", "layer": 1 },
    { "op": "export", "dir": "out" }
  ]
}
```

| Step | Fields | Does |
| --- | --- | --- |
| `dfm` | `profile` | runs the rule engine against a profile id from the app store or a JSON profile file, fails on any error finding |
| `pour` | `layer` | unions a copper layer into regions |
| `panel` | `columns`, `rows` | arrays the board and keeps the panel |
| `netlist` | — | extracts connectivity |
| `export` | `dir` | writes every layer as Gerber or Excellon |

Steps run in order and the first failure stops the run; the report says which
step failed and why. `--dry-run` resolves each step against the board in front
and writes nothing: an unknown DFM profile, a `pour` layer that is not on the
board and a panel grid above `MAX_PANEL_CELLS` (100 000) fail the dry run exactly
as they fail the real one. A step whose failure depends on the geometry it would
produce still reports as ready.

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

- Parallel batch jobs.
- A documented Rust API surface beyond the CLI; today the crates are the API.
