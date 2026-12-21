# AUR

`etcharion-bin/PKGBUILD` is the binary package recipe for the AUR. It expects
the release tarball produced by `packaging/linux/build.sh` and attached to the
GitHub release `v<version>`. Before uploading to AUR:

1. Build and attach the Linux tarball from a release tag.
2. Update `pkgver` and replace `sha256sums=('SKIP')` with the archive's
   `sha256sums`.
3. Run `makepkg --printsrcinfo > .SRCINFO` inside `etcharion-bin/`, then push
   the package directory to the AUR repository `etcharion-bin`.

The recipe is a normal binary package, so `makepkg` only installs the staged
`usr` tree; it does not rebuild Rust crates on the user's machine.
