# 0019. Recovery password slot for ordinary saves

Status: accepted
Date: 2026-12-22

## Context

The v7 container wraps each save's random file key with the user's
installation key in `%APPDATA%\etcharion\project.key` or
`$XDG_CONFIG_HOME/etcharion/project.key`. Updating Etcharion keeps that file,
so ordinary updates open old projects without any change: the key is outside
the program folder and is never regenerated while it exists. Losing the
configuration folder, moving a project to another PC without that file, or
losing a reinstall of the OS still makes every device-key project unreadable.

Shared copies already carry an Argon2id password slot, but normal saves carried
only the device-key slot.

## Decision

Add an optional installation-wide recovery password:

- The user sets it from `Preferences → Files → Recovery password` or
  `etcharion project recovery set --password-file <file>`.
- The password itself is not stored. On set, the installation derives a
  256-bit Argon2id key with a random 16-byte salt and the default parameters
  (64 MiB, 3 passes, 1 lane), and stores the derived wrapping key, salt and
  parameters in `recovery.key` beside `project.key`, with owner-only
  permissions (`0600` on Unix) and atomic replacement.
- Every ordinary save while `recovery.key` exists writes two key slots around
  the fresh random file key: the device-key slot and a password slot made from
  the stored derived key. The salt and KDF parameters travel in the file, so
  another installation opens the file with the password alone; no new
  container version is needed because container v2 already allows multiple
  slots. Shared copies keep only their own password slot.
- Setting, changing or removing the recovery password re-saves the open project
  so it matches at once. Other already-existing files keep their previous slot
  until opened and saved again. Removing the recovery password deletes
  `recovery.key` and stops adding the slot.
- Opening a two-slot file first tries the device key; when it is absent or
  different, the existing password prompt opens the file by the recovery
  password. Saving on that installation creates a fresh device key. Setting
  the same recovery password there recreates a sidecar if it is wanted for
  later saves.

## Consequences

Ordinary saves no longer depend on a single irreplaceable file: a project
written with a recovery password can be opened on another PC or after a
configuration reset, and sharing `project.key` is no longer the only recovery
route. The recovery password is still unrecoverable if forgotten. The sidecar
is a secret equivalent to the installation key for files written with it:
anyone who has both `recovery.key` and the `.etchio` file can open it without
typing the password, exactly as `project.key` already opens ordinary saves;
this protects against loss and portability, not against a compromised account.
Existing files remain readable and the v6 legacy format is unchanged.

## Files

- `crates/project/src/container.rs` — `RecoveryKey`, multi-slot writer and
  password-slot tests.
- `crates/project/src/key_store.rs` — `recovery.key` sidecar storage and tests.
- `crates/project/src/archive.rs`, `lib.rs` — automatic slot on ordinary saves,
  public recovery-password functions.
- `crates/app/src/cli/project.rs` — `project recovery status|set|clear`.
- `crates/ui/src/preferences/files.rs` — the Recovery password card in
  `Preferences → Files` with aligned fields and Set/Change/Remove actions.
- `docs/formats/project.md`, `docs/help-guide.md` — behaviour and instructions.
