# 0012. Abandon the P-CAD and PADS importers

Status: accepted
Date: 2026-11-23

## Context

The formats matrix promises Gerber, Excellon, ODB++, IPC-2581, DXF and the
project archive. Two further formats were explored on side branches:

- **P-CAD** (`testing_formats`, commits `82efd0e`, `81992bf`): the format guide
  said what a P-CAD ASCII netlist and its layer files carry, and which parts of
  the reader would have to exist.
- **PADS** (`docs/pads-branch.md`, removed earlier from `master`): the same
  exercise for PADS ASCII, abandoned before any reader existed.

Neither branch produced a reader. Both were documentation of an intention, kept
apart so `master` would not claim support the program does not have.

## Decision

Both directions are abandoned, not deferred. The branches are deleted from the
public repository and their history is kept in the private repository
(`history/abandoned-pcad.bundle`).

## Consequences

- The formats matrix reports P-CAD and PADS as unsupported, and `docs/formats/`
  has no page for either. A user with such a job exports Gerber or ODB++ from
  their CAD, which every fabricator accepts.
- The work is not lost: the bundle carries the two commits with their branch
  topology, so a future reader can start from the recorded format notes instead
  of researching the file layout again.
- No code path, test, fixture or CLI key refers to either format, so nothing has
  to be unwound later.
- ADR 0009 already records the deferral of the iced migration; this ADR closes
  the second abandoned direction in the same way, so the two are not confused
  with open work.
