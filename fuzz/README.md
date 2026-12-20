# Fuzzing the parsers

Six targets, all with the same property: **untrusted bytes produce a
`Result`, never a panic, an abort or a hang.** Everything else the parser
decides is covered by unit and conformance tests; fuzzing looks for the crash
the format specification did not mention.

| Target | Entry point |
| --- | --- |
| `gerber` | `etcharion_gerber::parse` |
| `excellon` | `etcharion_excellon::parse` |
| `ipc2581` | `etcharion_ipc2581::parse` |
| `odbpp` | `etcharion_odbpp::read`, through a per-process scratch file |
| `project` | `etcharion_project::read`, through a per-process scratch file |
| `dxf` | `etcharion_dxf::read_dxf` |

The last two readers take a path rather than bytes, so their targets write the
input to one scratch file in the system temporary directory per process and
remove it afterwards. The file name carries the process id, so parallel workers
do not share it; the ODB++ reader's own extraction directory does the same.

The crate is outside the workspace on purpose: `cargo-fuzz` needs a nightly
compiler and a sanitizer, and neither belongs in the normal build. `cargo xtask
check` does not see it.

## Run

```bash
# one target, with the committed seeds first
cargo +nightly fuzz run gerber target/fuzz-corpus/gerber fuzz/seeds/gerber -- -runs=100000
cargo +nightly fuzz run excellon target/fuzz-corpus/excellon fuzz/seeds/excellon -- -runs=100000
cargo +nightly fuzz run odbpp target/fuzz-corpus/odbpp fuzz/seeds/odbpp -- -runs=100000
cargo +nightly fuzz run ipc2581 target/fuzz-corpus/ipc2581 fuzz/seeds/ipc2581 -- -runs=100000
cargo +nightly fuzz run project target/fuzz-corpus/project fuzz/seeds/project -- -runs=100000
cargo +nightly fuzz run dxf target/fuzz-corpus/dxf fuzz/seeds/dxf -- -runs=100000
```

The first directory is where new corpus entries are written; it is under
`target/`, so a run does not dirty the tree. The second directory is the
committed seed set and stays read-only. On a new machine, create the working
directories first:

```bash
mkdir -p target/fuzz-corpus/gerber target/fuzz-corpus/excellon \
  target/fuzz-corpus/odbpp target/fuzz-corpus/ipc2581 target/fuzz-corpus/project \
  target/fuzz-corpus/dxf
```

To explore without a run limit:

```bash
cargo +nightly fuzz run gerber target/fuzz-corpus/gerber fuzz/seeds/gerber
```

## Seeds

`fuzz/seeds/` holds a handful of small inputs: an X2 attribute layer and a
copper layer with traces from `conformance/cases/`, a drill file with hits and
one with a routed slot, a minimal IPC-2581 document, a minimal ODB++ job zip and
a minimal project archive. They are inputs, not expected output, and are small
enough to commit.

When a run finds a new interesting input, copy it into `fuzz/seeds/<target>/`
only if it is small and exercises a construct the parser must keep accepting.
Crash inputs become a regression test in the crate, not a permanent seed: the
test explains the bug, the corpus entry does not.

## Crashes

`cargo fuzz` writes the failing input to `fuzz/artifacts/<target>/` and stops.
Reproduce and minimize:

```bash
cargo +nightly fuzz tmin gerber fuzz/artifacts/gerber/crash-<hash>
cargo +nightly fuzz run gerber fuzz/artifacts/gerber/crash-<hash> -- -runs=1
```

Then fix the parser, add a test with the minimized bytes, and delete the
artifact. `fuzz/artifacts/` is ignored.

## CI

`.github/workflows/ci.yml` has a `fuzz` job: nightly, `cargo-fuzz`, 50 000 runs
per target on every push and pull request. It is a smoke run, not a substitute
for a long local campaign before a release. The crate stays outside the
workspace and `cargo xtask check` does not build it: only the fuzz job runs these
targets, so a broken target shows up there rather than in the fast gate.
