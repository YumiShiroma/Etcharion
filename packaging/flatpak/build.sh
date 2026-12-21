#!/usr/bin/env bash
# Build a Flatpak bundle from the source checkout.
# Needs flatpak, flatpak-builder, flathub and the freedesktop runtime/SDK:
#   flatpak install -y flathub org.freedesktop.Platform//24.08 org.freedesktop.Sdk//24.08 \
#       org.freedesktop.Sdk.Extension.rust-stable//24.08
set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$ROOT"
VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [ "$VERSION" = "0.0.1" ]; then
    DEV_STAGE=$(sed -n 's/^| \(0\.0\.[0-9][0-9]*\) |.*/\1/p' docs/metrics-log.md | tail -1)
    if [ -n "$DEV_STAGE" ]; then VERSION="$DEV_STAGE-dev"; fi
fi
OUT="$ROOT/dist/flatpak"
mkdir -p "$OUT"
flatpak-builder --force-clean --repo="$OUT/repo" "$OUT/build" \
    packaging/flatpak/io.github.yumi_shiroma.Etcharion.yml
flatpak build-bundle "$OUT/repo" "$OUT/Etcharion-${VERSION}-x86_64.flatpak" \
    io.github.yumi_shiroma.Etcharion
ls -lh "$OUT/Etcharion-${VERSION}-x86_64.flatpak"
