# IPC-D-356A netlist

An IPC-D-356A file is a fabricator's test-point report: one fixed-column record
per probe point, with the net name that point belongs to. It is the only
practical way to give the DFM real net names when the artwork is a Gerber set
with no `%TO.N` attributes.

`crates/dfm/src/d356.rs` reads it. The file is untrusted input; the limits are in
[limits.md](limits.md#ipc-d-356).

## Header and parameters

The first lines are comments (`C`) and parameters (`P`):

```text
C  synthetic test netlist
P  UNITS CUST 1
P  VER IPC-D-356A
P  NNAME1     GND
```

A file whose first 64 lines within its first 4 KiB never name `IPC-D-356` is
refused with `Error::Header`; the CLI prints `netlist: not an IPC-D-356 file...`. `C` lines
are comments, `P` lines are parameters, `999` ends the file.

`P  UNITS CUST 1` means micrometres: `X 032050` is 32.050 mm. `CUST 0` and
`INCH` are read as 0.0001 inch. A file with no `UNITS` parameter is read as
metric. `P  NNAME<n>` is a name table; the records already carry the name, so
the reader does not need it.

## Records

Two record types are read:

| Type | Meaning |
| --- | --- |
| `317` | plated through hole |
| `327` | SMD pad |

The columns are fixed and counted from zero in the reader:

| Columns | Field |
| --- | --- |
| 0–2 | record type, `317` or `327` |
| 3–16 | net name, 14 characters |
| 20–25 | reference designator |
| 26–29 | pin |
| 37–40 | access code with its plating letter, `PA01` or `UA10` |
| 41– | `X`, an optional sign or space, then digits; `Y` follows, then optional size fields, `R` rotation and the trailing flag |

```text
327N/C              DA11  -5         PA01X 032050Y 055200X0250Y0600R180 S0
317GND              VIA   -     D0200PA00X 101500Y 045500X0000          S3
```

`N/C` is not a net: the record is kept for the access report and skipped by
matching. An empty net name, a line shorter than the access field, or an `X`/`Y`
that is not a signed integer drops that record and increments
`Stats::skipped`; it never panics.

The access code selects the copper layer: `A00` is a through hole and may match
pads on every copper layer, `A01` is the first copper layer, `A10` the last, and
`A02`–`A09` the inner ones when the board has that many. An unknown or
out-of-range code falls back to every copper layer rather than guessing.

Net names are decoded as UTF-8 when the file is valid UTF-8 and as Latin-1
otherwise. CRLF and LF line endings are both accepted.

## Matching

Each named record is a point. A flash on a copper layer takes the name when its
outline contains the point or lies within `MATCH_TOLERANCE_NM` (5 µm) of it.
When several pads contain one point, the smallest by bounding-box area is the
record's representative and `ambiguous` is counted once for that record. A
through-hole record (`A00`) names every pad at that point on every copper layer,
because the barrel is one conductor. A negative plane is skipped: its drawn
flash is a clearance opening, not copper, so naming it would invent a conductor.
A point on no usable pad is `unmatched`.

After the pads are named, the connectivity groups the DFM already builds carry
each single name to every pad, trace, arc and region in the same conductor. A
group with several netlist names is a short and keeps them. A group whose one
artwork name meets a netlist name is not a short: the artwork's name reaches
every member and the clash is counted in `conflicts`, with a short sample of the
names. A group no name reaches stays unnamed and is counted by object kind.

`etcharion_dfm::apply_netlist` returns a `NetlistReport` with the label, the
names in the file, matched, unmatched, ambiguous, conflicting, propagated and
skipped counts, plus the unnamed groups and their kinds. `run_with_netlist`
carries that note into the report, whose header then reads:

```text
Netlist: board.ipc (634 nets, 5313 pads matched, 10 848 objects named through their group)
netlist: 387 conductors (387 objects) stayed unnamed: 381 flash, 6 region (mounting-hole rings, logos or test coupons)
Nets: 634 imported (netlist, propagated)
netlist: 12 pads did not match the artwork
```

## CLI

`etcharion dfm <folder> --netlist <file>` reads the file and applies it before
the rules run. Without the flag, a folder that contains exactly one file whose
head names IPC-D-356 is used automatically; two candidates are not guessed.
`info --netlist <file>` reads it the same way and prints the matched count.
A run whose names reached other copper through a group says
`Nets: N imported (netlist, propagated)`; one that only named pads says
`Nets: N imported (netlist)`. The report prints the file name only. A folder in
`ETCHARION_PRIVATE_ROOTS` is replaced by `a private netlist`.

## Tests

The reader and the matcher are covered by synthetic IPC-D-356 text written
inside the tests, with synthetic Gerber pads: a bridge between two named pads is
one short naming both nets, a gap is none, a point 4 µm from a pad centre is
matched and 10 µm is not, a trace touching only one named pad takes its name and
ends free without a finding, an isolated ring stays unattributed, a `.N` on a
trace that disagrees with the netlist is one conflict and the artwork wins, a
negative plane takes no name, a malformed line is counted, `N/C` leaves its pad
unattributed, and a file without the header is refused. No customer netlist is
part of the repository.
