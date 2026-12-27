# Robustness and security queue

A file is untrusted input. Every reader in this program opens a file somebody
else produced, and a project archive is a zip written by a machine that may be
old, foreign or hostile. The rule: a bad file produces an error, never a panic,
never a hang, never a write outside the destination the user chose.

## Archives (`.etchio`, ODB++ jobs, icon packs)

- [x] **Path traversal.** An archive entry named `../../.bashrc` or an absolute
      path must not be written outside the extraction directory. Check every
      `zip`/`tar` extraction point; the entry name is validated against the
      destination, and a rejected entry is an error that names it.
- [x] **Entry limits.** A cap on entry count, uncompressed size per entry and
      total, and a decompression-ratio limit (a zip bomb), with a clear error.
      The icon pack and the project archive both. The caps are 4 096 entries,
      256 MiB per entry, 1 GiB in total and 200:1.
- [x] **Symlinks and duplicates.** A symlink entry is refused; a duplicated name
      is a defined outcome (first or last wins, said in the docs), not a race.
      The last entry of a name wins.
- [x] **Encrypted project container.** New `.etchio` files are a v7
      XChaCha20-Poly1305 container around the v6 payload, not a readable ZIP;
      the 256-bit file key is wrapped by a per-installation key outside project
      folders or, for a shared copy, by an Argon2id password slot (64 MiB,
      3 passes, bounded on read), and changed headers, ciphertext, truncation,
      wrong keys or wrong passwords are refused (0.0.1366–0.0.1367, ADR 0018).
      An optional installation recovery password adds a second password slot to
      normal saves, with only its Argon2id-derived wrapping key kept in
      `recovery.key` (ADR 0019); shared copies still carry only a password
      slot. An explicit `Save without password` / `--plain` / `--unprotected`
      writes a plain v6 ZIP copy for projects that need no protection (ADR
      0020); ordinary saves never do. Plain v6 files remain readable.

## JSON and text

- [x] **Depth and size limits.** `layout.json`, the aperture library, the
      recipe, the DFM profile and its waivers, the settings written by hand:
      a depth cap and a size cap before parsing, so a deep or huge document is
      an error rather than a stack overflow or a minute of work.
- [x] **Numbers.** `NaN`, `±inf`, values beyond the `Nm` range and negative
      sizes are rejected at the boundary, not clamped silently.
- [x] **Unknown keys** stay ignored (forward compatibility), but a known key with
      the wrong type is an error naming the key. The shared JSON reader prefixes
      a serde error with its key/index path, the profile store and library
      readers check container key types explicitly, and the books read through
      the same bounded reader (0.0.1344).

## Format readers

- [x] **Fuzz the rest.** `cargo-fuzz` covers `gerber`, `excellon`, `odbpp`,
      `ipc2581`, `project` and `dxf`, each with "no panic, no hang" as the
      property and 50 000 inputs in CI. A crash becomes a test with the
      minimised input. All six targets exist; the path-based `odbpp` and
      `project` targets use a per-process scratch file, the existing `fuzz` job
      runs each target, because `xtask` has no fuzz step, and the manual
      `fuzz-campaign` matrix lists the same six targets.
- [x] **Bounds before indexing.** A sweep for slicing and `as` casts on
      file-supplied values: `data[a..b]`, `bytes[0]`, `x as u32` on a negative.
      The pattern that fails is a panic inside a parser, which `unwrap` bans do
      not catch. The slices were already guarded by a found index or a checked
      length; the failures were `i64` arithmetic on file coordinates and counts
      that became allocations, and both now saturate or refuse (0.0.760).
- [x] **Limits that are honest.** Declared maximum counts (layers, objects,
      points, symbols) documented per format; a file above them is refused with
      its number, not truncated silently. `docs/formats/limits.md` records every
      cap and the path that enforces it (0.0.763); IPC-2581 has no count cap
      because its iterative event loop keeps work linear, and that is stated
      there. An Excellon `R#` above 1 024 was still clamped and is now an
      `ExcellonError::Limit`.

## Process

- [x] **Adversarial fixtures** in the test suite: empty file, truncated header,
      wrong unit, a coordinate at `i64::MIN`, a symbol with a negative size, a
      zip with an absolute path, JSON nested a thousand deep. Each asserts an
      `Err`, not a panic. The fixtures live with their reader (0.0.761); the two
      lenient format readers return `Ok` for a truncated header by contract, so
      those cases assert the `Result` and the surviving geometry.
- [x] **`cargo audit`/`cargo deny`** already run in the gate; keep the advisory
      ignore list to the five documented transitive entries; RUSTSEC-2026-0724 is the zbus 5 header robustness advisory, fixed only in zbus 6 which egui 0.36 does not use. `deny.toml` now
      fails on a yanked locked version: the lock refreshed the yanked
      `owned_ttf_parser`/`serde` patch releases to `ab_glyph 0.2.33`,
      `owned_ttf_parser 0.25.3` and `serde 1.0.230` (0.0.1345).
