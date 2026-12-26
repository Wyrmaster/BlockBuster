#!/usr/bin/env bash
# Regenerates packaging/flatpak/cargo-sources.json (vendored crates) from Cargo.lock (author: Stefan Pichler).
# Run after every change of Cargo.lock. Needs python3 with venv and network access.
set -euo pipefail

cd "$(dirname "$0")/.."

# Pinned for reproducible output: bump deliberately.
tools_commit="9d86d336a39b9af38b86f114b6ce5820fe260f91"
work="${BLOCKBUSTER_FLATPAK_WORK:-$HOME/.cache/blockbuster-flatpak}/generator"
mkdir -p "$work"
if [ ! -x "$work/venv/bin/python" ]; then
  python3 -m venv "$work/venv"
  "$work/venv/bin/pip" install --quiet aiohttp==3.14.5 tomlkit==0.15.3 PyYAML==6.0.5
fi
curl -sfL -o "$work/flatpak-cargo-generator.py" \
  https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/"$tools_commit"/cargo/flatpak-cargo-generator.py
"$work/venv/bin/python" "$work/flatpak-cargo-generator.py" Cargo.lock -o packaging/flatpak/cargo-sources.json
echo "Wrote packaging/flatpak/cargo-sources.json"
