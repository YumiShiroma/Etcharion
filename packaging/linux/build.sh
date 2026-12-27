#!/usr/bin/env bash
# Build the Linux x86_64 packages on any Linux host.
#
#   packaging/linux/build.sh [--no-build]
#
# Output, in dist/linux/:
#   etcharion-<file-version>-linux-x86_64.tar.gz   staged /usr tree
#   etcharion_<version>_amd64.deb                  Debian/Ubuntu package
#   Etcharion-<version>-x86_64.AppImage            self-contained AppImage
#   etcharion-<file-version>-1-x86_64.pkg.tar.zst  Arch package (when makepkg exists)
#   etcharion-<file-version>-1.<dist>.x86_64.rpm   RPM (when rpmbuild exists)
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT"

VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [ "$VERSION" = "0.0.1" ]; then
    DEV_STAGE=$(sed -n 's/^| \(0\.0\.[0-9][0-9]*\) |.*/\1/p' docs/metrics-log.md | tail -1)
    if [ -n "$DEV_STAGE" ]; then VERSION="$DEV_STAGE-dev"; fi
fi
FILE_VERSION=${VERSION%-dev}
# Debian keeps the full version; Arch and RPM split 0.1.2-2712 into version
# 0.1.2 and release 2712 because their version fields reject a hyphen.
PKG_VERSION=${FILE_VERSION%%-*}
PKG_RELEASE=1
case "$FILE_VERSION" in *-*) PKG_RELEASE=${FILE_VERSION#*-} ;; esac
ARCH=x86_64
OUT="$ROOT/dist/linux"
WORK="$OUT/.work"
STAGE="$WORK/root"
SKIP_BUILD=0
for argument in "$@"; do
    case "$argument" in
        --no-build) SKIP_BUILD=1 ;;
        *) echo "unknown argument: $argument" >&2; exit 2 ;;
    esac
done

rm -rf "$OUT/etcharion-"* "$OUT/Etcharion-"* "$OUT"/etcharion_*.deb "$STAGE"
mkdir -p "$STAGE/usr/bin" "$STAGE/usr/share/applications" "$STAGE/usr/share/metainfo" \
    "$STAGE/usr/share/doc/etcharion" "$STAGE/usr/share/icons/hicolor"

if [ "$SKIP_BUILD" -eq 0 ]; then
    cargo build --release -p etcharion-app -p etcharion-update
fi
EXE="${CARGO_TARGET_DIR:-$ROOT/target}/release/etcharion-app"
UPDATE_EXE="${CARGO_TARGET_DIR:-$ROOT/target}/release/etcharion-update-check"
[ -f "$EXE" ] || { echo "missing $EXE" >&2; exit 1; }
[ -f "$UPDATE_EXE" ] || { echo "missing $UPDATE_EXE" >&2; exit 1; }

echo "== staging =="
install -Dm755 "$EXE" "$STAGE/usr/bin/etcharion"
install -Dm755 "$UPDATE_EXE" "$STAGE/usr/bin/etcharion-update-check"
install -Dm644 packaging/linux/io.github.yumi_shiroma.Etcharion.desktop \
    "$STAGE/usr/share/applications/io.github.yumi_shiroma.Etcharion.desktop"
install -Dm644 packaging/linux/io.github.yumi_shiroma.Etcharion.metainfo.xml \
    "$STAGE/usr/share/metainfo/io.github.yumi_shiroma.Etcharion.metainfo.xml"
install -Dm644 packaging/linux/io.github.yumi_shiroma.Etcharion.xml \
    "$STAGE/usr/share/mime/packages/io.github.yumi_shiroma.Etcharion.xml"
for size in 16 24 32 48 64 128 256 512; do
    install -Dm644 "design/logo/icons/mark-${size}.png" \
        "$STAGE/usr/share/icons/hicolor/${size}x${size}/apps/io.github.yumi_shiroma.Etcharion.png"
done
install -Dm644 README.md "$STAGE/usr/share/doc/etcharion/README.md"
install -Dm644 LICENSE "$STAGE/usr/share/doc/etcharion/LICENSE"
install -Dm644 THIRD-PARTY.md "$STAGE/usr/share/doc/etcharion/THIRD-PARTY.md"

TAR="$OUT/etcharion-${FILE_VERSION}-linux-x86_64.tar.gz"
tar --sort=name --owner=0 --group=0 --numeric-owner -czf "$TAR" -C "$STAGE" usr
echo "tar: $TAR"

echo "== deb =="
CONTROL=$(printf '%s\n' \
    "Package: etcharion" \
    "Version: $VERSION" \
    "Section: graphics" \
    "Priority: optional" \
    "Architecture: amd64" \
    "Installed-Size: $(du -sk "$STAGE" | cut -f1)" \
    "Maintainer: Etcharion <yumi_shiroma@users.noreply.github.com>" \
    "Depends: libc6 (>= 2.35), libgcc-s1, libxkbcommon0, libwayland-client0, libx11-6, libvulkan1" \
    "Recommends: mesa-vulkan-drivers | vulkan-icd, curl" \
    "Description: PCB CAM/DFM workstation for Gerber, ODB++, IPC-2581 and DXF" \
    " Etcharion opens fabrication artwork from Gerber, Excellon, ODB++," \
    " IPC-2581 and DXF, draws the board, extracts connectivity and checks" \
    " manufacturability rules, and exports production files.")
POSTINST=$(cat <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database /usr/share/mime || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
exit 0
EOF
)
DEB="$OUT/etcharion_${VERSION}_amd64.deb"
python3 packaging/linux/make_deb.py "$STAGE" "$CONTROL" "$POSTINST" "$DEB"
echo "deb: $DEB"

echo "== AppImage =="
APPDIR="$WORK/AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR"
cp -a "$STAGE/usr" "$APPDIR/usr"
cp packaging/linux/io.github.yumi_shiroma.Etcharion.desktop \
    "$APPDIR/io.github.yumi_shiroma.Etcharion.desktop"
cp design/logo/icons/mark-256.png "$APPDIR/io.github.yumi_shiroma.Etcharion.png"
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec "$HERE/usr/bin/etcharion" "$@"
EOF
chmod +x "$APPDIR/AppRun"
APPIMAGE_TOOL=${APPIMAGETOOL:-}
if [ -z "$APPIMAGE_TOOL" ] && command -v appimagetool >/dev/null 2>&1; then
    APPIMAGE_TOOL=$(command -v appimagetool)
fi
if [ -z "$APPIMAGE_TOOL" ]; then
    APPIMAGE_TOOL="$OUT/.tools/appimagetool-x86_64.AppImage"
    if [ ! -x "$APPIMAGE_TOOL" ]; then
        mkdir -p "$(dirname "$APPIMAGE_TOOL")"
        curl -fsSL -o "$APPIMAGE_TOOL" \
            https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage \
            && chmod +x "$APPIMAGE_TOOL"
    fi
fi
if [ -x "$APPIMAGE_TOOL" ]; then
    APPIMAGE="$OUT/Etcharion-${VERSION}-x86_64.AppImage"
    rm -f "$APPIMAGE"
    ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGE_TOOL" --no-appstream "$APPDIR" "$APPIMAGE" >/dev/null
    echo "AppImage: $APPIMAGE"
else
    echo "AppImage tool is unavailable; skipped" >&2
fi

echo "== RPM =="
if command -v rpmbuild >/dev/null 2>&1; then
    RPMTOP="$WORK/rpm"
    rm -rf "$RPMTOP"
    mkdir -p "$RPMTOP"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
    cp "$TAR" "$RPMTOP/SOURCES/"
    sed -e "s/@VERSION@/$VERSION/g" -e "s/@FILE_VERSION@/$FILE_VERSION/g" \
        -e "s/@PKG_VERSION@/$PKG_VERSION/g" -e "s/@PKG_RELEASE@/$PKG_RELEASE/g" \
        packaging/linux/etcharion.spec.in > "$RPMTOP/SPECS/etcharion.spec"
    rpmbuild --define "_topdir $RPMTOP" -bb --quiet "$RPMTOP/SPECS/etcharion.spec"
    find "$RPMTOP/RPMS" -name '*.rpm' -exec cp -t "$OUT/" {} +
    echo "RPM built in $OUT"
else
    echo "rpmbuild is unavailable; RPM recipe stays in packaging/linux/etcharion.spec.in" >&2
fi

echo "== Arch =="
if command -v makepkg >/dev/null 2>&1; then
    ARCHDIR="$WORK/arch"
    rm -rf "$ARCHDIR"
    mkdir -p "$ARCHDIR"
    cp "$TAR" "$ARCHDIR/"
    SUM=$(sha256sum "$TAR" | cut -d' ' -f1)
    cat > "$ARCHDIR/PKGBUILD" <<EOF
pkgname=etcharion
pkgver=$PKG_VERSION
pkgrel=$PKG_RELEASE
pkgdesc="PCB CAM/DFM workstation for Gerber, ODB++, IPC-2581 and DXF"
arch=('x86_64')
url="https://github.com/YumiShiroma/Etcharion"
license=('GPL-3.0-or-later')
depends=('glibc' 'gcc-libs' 'libxkbcommon' 'libx11' 'wayland' 'vulkan-icd-loader')
source=("etcharion-$FILE_VERSION-linux-x86_64.tar.gz")
sha256sums=('$SUM')
package() {
  cp -a "\${srcdir}/usr" "\${pkgdir}/"
}
EOF
    (cd "$ARCHDIR" && makepkg --noconfirm --nodeps >/dev/null)
    cp "$ARCHDIR"/etcharion-"$PKG_VERSION"-"$PKG_RELEASE"-x86_64.pkg.tar.zst \
        "$OUT/etcharion-${FILE_VERSION}-x86_64.pkg.tar.zst"
    echo "Arch: $OUT/etcharion-${FILE_VERSION}-x86_64.pkg.tar.zst"
else
    echo "makepkg is unavailable; Arch/AUR recipes stay in packaging/aur" >&2
fi

echo
ls -lh "$OUT"/Etcharion-* "$OUT"/etcharion*
