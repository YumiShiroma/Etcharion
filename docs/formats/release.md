# Release package

`etcharion release <board> -o <dir|file.zip>` writes everything a fabrication
house needs from one board, plus a manifest that says where each file came from.

```text
release <board> -o out/             # a directory
release <board> -o out/board.zip    # the same files in an archive
```

## Contents

| File | What it is |
| --- | --- |
| `<layer>.gbr` | one Gerber per layer |
| `<layer>.drl` | Excellon for drill layers |
| `dfm.json` / `dfm.md` | the design-rule report in both formats |
| `panel.json` | the panel handling report, when the job carries a panel specification |
| `<board>-assembly.pdf` | the assembly drawing: frame, parts, notes |
| `bom.csv` | bill of materials, sorted by reference |
| `positions.csv` | pick-and-place, only when the board has components |
| `manifest.json` | tool version, board, profile, gate, counts, film and panel summaries and file hashes |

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
does. `--profile <id|name|file>` is required and resolves a profile from the
app store or a JSON file the user keeps. When the input carries a panel
specification, the panel is built and its handling rules join the same gate,
and the package contains the built array plus `panel.json`. Film compensation
flags (`--film`, `--film-*`) apply before the gate and their result is recorded
in the manifest's `film` block; without them that block is null. The formula
and the geometry rules are in [film.md](../film.md).

## File names

The exporter replaces a source extension when that is unambiguous
(`board.gbl` → `board.gbr`). When two layers would collide — `board.gtl` and
`board.gm1` both want `board.gbr` — it keeps the whole layer name instead
(`board.gtl.gbr`, `board.gm1.gbr`). Two layers that still collide are an error,
never an overwrite.

## What is not in the package

Test-point reports are a separate command (`testpoints --ipc356`, `testpoints
--csv`), not a member of the release package; the package includes the assembly
drawing, the DFM reports, the BOM and the positions CSV. Fabrication notes stay
with the user's process documentation rather than being invented by the
package.
