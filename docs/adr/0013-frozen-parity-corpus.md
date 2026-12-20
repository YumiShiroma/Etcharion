# 0013. The parity corpus is frozen, the oracle is gone

Status: accepted
Date: 2026-11-23

## Context

ADR 0007 demoted the Python implementation to a legacy regression while the
port was still being accepted against it. That stage is over. The port is the
implementation now, and a second implementation stops being an oracle the moment
the code under test writes the expectation: a difference then says that the two
programs disagree, not which one is right.

The Python checkout only ever produced the 19 golden files under
`tests/legacy/`. Keeping the generator meant keeping a 599 MB checkout, a Python
environment, a requirements pin and a code path that could rewrite the evidence
it was supposed to check. None of that is needed to compare bytes.

## Options

| Option | Cost |
| --- | --- |
| Keep regenerating from Python | Preserves a generator nobody trusts; the expectation and the code under test move together, and CI needs a checkout and an interpreter |
| Use this project's writer as its own oracle | Self-reference: whatever the writer does becomes correct by definition |
| Write a second, independent writer as the oracle | Doubles the maintenance and the review surface to answer a question the standard already answers |
| Freeze the committed files and check the standard separately | The corpus stops explaining *why* a byte is right, so correctness needs its own evidence |

## Decision

The corpus under `tests/legacy/` is **frozen**. `cargo xtask legacy` compares the
current output against those committed files and reports the first differing
byte. It no longer reads a checkout, runs Python, or rewrites the expectations;
the regeneration path, the `ETCHARION_ORACLE` lookup and the requirements pin are
removed.

The corpus is a **byte change detector**, not a proof of correctness. A golden
file records what this build wrote, so a pass means "the bytes did not move by
accident", and a fail means "read the diff". Correctness comes from the two
evidence layers ADR 0007 already established:

- `standards/` — every numeric limit as data with an identifier, a unit and a
  source, checked against the profiles by `cargo xtask standards`;
- `cargo xtask conformance --external` — KiCad DRC on the same case board, a
  genuinely independent implementation of the geometry rules.

## Consequences

- Changing an expectation is a reviewed manual step: run `cargo xtask legacy`,
  read the diff, update the golden file in the same commit as the behaviour
  change, and say in the body why the new bytes are right. The procedure is in
  `docs/legacy-parity.md`.
- The 599 MB Python checkout, the Python interpreter and `oracle/requirements.txt`
  are no longer needed to run any gate, locally or in CI.
- `conformance --external` is the independent check on pull requests and on the
  weekly schedule; the frozen corpus runs on every push.
- ADR 0007 is superseded on the oracle question only: its three conformance
  layers and its legal posture remain in force.
