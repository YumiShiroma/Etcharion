# packaging

Build inputs for the installable packages. Nothing here is a build output: the
executables, archives and installers live in `dist/`, which is ignored by git.

| Path | What it is |
|---|---|
| `windows/build.sh` | cross-builds the Windows x64 exe, stages the payload, writes the portable zip and compiles the NSIS installer |
| `windows/etcharion.nsi` | NSIS installer: per-user install, Start Menu and desktop shortcuts, uninstall entry |
| `windows/etcharion.rc` | Windows resource script: executable icon and version block |
| `windows/README.txt` | the `README.txt` shipped in the package; `@VERSION@` is substituted by `build.sh` |
| `../LICENSE`, `../THIRD-PARTY.md` | the GPL text and the third-party notices staged into both payloads |
| `windows/install.cmd`, `windows/uninstall.cmd` | the self-extracting 7-Zip fallback when no NSIS compiler exists |
| `windows/sfx-config.txt` | configuration for that fallback |

## Windows

Prerequisites on the Linux build host: `cargo-xwin`, the
`x86_64-pc-windows-msvc` target, `clang`/`lld`, `llvm-rc`, `llvm-cvtres`, `7z`,
and an NSIS compiler (`/usr/bin/makensis` on this host, or the portable
`makensis.exe` under `wine`). No MSVC installation and no `sudo` are needed.

```bash
cargo install --locked cargo-xwin
rustup target add x86_64-pc-windows-msvc
packaging/windows/build.sh
```

Outputs:

```text
dist/windows/Etcharion-<version>-x64-setup.exe
dist/windows/Etcharion-<version>-x64-portable.zip
dist/windows/staging/                 payload: Etcharion.exe, README.txt, LICENSE,
                                      THIRD-PARTY.md, install.cmd, uninstall.cmd
```

`build.sh` renders the resource script with the workspace version, compiles it and
links the resulting object into the exe, so the icon and version strings are part
of `Etcharion.exe` itself. The version comes from `Cargo.toml`; the NSIS default
and the `@VERSION@`/`@VERSION_COMMA@` placeholders are only fallbacks/templates. The
NSIS script then uses `design/logo/icons/etcharion.ico` for the installer and
its uninstaller, and the embedded icon for both shortcuts.

The NSIS script contains no Unix paths and reads the payload through `File
/oname=...` from `staging/`, so it can be compiled on Windows later:

```bat
makensis /DVERSION=<version> packaging\windows\etcharion.nsi
```

`build.sh` prefers a native `makensis`, then the portable compiler under wine,
and only if neither produces a setup does it build a self-extracting 7-Zip
archive with `install.cmd` and `uninstall.cmd`. Set `MAKENSIS` to override the
compiler path and `SEVENZIP_SFX` to override the SFX module.

The package is not code-signed. Windows SmartScreen will warn on first run; the
owner has to choose "More info" then "Run anyway", or sign the setup with a
certificate before distributing it.
