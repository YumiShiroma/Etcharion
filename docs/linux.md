# Linux packages

Etcharion is a single native binary; the Linux packaging under `packaging/linux`
turns that binary and the shared desktop assets into the formats users install.
All of it is free to build and runs on the public GitHub `ubuntu-24.04` runner in
`.github/workflows/packages.yml`.

## Formats

| Format | Recipe | Artifact in `dist/linux/` |
| --- | --- | --- |
| Portable tarball | `packaging/linux/build.sh` | `etcharion-<version>-linux-x86_64.tar.gz` (root `/usr` tree) |
| Debian / Ubuntu | `packaging/linux/make_deb.py`, `build.sh` | `etcharion_<version>_amd64.deb` |
| Fedora / RHEL / openSUSE | `packaging/linux/etcharion.spec.in`, `build.sh` | `etcharion-<version>-1.<dist>.x86_64.rpm` |
| Arch / CachyOS | `packaging/linux/build.sh` (local), `packaging/aur/etcharion-bin/PKGBUILD` | `etcharion-<version>-1-x86_64.pkg.tar.zst` |
| AppImage | `packaging/linux/build.sh` | `Etcharion-<version>-x86_64.AppImage` |
| Flatpak | `packaging/flatpak/` | `Etcharion-<version>-x86_64.flatpak` |

The shared desktop metadata is `packaging/linux/io.github.yumi_shiroma.Etcharion.desktop`,
`io.github.yumi_shiroma.Etcharion.metainfo.xml` and the MIME definition
`io.github.yumi_shiroma.Etcharion.xml` (`application/x-etcharion-project` for
`*.etchio`); icons come from `design/logo/icons/mark-*.png`. Installed desktop
entries register `.etchio` so a double-click launches `etcharion <project>`.

## Local build

The script uses the existing `target/release/etcharion-app` with `--no-build`, or
builds it with `cargo build --release -p etcharion-app`:

```bash
sudo pacman -S --needed base-devel rpm flatpak flatpak-builder \
  desktop-file-utils appstream  # on Debian/Ubuntu: build-essential pkg-config
  # libxkbcommon-dev libwayland-dev libvulkan-dev libx11-dev rpm dpkg-dev
packaging/linux/build.sh
```

`build.sh` stages `usr/bin/etcharion`, the desktop entry, AppStream metadata,
icons and documentation, then writes the tarball, Debian package and AppImage.
It adds the Arch package when `makepkg` is present and the RPM when `rpmbuild`
is present; AppImage uses `appimagetool` from `PATH` or downloads the official
tool into `dist/linux/.tools/`. The RPM recipe stays usable on its own:

```bash
rpmbuild -bb --define "_topdir $PWD/dist/rpm" packaging/linux/etcharion.spec.in
```

with `@VERSION@`/`@FILE_VERSION@` substituted and the tarball in `SOURCES/`.
The Flatpak manifest is built with `packaging/flatpak/build.sh`; see
`packaging/flatpak/README.md` for the runtime packages and the working-tree
network caveat.

## AUR

`packaging/aur/etcharion-bin/PKGBUILD` is ready for the AUR binary package: it
downloads the release tarball and installs its `/usr` tree. After a GitHub
release, set `pkgver` and the real `sha256sums`, run
`makepkg --printsrcinfo > .SRCINFO` in that directory, and push it to the AUR
repository `etcharion-bin`. `packaging/aur/README.md` records the steps.

## Runtime

Linux uses wgpu's Vulkan backend (`crates/render/src/adapter.rs`). The desktop
packages recommend a Vulkan driver (`mesa-vulkan-drivers` on Debian/Ubuntu;
`vulkan-intel`, `vulkan-radeon` or `vulkan-nvidia` on Arch). The packages do
not bundle drivers; a machine without a Vulkan driver can still run the
headless CLI commands but cannot open the GPU window. Printing to a system
printer uses CUPS `lp`, as on macOS.

The desktop entry registers `application/x-etcharion-project` for `*.etchio`
(`MimeType=…`, `Exec=etcharion %f`), and the package installs the shared MIME
definition plus updates the desktop and MIME databases in its post-install
step. Double-clicking a project starts `etcharion <project>`, which opens the
interface on that archive.
