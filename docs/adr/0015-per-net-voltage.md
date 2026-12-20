# 0015. A per-net voltage grows the archive without a version bump

Status: accepted
Date: 2026-11-28

## Context

The DFM spacing rule has one board-wide `voltage_v` in the profile. That number
is the highest peak voltage anywhere on the board, so every pair is measured
against it: safe, because it cannot miss, but it over-reports a 240 V pair that
sits next to a 5 V one. The model can now hold the missing fact — a peak
voltage per net — and the archive has to carry it or a reopened project forgets
what the user typed.

The project format is version 6. Its compatibility rule, written in
`docs/formats/project.md`, is that an additive field is not a version change:
a reader that predates the field ignores what it does not know, and an archive
without the field is read exactly as before. Version 7 is reserved for a field
that genuinely cannot be expressed in version 6, and is only considered at
0.1.0. The `.N` net name already exists on every copper object, and a map from
that name to a number fits the version 6 manifest without touching a member or
an existing key.

## Options

| Option | Cost |
| --- | --- |
| Keep the board-wide voltage only | No archive change, but the over-report stays and the fact the user stated has nowhere to live |
| Store the voltage on each copper object | Duplicates one number across thousands of objects, and the same net can disagree with itself |
| Store a map of net name to volts in `board` | One optional object, keyed by the name the artwork already carries; old readers ignore it and old archives read as empty |
| Bump to version 7 | Breaks the read-v6/write-v6 promise for a field that is genuinely optional |

## Decision

`Board` gains `net_voltages: BTreeMap<String, f64>` and the manifest writes it
as `board.net_voltages` beside `board.object_nets`. `VERSION` stays 6. A missing
object is the empty map — the archive's `serde(default)` for this field — and a
present entry must be a positive finite number; zero, a negative value and a
non-number refuse the archive with a manifest error that names the net. Ground
is an absent entry, not `0 V`.

## Consequences

- An archive written by this build opens in an older reader, which ignores the
  object; an older archive opens here with no stated net voltages.
- The spacing rule can use a pair's real difference, falling back to the
  profile value only when neither side names a voltage. A pair limitation is now
  a property of the nets, not of the whole board.
- The value is board metadata, not artwork: it is edited as one history step and
  moves the revision, which is the key the DFM report already uses to mark
  itself stale.
- A future field that cannot be expressed in version 6 still needs a new ADR
  and version 7; this decision does not lower that bar.
