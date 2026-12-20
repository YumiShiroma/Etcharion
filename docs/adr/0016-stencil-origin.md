# 0016. A stencil origin grows the archive without a version bump

Status: accepted
Date: 2026-11-29

## Context

The stencil job has a datum of its own. A paste opening is judged against the
aperture that cut it, and the operator datums the stencil sheet on the frame or
on a fiducial that has nothing to do with the board datum: the project origin
is a property of the artwork, the stencil datum is a property of the job. Today
one `Origins::space` serves both, so setting the stencil datum moves every other
readout and the project datum with it.

`space`, `grid`, `film_box` and `panel_array` are one family: the three optional
ones follow `space` until they are set and follow it again when cleared. The
stencil datum cannot join that family. Following `space` would make setting the
project datum move the stencil job, which is the bug this decision removes, and
a "set" stencil origin that equals `space` cannot be distinguished from one
that was never set.

The project format is version 6. Its compatibility rule, written in
`docs/formats/project.md`, is that an additive field is not a version change: a
reader that predates the field ignores it, and an archive without it is read as
before. Version 7 is reserved for a field that cannot be expressed in version 6
and is only considered at 0.1.0.

## Options

| Option | Cost |
| --- | --- |
| Reuse `space` for the stencil job | No archive change, but the stencil datum and the project datum stay one number; setting either moves the other |
| Let `stencil` follow `space` when unset | Consistent with the other optional origins, but setting `space` then moves the stencil job, and "unset" cannot be told from "set to `space`" |
| Add `stencil` as an independent optional pair in `board.origins` | One more optional field; old readers ignore it, old archives read it as absent, and only the stencil paths read it |
| Bump to version 7 | Breaks the read-v6/write-v6 promise for a field that is genuinely optional |

## Decision

`OriginKind` gains `Stencil` and `Origins` gains `stencil: Option<Point>`. It is
written as `board.origins.stencil` beside the other origins when set and as
`null` when not. `VERSION` stays 6. Reading is `stencil()` and returns `None`
until the operator sets it; `stencil_or_space()` is the fallback the readout and
the exporter use. `set(Stencil, None)` clears the datum, and `space` is never
touched by a stencil change or by clearing it. The archive key is optional: a
manifest without it reads as absent, which is exactly "follow `space` for
display".

## Consequences

- Setting the stencil datum leaves `space`, `grid`, `film_box` and
  `panel_array` where they are, and setting any of them leaves the stencil
  datum alone.
- The Stencil mode reads coordinates from `stencil_or_space()`; every other
  mode keeps reading `space`, so CAM, DFM and Panel are unchanged.
- The stencil export writes coordinates from the same datum the readout shows
  and names the datum it used; a project without a stencil origin exports from
  `space` exactly as before.
- An archive written by this build opens in an older reader, which ignores the
  key; an older archive opens here with the datum absent. No migration and no
  version bump are needed.
- A future field that cannot be expressed in version 6 still needs a new ADR
  and version 7; this decision does not lower that bar.
