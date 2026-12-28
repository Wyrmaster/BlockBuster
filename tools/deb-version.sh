#!/usr/bin/env bash
# Prints the .deb version (major.minor.patch.build) from the git tag, or a changelog entry for it (author: Stefan Pichler).
# Usage: bash tools/deb-version.sh [--changelog]
# The tag comes from BLOCKBUSTER_VERSION (like build.rs) or `git describe`; the build number from BLOCKBUSTER_BUILD or
# GITHUB_RUN_NUMBER (CI run), else 0. The result is never written into the sources: debian/changelog is generated.
set -euo pipefail

cd "$(dirname "$0")/.."

tag="${BLOCKBUSTER_VERSION:-}"
if [ -z "$tag" ]; then
  tag="$(git describe --tags --abbrev=0 --match 'v[0-9]*.[0-9]*.[0-9]*' 2>/dev/null || true)"
fi
tag="${tag#v}"
if ! [[ "$tag" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "deb-version.sh: no version tag vX.Y.Z found (set BLOCKBUSTER_VERSION=X.Y.Z)" >&2
  exit 1
fi
build="${BLOCKBUSTER_BUILD:-${GITHUB_RUN_NUMBER:-0}}"
version="$tag.$build"

if [ "${1:-}" != "--changelog" ]; then
  echo "$version"
  exit 0
fi

maintainer="${BLOCKBUSTER_MAINTAINER:-Stefan Pichler <noreply@github.com>}"
date="$(LC_ALL=C date -u -R)"
cat <<LOG
blockbuster ($version) unstable; urgency=medium

  * Release $tag, build $build.

 -- $maintainer  $date
LOG
