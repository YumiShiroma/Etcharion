# Automation recipes

A recipe is a JSON object with a `steps` list applied to one board, in order.
The point is CI and batch runs: the same steps a person clicks must be
expressible as a file, and a failing step must stop the run.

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
| `dfm` | `profile` | runs the rule engine against the JSON profile file at that path (a profile saved in the app store is named by its file path; there is no identifier table), fails on any error finding |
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

## Batch

```bash
etcharion batch <root> --recipe <file> [--jobs N]
```

Every immediate subdirectory of `<root>` is loaded as a board and the recipe runs
against it. Boards are dealt round robin across workers (`--jobs N`; the default
is the machine's available parallelism), and each board's result is printed in
sorted directory order after the run, so output stays deterministic. Failures
print the failing step and its detail; the exit code is non-zero when any board
fails.

## Rust API

The same steps and the rest of the pipeline are available as a Rust API; see
[api.md](api.md) for the crate surface, conventions and examples.
