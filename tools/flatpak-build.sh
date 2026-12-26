#!/usr/bin/env bash
# Builds the Flatpak and installs it for the current user (author: Stefan Pichler).
# Usage: tools/flatpak-build.sh [--bundle out.flatpak] [--version v1.2.3] [--branch master|stable] [--no-install]
# Needs flatpak-builder, the GNOME 51 Platform and Sdk, and the rust-stable SDK extension (26.08) from Flathub.
# Memory: the build runs with 2 jobs (FLATPAK_BUILDER_N_JOBS, also written into the manifest as CARGO_BUILD_JOBS); build dirs live under ~/.cache.
set -euo pipefail

cd "$(dirname "$0")/.."

manifest=packaging/flatpak/io.github.wyrmaster.BlockBuster.yml
work="${BLOCKBUSTER_FLATPAK_WORK:-$HOME/.cache/blockbuster-flatpak}"
bundle=""
version=""
branch="master"
install=1

while [ $# -gt 0 ]; do
  case "$1" in
    --bundle) bundle="$2"; shift 2 ;;
    --version) version="$2"; shift 2 ;;
    --branch) branch="$2"; shift 2 ;;
    --no-install) install=0; shift ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

if [ -z "$version" ]; then
  version="$(git describe --tags --abbrev=0 --match 'v[0-9]*.[0-9]*.[0-9]*' 2>/dev/null || echo 0.0.0-dev)"
fi

if ! [[ "$version" =~ ^v?[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9.]+)?$ ]]; then
  echo "invalid version: $version (expected v1.2.3)" >&2
  exit 2
fi

mkdir -p "$work"
# The version goes into a temporary copy of the manifest next to the original (relative sources keep working).
tmp_manifest="packaging/flatpak/.build-manifest.yml"
trap 'rm -f "$tmp_manifest"' EXIT
export FLATPAK_BUILDER_N_JOBS="${FLATPAK_BUILDER_N_JOBS:-2}"
sed -e "s|BLOCKBUSTER_VERSION: '0.0.0-dev'|BLOCKBUSTER_VERSION: '$version'|" \
  -e "s|CARGO_BUILD_JOBS: '2'|CARGO_BUILD_JOBS: '$FLATPAK_BUILDER_N_JOBS'|" \
  "$manifest" > "$tmp_manifest"

args=(
  --force-clean
  --user
  --install-deps-from=flathub
  --disable-rofiles-fuse
  --state-dir="$work/state"
  --default-branch="$branch"
  --repo="$work/repo"
)
if [ "$install" = 1 ]; then
  args+=(--install)
fi

flatpak-builder "${args[@]}" "$work/build" "$tmp_manifest"

if [ -n "$bundle" ]; then
  flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$work/repo" "$bundle" io.github.wyrmaster.BlockBuster "$branch"
fi

echo "Done. Run with: flatpak run io.github.wyrmaster.BlockBuster"
echo "Free the build cache with: rm -rf '$work'"
