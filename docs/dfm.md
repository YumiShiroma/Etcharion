# DFM

The design rule engine answers one question for a shop: *can this board, or this
panel, be built by this process?* It is not a schematic rule checker and it does
not edit geometry without being asked.

## Shape of the engine

```text
profile (fabrication limits, from the rules database)
   +
stream  (which rules run, with per-rule enable / severity / limit overrides)
   +
board or panel (canonical model)
        |
        v
immutable findings: rule, severity, layer, measured value, limit, position
        |
        +--> Error Explorer (UI)
        +--> JSON report
        +--> Markdown report
        +--> CLI exit code for CI
```

## Rules

Findings are immutable records. A waiver marks a finding as accepted without
changing its measurement, so re-running a waived board produces the same numbers
with a different verdict.

Rule families: copper width and spacing, copper to edge, annular ring, drill and
slot size, hole spacing, mask expansion and bridging, paste expansion and area
ratio, silkscreen width and pad clearance, outline presence, board size and
thickness, stackup consistency, via drill and aspect ratio, assembly courtyard
overlap, inter-layer clearance, and the panel-specific edge, rail, tab, fiducial,
V-score and mouse-bite checks.

## Profiles

Profile data is data, not code: a versioned JSON document validated against a
schema. JLCPCB and Rezonit ship built in; a shop adds its own without a rebuild.

## Determinism

Findings are sorted by `(rule, layer, position, measured value)` before any
report is produced. Two runs on the same board produce byte-identical JSON.
This is what makes the parity corpus possible.

## What the engine is not

- Not a netlist-driven electrical rule check.
- Not an auto-fixer. The Error Explorer offers repairs for single-object rules
  and nothing else.
- Not a substitute for the shop's own process qualification. A clean report means
  "no rule in this profile was violated", nothing more.
