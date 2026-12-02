#!/usr/bin/env bash
# Build the Windows x64 package on Linux.
#
#   packaging/windows/build.sh [--no-build]
#
# Outputs, all in dist/windows/:
#   Etcharion-<version>-x64-setup.exe       NSIS installer (7-Zip SFX fallback)
#   Etcharion-<version>-x64-portable.zip    the same program, no installer
#   staging/                                payload used by both
#
# Needs cargo-xwin, clang/lld (llvm-rc and llvm-cvtres), 7z and the MSVC target.
# The installer is compiled by makensis, either the system one or the portable
# NSIS compiler under wine; set MAKENSIS to its full path to skip the search.
# Only when neither compiler runs does the script build a self-extracting
# 7-Zip setup instead.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT"

VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# While the workspace version is the placeholder 0.0.1, the package is a
# development build: it is named after the stage the log counts, the same number
# the About window prints, and the file version stays numeric.
if [ "$VERSION" = "0.0.1" ]; then
    DEV_STAGE=$(sed -n 's/^| \(0\.0\.[0-9][0-9]*\) |.*/\1/p' docs/metrics-log.md | tail -1)
    if [ -n "$DEV_STAGE" ]; then
        VERSION="$DEV_STAGE-dev"
    fi
fi
FILE_VERSION=${VERSION%-dev}
VERSION_COMMA="${FILE_VERSION//./,},0"
# The README points at the source this binary came from: a tag for a release, a
# commit for a development build, because a tag with the stage number does not
# exist.
COMMIT=$(git rev-parse --short HEAD 2>/dev/null || echo unknown)
REPO=https://github.com/yumi_shiroma/etcharion
case "$VERSION" in
    *-dev) SOURCE_LINE="the source at commit $COMMIT at
$REPO/tree/$COMMIT" ;;
    *) SOURCE_LINE="the annotated tag v$VERSION at
$REPO/tree/v$VERSION" ;;
esac
TARGET=x86_64-pc-windows-msvc
OUT="$ROOT/dist/windows"
STAGE="$OUT/staging"
PORTABLE="$OUT/portable"
WORK="$OUT/.work"
SETUP="$OUT/Etcharion-$VERSION-x64-setup.exe"
NSIS="${MAKENSIS:-}"
SKIP_BUILD=0

for argument in "$@"; do
    case "$argument" in
        --no-build) SKIP_BUILD=1 ;;
        *) echo "unknown argument: $argument" >&2; exit 2 ;;
    esac
done

# Both payloads are rebuilt from scratch: a file left by an earlier layout
# would otherwise be zipped or installed as if this build produced it.
rm -rf "$STAGE" "$PORTABLE"
mkdir -p "$STAGE" "$PORTABLE" "$WORK"
rm -f "$SETUP"

if [ "$SKIP_BUILD" -eq 0 ]; then
    echo "== resources =="
    sed -e "s/@VERSION_COMMA@/$VERSION_COMMA/g" -e "s/@VERSION@/$VERSION/g" \
        packaging/windows/etcharion.rc > "$WORK/etcharion.rc"
    llvm-rc /fo "$WORK/etcharion.res" "$WORK/etcharion.rc"
    llvm-cvtres /machine:x64 /out:"$WORK/etcharion.obj" "$WORK/etcharion.res"

    echo "== cargo xwin build =="
    # RUSTFLAGS is exclusive: setting it here would hide the target rustflags
    # in .cargo/config.toml, so the static CRT flag is repeated on purpose.
    export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C link-arg=$WORK/etcharion.obj -C target-feature=+crt-static"
    cargo xwin build --release --target "$TARGET" -p etcharion-app
fi

# Cargo honours CARGO_TARGET_DIR; look for the exe where the build put it.
TARGET_DIR=${CARGO_TARGET_DIR:-"$ROOT/target"}
case "$TARGET_DIR" in
    /*) ;;
    *) TARGET_DIR="$ROOT/$TARGET_DIR" ;;
esac
EXE="$TARGET_DIR/$TARGET/release/etcharion-app.exe"
[ -f "$EXE" ] || { echo "missing $EXE" >&2; exit 1; }

# A clean Windows has no Visual C++ redistributable. Refuse to package an exe
# that still imports it, because the loader would kill the process before the
# interface (and before any log could be written).
OBJDUMP=${OBJDUMP:-}
if [ -z "$OBJDUMP" ]; then
    for candidate in llvm-objdump x86_64-w64-mingw32-objdump objdump; do
        if command -v "$candidate" >/dev/null 2>&1; then OBJDUMP=$candidate; break; fi
    done
fi
if [ -n "$OBJDUMP" ]; then
    if "$OBJDUMP" -p "$EXE" | grep -Eiq 'VCRUNTIME|MSVCP[0-9]+|api-ms-win-crt'; then
        echo "error: $EXE still imports the dynamic MSVC/UCRT runtime" >&2
        "$OBJDUMP" -p "$EXE" | grep -Ei 'DLL Name:.*(VCRUNTIME|MSVCP|api-ms-win-crt)' >&2 || true
        exit 1
    fi
else
    echo "warning: no objdump found; static CRT import check skipped" >&2
fi

echo "== payload =="
cp "$EXE" "$STAGE/Etcharion.exe"
sed -e "s/@VERSION@/$VERSION/g" -e "s|@SOURCE@|$SOURCE_LINE|g" \
        packaging/windows/README.txt > "$STAGE/README.txt"
sed "s/@VERSION@/$VERSION/g" packaging/windows/install.cmd > "$STAGE/install.cmd"
cp packaging/windows/uninstall.cmd "$STAGE/uninstall.cmd"
cp LICENSE "$STAGE/LICENSE"
cp THIRD-PARTY.md "$STAGE/THIRD-PARTY.md"
# cmd.exe is happiest with CRLF; the sources are stored with LF.
for file in README.txt install.cmd uninstall.cmd; do
    sed -i 's/\r$//; s/$/\r/' "$STAGE/$file"
done

# The portable payload is the same program, README and licence documents.
# install.cmd and uninstall.cmd belong to the installer only; the exe loads
# nothing beside itself, so leaving them out changes no runtime dependency.
cp "$STAGE/Etcharion.exe" "$PORTABLE/Etcharion.exe"
cp "$STAGE/README.txt" "$PORTABLE/README.txt"
cp "$STAGE/LICENSE" "$PORTABLE/LICENSE"
cp "$STAGE/THIRD-PARTY.md" "$PORTABLE/THIRD-PARTY.md"
for required in Etcharion.exe README.txt LICENSE THIRD-PARTY.md; do
    [ -f "$PORTABLE/$required" ] || { echo "portable payload lacks $required" >&2; exit 1; }
done

echo "== portable zip =="
rm -f "$OUT/Etcharion-$VERSION-x64-portable.zip"
( cd "$PORTABLE" && 7z a -tzip -mx=9 "$OUT/Etcharion-$VERSION-x64-portable.zip" \
    ./Etcharion.exe ./README.txt ./LICENSE ./THIRD-PARTY.md >/dev/null )

if [ -z "$NSIS" ]; then
    if command -v makensis >/dev/null 2>&1; then
        NSIS=$(command -v makensis)
    fi
fi

if [ -n "$NSIS" ]; then
    echo "== NSIS installer: $NSIS =="
    case "$NSIS" in
        *.exe)
            if ! ( cd packaging/windows \
                && WINEDEBUG=-all wine "$NSIS" -V2 "-DVERSION=$VERSION" "-DFILE_VERSION=$FILE_VERSION" etcharion.nsi ); then
                echo "NSIS under wine failed" >&2
                rm -f "$SETUP"
            fi
            ;;
        *)
            if ! ( cd packaging/windows && "$NSIS" -V2 "-DVERSION=$VERSION" "-DFILE_VERSION=$FILE_VERSION" etcharion.nsi ); then
                echo "NSIS failed" >&2
                rm -f "$SETUP"
            fi
            ;;
    esac
fi

if [ ! -f "$SETUP" ]; then
    echo "== NSIS did not produce $SETUP; falling back to a 7-Zip SFX =="
    SFX="${SEVENZIP_SFX:-}"
    if [ -z "$SFX" ]; then
        for candidate in \
            /usr/lib/7zip/7z.sfx /usr/lib/p7zip/7z.sfx \
            /usr/lib/7zip/7zCon.sfx /usr/lib/p7zip/7zCon.sfx; do
            [ -f "$candidate" ] && { SFX="$candidate"; break; }
        done
    fi
    if [ -z "$SFX" ]; then
        echo "== fetching the 7-Zip SFX module =="
        curl -fsSL -o "$WORK/7z-installer.exe" \
            https://github.com/ip7z/7zip/releases/download/26.06/7z2606-x64.exe
        7z e -y -o"$WORK/sfx" "$WORK/7z-installer.exe" 7z.sfx >/dev/null
        SFX="$WORK/sfx/7z.sfx"
    fi
    sed "s/@VERSION@/$VERSION/g" packaging/windows/sfx-config.txt > "$STAGE/config.txt"
    ( cd "$STAGE" && 7z a -sfx"$SFX" -mx=9 "$SETUP" \
        ./Etcharion.exe ./README.txt ./LICENSE ./THIRD-PARTY.md \
        ./install.cmd ./uninstall.cmd ./config.txt >/dev/null )
    rm -f "$STAGE/config.txt"
fi

echo
ls -l "$SETUP" "$OUT/Etcharion-$VERSION-x64-portable.zip"
