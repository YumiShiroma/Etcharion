# 0020. Optional unprotected project copy

Status: accepted
Date: 2026-12-22

## Context

Ordinary saves are encrypted v7 containers wrapped by the installation key,
and the default shared copy has only a password slot. A project that does not
need protection still has to be shared: exporting Gerber or another production
format loses project edits, panel and stencil documents, while requiring a
password on every copy makes harmless sharing awkward. The owner asked for an
opt-in way to share an editable project without a password.

## Decision

Keep every ordinary save encrypted and every default shared copy
password-only, and add an explicit unprotected option:

- the share card has an unchecked `Save without password` checkbox; checking
  it hides the password fields and shows the plain-ZIP warning;
- `etcharion project share <file> -o <file> --plain` and
  `etcharion project write <source> -o <file> --unprotected` write the same
  copy headlessly;
- an unprotected copy is a plain v6 ZIP `.etchio` with the same manifest,
  source members, current board, panel and stencil documents; it opens by
  double-click and through the existing v6 reader, and requires neither the
  installation key nor a password;
- no new container version is needed, and existing encrypted files keep their
  slots and readers.

## Consequences

Users can share an editable project without a password when protection is not
needed, at the cost that the file is a readable ZIP and carries no encryption
or tamper protection. The option is never the default: `Ctrl+S`, normal writes
and `project share` without `--plain` stay encrypted. Documentation and the
share warning state this plainly.

## Files

- `crates/project/src/archive.rs`, `lib.rs` — `ArchiveSink` plain/encrypted
  writer and `write_board_with_documents_unprotected`.
- `crates/ui/src/windows/save.rs`, `files/write.rs` — the checkbox and worker.
- `crates/app/src/cli/project.rs` — `--plain` and `--unprotected`.
- `docs/formats/project.md`, `docs/help-guide.md` — behaviour and warning.
