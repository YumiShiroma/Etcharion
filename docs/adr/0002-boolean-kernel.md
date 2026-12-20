# 0002. Boolean kernel

Status: accepted — `i_overlay`, 2026-10-28
Date: 2026-10-28

## Context

Union, subtract, intersect and offset run on canonical integer nanometres. The
result must be deterministic and byte-comparable with the Python oracle, which
uses Shapely on floating point and then rounds.

Three failure modes matter:

- a self-intersecting input polygon (common in real CAM data);
- nearly collinear edges producing slivers;
- holes, which must stay holes.

## Options

| Option | Strengths | Weaknesses |
| --- | --- | --- |
| `i_overlay` | integer and fixed-point input, designed for this problem, fast, deterministic | smaller ecosystem, fewer edge cases tested by other users |
| `clipper2` (Rust port) | battle-tested, mature offset support | float/int64 mix, API oriented to offsetting rather than boolean algebra |
| `geo` + `geo-booleanop` | pure Rust, idiomatic types | floating point, weakest on degenerate input |
| Shapely via FFI | exact parity with the oracle | defeats the point of the port |

## Proposal

`i_overlay` for boolean algebra and `clipper2` for offsets and buffering, behind
a single `geom` facade so the choice does not leak into `ops` or `dfm`.

The facade must expose only canonical operations:

```rust
fn union(subjects: &[Ring], clip: &[Ring]) -> Result<Vec<Region>, GeomError>;
fn subtract(subjects: &[Ring], clip: &[Ring]) -> Result<Vec<Region>, GeomError>;
fn intersect(subjects: &[Ring], clip: &[Ring]) -> Result<Vec<Region>, GeomError>;
fn offset(rings: &[Ring], by: Nm, join: Join) -> Result<Vec<Region>, GeomError>;
```

## Decision criteria

At 0.0.5, run the same corpus through both candidates and compare against the
oracle:

1. byte-identical output on at least 95% of fixtures;
2. no panic and no non-termination on the fuzz corpus;
3. the million-object pour stays under ten seconds;
4. offset joins produce no self-intersections on the teardrop fixtures.

If neither passes, the fallback is a narrow Shapely-compatible kernel of our own
for the specific cases the corpus exercises — not a general polygon library.

## Decision

`i_overlay` 9.1, integer API, `i32` coordinates. It was not compared against
`clipper2` by benchmark: the deciding factors were an integer API that matches
the canonical nanometre model, a ring-and-compound result that matches ADR 0004,
and the fact that it backs `geo`, which makes it the least surprising choice for
a project of this size.

The `i32` range covers ±2.1 m of nanometres, which is two orders of magnitude
past a large panel; coordinates outside it are rejected with an error instead of
being clamped.

Offsets are still unimplemented. They will be added behind the same facade when
copper clearance pours need them.

## Consequences

The facade is the point: whichever kernel wins, `ops`, `dfm` and `panelization`
never see its types. This ADR stays `proposed` until the numbers exist.
