# packaging

Build inputs for the installable packages. Nothing here is a build output: the
executables, archives and installers live in `dist/`, which is ignored by git.

| Path | What it is |
| --- | --- |
| `linux/build.sh` | stages the Linux `/usr` tree and builds tar.gz, deb, AppImage, and local Arch/RPM packages when the tools exist |
| `linux/make_deb.py` | dependency-free Debian package builder used when `dpkg-deb` is absent |
| `linux/etcharion.spec.in` | RPM spec template for Fedora/RHEL/openSUSE |
| `linux/io.github.yumi_shiroma.Etcharion.desktop`, `*.metainfo.xml`, `*.xml` | shared desktop entry, AppStream metadata and `.etchio` MIME definition |
| `aur/etcharion-bin/PKGBUILD` | AUR binary-package recipe; steps in `aur/README.md` |
| `flatpak/` | Flatpak manifest and bundle script for `io.github.yumi_shiroma.Etcharion` |
| `macos/build.sh` | builds the arm64 `.app`, zip and dmg on macOS; `Info.plist` and `README.txt` are its templates |
| `windows/build.sh` | cross-builds the Windows x64 exe, stages the payload and compiles the NSIS installer |
| `windows/etcharion.nsi` | NSIS installer: per-user install, Start Menu and desktop shortcuts, uninstall entry |
| `windows/etcharion.rc` | Windows resource script: executable icon and version block |
| `windows/README.txt` | the `README.txt` shipped in the package; `@VERSION@` is substituted by `build.sh` |
| `../LICENSE`, `../THIRD-PARTY.md` | the GPL text and the third-party notices staged into the payload |
| `windows/install.cmd`, `windows/uninstall.cmd` | the self-extracting 7-Zip fallback when no NSIS compiler exists |
| `windows/sfx-config.txt` | configuration for that fallback |

## Linux, macOS and Flatpak

- **Linux:** `packaging/linux/build.sh [--no-build]` writes tar.gz, `.deb` and
  AppImage to `dist/linux/`, plus Arch `.pkg.tar.zst` and RPM when `makepkg` and
  `rpmbuild` are installed. See [docs/linux.md](../docs/linux.md).
- **AUR:** `packaging/aur/etcharion-bin/` holds the PKGBUILD and upload steps.
- **Flatpak:** `packaging/flatpak/build.sh` builds the `.flatpak` bundle from the
  source checkout; see `packaging/flatpak/README.md`.
- **macOS:** run `packaging/macos/build.sh` on macOS with Xcode command-line
  tools to produce `Etcharion-<version>-macos-arm64.zip` and `.dmg` in
  `dist/macos/`. The free `macos-15-intel` GitHub runner in
  `.github/workflows/packages.yml` does the same; see [docs/macos.md](../docs/macos.md).
- **All platforms:** `.github/workflows/packages.yml` is a manual workflow that
  uploads Linux packages, the Flatpak bundle, the macOS arm64 zip/dmg and the
  Windows setup exe.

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
dist/windows/staging/                 payload: Etcharion.exe, README.txt, LICENSE,
                                      THIRD-PARTY.md, install.cmd, uninstall.cmd
```

Only the installer is built; there is no portable zip target.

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
