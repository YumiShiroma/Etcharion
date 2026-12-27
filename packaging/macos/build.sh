#!/usr/bin/env bash
# Build the macOS .app bundle, zip and dmg. Run on macOS (Apple Silicon or Intel).
#
#   packaging/macos/build.sh [--no-build]
#
# Output, in dist/macos/:
#   Etcharion-<version>-macos-arm64.zip
#   Etcharion-<version>-macos-arm64.dmg
#   Etcharion.app/ (staging bundle)
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT"

VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [ "$VERSION" = "0.0.1" ]; then
    DEV_STAGE=$(sed -n 's/^| \(0\.0\.[0-9][0-9]*\) |.*/\1/p' docs/metrics-log.md | tail -1)
    if [ -n "$DEV_STAGE" ]; then VERSION="$DEV_STAGE-dev"; fi
fi
FILE_VERSION=${VERSION%-dev}
TARGET=${TARGET:-$(rustc -vV | sed -n 's/^host: //p')}
export MACOSX_DEPLOYMENT_TARGET=${MACOSX_DEPLOYMENT_TARGET:-12.0}
case "$TARGET" in
    aarch64-apple-darwin) ARCH=arm64 ;;
    x86_64-apple-darwin) ARCH=x64 ;;
    *) echo "unsupported target: $TARGET (expected aarch64-apple-darwin or x86_64-apple-darwin)" >&2; exit 2 ;;
esac
SKIP_BUILD=0
for argument in "$@"; do
    case "$argument" in
        --no-build) SKIP_BUILD=1 ;;
        *) echo "unknown argument: $argument" >&2; exit 2 ;;
    esac
done

OUT="$ROOT/dist/macos"
WORK="$OUT/.work"
APP="$OUT/Etcharion.app"
TARGET_DIR=${CARGO_TARGET_DIR:-"$ROOT/target"}
EXE="$TARGET_DIR/$TARGET/release/etcharion-app"
if [ "$SKIP_BUILD" -eq 0 ]; then
    echo "== cargo build =="
    cargo build --release --target "$TARGET" -p etcharion-app -p etcharion-update
fi
[ -f "$EXE" ] || { echo "missing $EXE" >&2; exit 1; }
UPDATE_EXE="$TARGET_DIR/$TARGET/release/etcharion-update-check"
[ -f "$UPDATE_EXE" ] || { echo "missing $UPDATE_EXE" >&2; exit 1; }

rm -rf "$APP" "$WORK" "$OUT/Etcharion-${VERSION}-macos-${ARCH}.zip" \
    "$OUT/Etcharion-${VERSION}-macos-${ARCH}.dmg"
mkdir -p "$WORK" "$APP/Contents/MacOS" "$APP/Contents/Resources"

echo "== icon =="
ICONSET="$WORK/AppIcon.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" design/logo/icons/mark-512.png --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" design/logo/icons/mark-512.png --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"

echo "== bundle =="
install -m 755 "$EXE" "$APP/Contents/MacOS/Etcharion"
install -m 755 "$UPDATE_EXE" "$APP/Contents/MacOS/etcharion-update-check"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@FILE_VERSION@/$FILE_VERSION/g" \
    packaging/macos/Info.plist > "$APP/Contents/Info.plist"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@COMMIT@/$(git rev-parse --short HEAD 2>/dev/null || echo unknown)/g" \
    packaging/macos/README.txt > "$APP/Contents/Resources/README.txt"
cp LICENSE THIRD-PARTY.md "$APP/Contents/Resources/"
if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - "$APP"
fi

ZIP="$OUT/Etcharion-${VERSION}-macos-${ARCH}.zip"
ditto -c -k --keepParent "$APP" "$ZIP"
DMG_SRC="$WORK/dmg"
mkdir -p "$DMG_SRC"
cp -a "$APP" "$DMG_SRC/Etcharion.app"
ln -s /Applications "$DMG_SRC/Applications"
DMG="$OUT/Etcharion-${VERSION}-macos-${ARCH}.dmg"
if command -v hdiutil >/dev/null 2>&1; then
    hdiutil create -volname "Etcharion $VERSION" -srcfolder "$DMG_SRC" -ov -format UDZO "$DMG" >/dev/null
fi
ls -lh "$ZIP" ${DMG:+"$DMG"}
