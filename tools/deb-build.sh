#!/usr/bin/env bash
# Builds the .deb for Debian 13 (author: Stefan Pichler).
#   bash tools/deb-build.sh         builds in a debian:trixie container with podman (build dir under ~/.cache)
#   bash tools/deb-build.sh --ci    builds in the current Debian 13 container/host (CI), no podman; needs root for apt
# The last line printed is the path of the .deb. Environment:
#   BLOCKBUSTER_DEB_WORK   work dir (default ~/.cache/blockbuster-deb): build tree, cargo and rustup caches, output
#   BLOCKBUSTER_RUST       Rust toolchain for the build (default 1.92.0): the pinned gtk-rs crates need rustc 1.92,
#                          Debian 13 ships 1.85, so the toolchain comes from Debian's rustup package
#   BLOCKBUSTER_BUILD      build number, the fourth part of the version (default: GITHUB_RUN_NUMBER or 0)
#   BLOCKBUSTER_JOBS       parallel compile jobs (default 2)
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
rust="${BLOCKBUSTER_RUST:-1.92.0}"
jobs="${BLOCKBUSTER_JOBS:-2}"
mode="${1:-}"

if [ "$mode" != "--ci" ]; then
  work="${BLOCKBUSTER_DEB_WORK:-$HOME/.cache/blockbuster-deb}"
  mkdir -p "$work"
  # The version is computed here, where git and the tags are; the container only sees a source copy.
  version="$(bash "$repo/tools/deb-version.sh")"
  podman run --rm \
    -v "$repo:/repo:ro,Z" -v "$work:/work:Z" \
    -e BLOCKBUSTER_DEB_WORK=/work -e BLOCKBUSTER_RUST="$rust" -e BLOCKBUSTER_JOBS="$jobs" \
    -e BLOCKBUSTER_VERSION="${version%.*}" -e BLOCKBUSTER_BUILD="${version##*.}" \
    docker.io/library/debian:trixie bash /repo/tools/deb-build.sh --ci
  ls "$work"/out/blockbuster_"${version}"_amd64.deb
  exit 0
fi

work="${BLOCKBUSTER_DEB_WORK:-$HOME/.cache/blockbuster-deb}"
export DEBIAN_FRONTEND=noninteractive
git config --global --add safe.directory "*" || true
apt-get update -qq
apt-get install -y -qq --no-install-recommends \
  build-essential debhelper devscripts dpkg-dev pkg-config ca-certificates git rustup \
  libgtk-4-dev libadwaita-1-dev libmpv-dev >/dev/null

export RUSTUP_HOME="$work/rustup" CARGO_HOME="$work/cargo"
rustup toolchain install "$rust" --profile minimal >/dev/null 2>&1 || rustup toolchain install "$rust" --profile minimal
export PATH="$RUSTUP_HOME/toolchains/$rust-x86_64-unknown-linux-gnu/bin:$PATH"
rustc --version

version="$(cd "$repo" && bash tools/deb-version.sh)"
tree="$work/build/blockbuster-$version"
rm -rf "$work/build"
mkdir -p "$tree" "$work/out"
(cd "$repo" && tar --exclude=./target --exclude=./.git --exclude=./vendor --exclude=./testmedia \
  --exclude=./.flatpak-builder --exclude=./build-dir --exclude=./.idea -cf - .) | tar -xf - -C "$tree"
cd "$tree"
cp -r packaging/debian debian
# Some file systems report every file as executable; debhelper treats an executable config file as a script.
find debian -type f -exec chmod 644 {} +
chmod 755 debian/rules debian/blockbuster.postinst debian/blockbuster.postrm
(cd "$repo" && bash tools/deb-version.sh --changelog) > debian/changelog

# Offline build: all crates of Cargo.lock go to vendor/ (the only step that needs the network).
cargo vendor --locked vendor >/dev/null

DEB_BUILD_OPTIONS="parallel=$jobs nocheck" dpkg-buildpackage -us -uc -b -d
cp "$work/build/blockbuster_${version}_amd64.deb" "$work/out/"
echo "$work/out/blockbuster_${version}_amd64.deb"
