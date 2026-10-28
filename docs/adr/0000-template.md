# ADR template

```text
# NNNN. Title

Status: proposed | accepted | superseded by NNNN | rejected
Date: YYYY-MM-DD

## Context
What forces are at play. Facts, measurements, constraints. No solution yet.

## Options
Each option with its cost and its risk.

## Decision
One option, stated in a sentence.

## Consequences
What becomes easy, what becomes hard, what is now irreversible, and what would
have to happen to revisit this.
```

ADR files are never edited after acceptance. A changed decision is a new ADR that
supersedes the old one; the old one gets a `Status: superseded by NNNN` line.
