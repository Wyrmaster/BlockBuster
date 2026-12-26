#!/usr/bin/env bash
# Installs desktop file, icons and AppStream metainfo under a prefix (default /usr/local, Flatpak uses /app).
# Usage: bash tools/install-data.sh [prefix] [destdir]
set -euo pipefail

cd "$(dirname "$0")/.."

prefix="${1:-/usr/local}"
root="${2:-}${prefix}/share"

install -Dm644 data/io.github.wyrmaster.BlockBuster.desktop \
  "$root/applications/io.github.wyrmaster.BlockBuster.desktop"
install -Dm644 data/metainfo/io.github.wyrmaster.BlockBuster.metainfo.xml \
  "$root/metainfo/io.github.wyrmaster.BlockBuster.metainfo.xml"
install -Dm644 data/icons/hicolor/scalable/apps/io.github.wyrmaster.BlockBuster.svg \
  "$root/icons/hicolor/scalable/apps/io.github.wyrmaster.BlockBuster.svg"
install -Dm644 data/icons/hicolor/symbolic/apps/io.github.wyrmaster.BlockBuster-symbolic.svg \
  "$root/icons/hicolor/symbolic/apps/io.github.wyrmaster.BlockBuster-symbolic.svg"
