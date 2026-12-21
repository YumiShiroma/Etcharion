# 0018. Encrypted project container (v7)

Status: accepted
Date: 2026-12-21

## Context

A v6 `.etchio` project is a ZIP archive. Opening it with `unzip`, `strings`,
`vim` or Notepad exposes `project.json`, the project title, layer names, the
original source member names under `gerbers/` and `drills/`, and every source
file verbatim. The owner asked for a file that behaves like a native project
document: double-click opens it in Etcharion, but it cannot be inspected as a
ZIP or read in a text editor, and its contents must be protected with strong
encryption.

The existing v6 format is also the Python oracle's interchange format. The
reader must keep opening v6 files so older projects and the frozen legacy
corpus continue to work.

## Decision

Write `.etchio` version 7 as an authenticated encrypted container around the v6
ZIP payload:

- The outer file is a 104-byte header, a sequence of XChaCha20-Poly1305 frames
  of at most 64 KiB of compressed ZIP bytes, and a terminal frame that carries
  the plaintext length. The header holds the format magic and version, a random
  192-bit wrap nonce, a random 16-byte chunk-nonce prefix and a random 256-bit
  file key wrapped by the installation key. It carries no title, member name,
  path or other project content.
- Every frame nonce is the random prefix plus the frame index (the terminal
  frame uses the reserved index `u64::MAX`); the whole header, frame index and
  frame length are authenticated as associated data. A changed header, a
  reordered or truncated frame, trailing bytes, a wrong key or a damaged file is
  refused with a `ProjectError::Archive`, never decoded best-effort.
- The v7 payload is the same v6 ZIP stream the old writer produced. The writer
  streams the ZIP through the encryptor and never writes a plaintext temporary
  file. The reader decrypts on demand through a seekable `Read + Seek` adapter,
  so the existing entry-name, symlink, size, ratio and manifest limits apply to
  the decrypted stream unchanged. Plain v6 ZIP files remain readable.
- The 256-bit file key is wrapped by one or more key slots (container version 2;
  version 1 with a single device slot is still read):
  - a per-installation device key kept outside project folders:
    `%APPDATA%\etcharion\project.key` on Windows and
    `$XDG_CONFIG_HOME/etcharion/project.key` (or
    `~/.config/etcharion/project.key`) elsewhere, created with owner-only
    permissions (`0600` on Unix);
  - a password slot deriving a 256-bit key with Argon2id (16-byte random salt,
    64 MiB, three passes, one lane), used by a shared copy so another
    installation can open it with only the password. The parameters are stored
    in the slot and bounded on read.
- Normal saves use the device slot. `File → Save a copy for sharing…` and
  `etcharion project share … --password-file` write a password-only copy; the
  recipient enters the password in the open prompt (or headless commands read
  `ETCHARION_PROJECT_PASSWORD_FILE`). A wrong or missing password is reported
  as `PasswordRequired` / `WrongPassword`; forgotten passwords are
  unrecoverable.
- New saves use v7. No automatic migration rewrites a v6 file; opening and
  saving it writes v7, while read-only commands leave it unchanged.

The cryptography uses the audited RustCrypto crates (`chacha20poly1305`,
`argon2` and `getrandom`), with fresh random file keys, wrap nonces and chunk
prefixes on every save. There is no home-grown cipher, password hash or key
derivation in this version.

## Consequences

Casual ZIP extraction, text search and Notepad inspection no longer reveal
anything about the board, its layer names or its sources. Tampering and
truncation are detected. A normal project is portable between Etcharion
installations together with `project.key`; a shared copy is portable with its
password and does not expose the installation key. If an attacker has the
user's whole account or machine, they can read an installation key file as
well and open normal saves without a password; shared copies still require the
password. Python-oracle interop remains for reading v6; new v7 files are not
interchangeable with the Python build.

## Files

- `crates/project/src/container.rs` — header, key wrap, chunked AEAD, readers,
  writers and tamper tests.
- `crates/project/src/key_store.rs` — installation key location, creation,
  permissions and corruption checks.
- `crates/project/src/archive.rs` — streaming encrypted ZIP writer.
- `crates/app/src/cli/project.rs` — `project share` and `--password-file`.
- `crates/ui/src/windows/save.rs`, `windows/unlock.rs` — share card and password prompt.
- `docs/formats/project.md`, `docs/formats/limits.md`, `docs/security-queue.md`.
