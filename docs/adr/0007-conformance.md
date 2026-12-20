# 0007. Replace the behavioural oracle with a conformance system

Status: accepted
**Superseded by [0013](0013-frozen-parity-corpus.md).** The conformance layers
below stand; the legacy regression is now a frozen corpus with no second
implementation behind it.
Date: 2026-10-29

## Context

The port was accepted against a Python project (`openCAM`, commit `449d622`)
by differential testing: both implementations read the same board, and the
reports had to agree. That worked while the port was a transcription, and it
stopped working once the port started to be right where the reference was
approximate.

The reference is a first draft. Its DFM engine is heuristic: mask expansion is
measured from bounding boxes, connectivity is guessed from geometry, and the
profile carries numbers that its own comments call a "conservative stand-in".
Treating it as the oracle pins those guesses as the contract. Two examples from
this stage: the reference reports one mask-expansion finding where the guess
produced 676, and it keeps 11 clearance pairs where this port's connectivity
keeps 3 — neither number is a standard.

There is also a legal limit. IPC-2221B, IPC-6012 and IPC-A-600 are sold, not
published; their text and tables cannot be redistributed, and this project is
GPL-3.0-or-later and ships as open source. Claiming "IPC-2221B compliant" without
a licence is a risk this project cannot take.

## Options

| Option | Cost |
| --- | --- |
| Keep the Python oracle as the only reference | Exact but wrong: it freezes a draft's guesses, and it needs Python in CI |
| Find a certified reference implementation | Does not exist: no vendor certifies a DFM engine against IPC |
| Buy the IPC standards and embed them | The project cannot buy them; the text still could not be redistributed |
| Conformance system: cited requirement data + independent checkers | More machinery, no single number to compare against |

## Decision

The reference is demoted to a **legacy regression**: it keeps the byte-exact
Gerber and Excellon output honest, and it is no longer the source of truth.

Three layers replace it, each with its own evidence:

1. **Format** — the Ucamco Gerber, XNC and Job specifications are free to
   download, and Ucamco publishes a PEG grammar and a test corpus. The
   conformance cases run against those files, which are downloaded by URL and
   hash and never committed.
2. **Fabrication** — requirements live in `standards/` as data: an identifier,
   a limit, a unit, and a source (public specification, fabricator capability
   page, or this project's own interpretation). No standard text, no table
   copy. Fabricator requirements are checked against the JSON profiles, so the
   profile cannot drift from its citation.
3. **Geometry** — mathematics, not a document. Checked by properties and by
   independent implementations, and the strongest of those is KiCad:
   `kicad-cli pcb drc` is an independent GPL DRC.

KiCad works on `.kicad_pcb`, not on Gerber, so the cross-check is built as
"one board, two views": a case board is authored as `.kicad_pcb`, KiCad runs
DRC on it and exports the fabrication set from it, and this port runs its DFM
on that set. Both engines then see the same geometry. What KiCad checks is the
*implementation* of a rule, not the IPC number behind it; the numbers stay ours
and carry their source class.

Three source classes are visible everywhere, including the generated matrix:

| Class | Meaning | Claim allowed |
| --- | --- | --- |
| `public` | free specification, citable | "per the Gerber specification, revision …" |
| `fabricator` | public capability page of a shop | "profile JLCPCB, fetched …" |
| `own` | this project's interpretation | "this project's rule, unverified" |

A requirement marked `own` never passes as a standard in the matrix.

## Consequences

- `tests/parity` becomes `tests/legacy` and keeps only the byte-exact writer
  comparison and the two report projections.
- `cargo xtask parity` becomes `cargo xtask legacy`; Python leaves the
  per-push path and stays in the nightly job.
- New directories: `standards/` (requirements as data) and `conformance/`
  (cases, external manifests). Neither is compiled into the product; the
  product reads profiles, and profiles carry requirement identifiers.
- A gate ties the two: a requirement without a case and a case without a
  requirement both fail, and `docs/conformance.md` is generated from them.
- Legal posture is enforced by `xtask conformance --check-licenses`: no PDF or
  archive in `standards/` or `conformance/`, no quoted standard text, every
  external artifact downloaded by hash.
- The DFM numbers this project reports are its own. The documentation and the
  interface say "profile", never "IPC compliant".
