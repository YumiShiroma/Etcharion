# Release package

`etcharion release <board> -o <dir|file.zip>` writes everything a fabrication
house needs from one board, plus a manifest that says where each file came from.

```
release <board> -o out/             # a directory
release <board> -o out/board.zip    # the same files in an archive
```

## Contents

| File | What it is |
|---|---|
| `<layer>.gbr` | one Gerber per layer |
| `<layer>.drl` | Excellon for drill layers |
| `dfm.json` / `dfm.md` | the design-rule report in both formats |
| `bom.csv` | bill of materials, sorted by reference |
| `positions.csv` | pick-and-place, only when the board has components |
| `manifest.json` | tool version, board, profile, gate, counts and file hashes |

The manifest is written last and lists every other file with its byte length and
an FNV-1a hash, so a shop can verify that what arrived is what was sent.

## The gate

The package is a release, so it runs the same DFM gate as `accept`:

- `gate: pass` — no errors;
- `gate: forced` — errors exist and `--force` was passed; the manifest records
  the counts, so a forced release is visible, not silent;
- without `--force` a failing gate writes nothing and exits with code 1, naming
  the first rules that failed.

`--waivers <file>` applies accepted findings before the gate, exactly as `dfm`
does. `--profile <file>` is required and names a JSON profile from the app
store or a file the user keeps.

## File names

The exporter replaces a source extension when that is unambiguous
(`board.gbl` → `board.gbr`). When two layers would collide — `board.gtl` and
`board.gm1` both want `board.gbr` — it keeps the whole layer name instead
(`board.gtl.gbr`, `board.gm1.gbr`). Two layers that still collide are an error,
never an overwrite.

## What is not in the package

Assembly drawings, test-point reports and fabrication notes are separate
commands today (`testpoints`, `bom`, `positions`); the package includes the two
CSV files but not a PDF or a drawing. Those need a renderer that the project does
not have yet, and inventing one here would hide that gap.
