#!/usr/bin/env bash
# Tests ONLY `private_runtime_ok` of tools/silent-audio.sh (the guard in front of every kill, unmount and delete of the
# headless tools). It never calls end_private_session or remove_private_runtime. Usage: bash tools/test-silent-audio-guard.sh
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=tools/silent-audio.sh
source "$here/silent-audio.sh"

uid="$(id -u)"
failed=0
work="$(mktemp -d "${TMPDIR:-/tmp}/guard-test.XXXXXX")"
good="$(mktemp -d /tmp/gui-test.XXXXXX)"
cleanup() {
  [[ -L "$work/link" ]] && rm -f -- "$work/link"
  rmdir -- "$good" "$work/gui-test.sub" "$work/tmpbase" "$work" 2> /dev/null || true
}
trap cleanup EXIT

reject() {
  if private_runtime_ok "$1"; then
    echo "FAIL: accepted [$1] ($2)"
    failed=1
  else
    echo "ok: rejects $2"
  fi
}

accept() {
  if private_runtime_ok "$1"; then
    echo "ok: accepts $2"
  else
    echo "FAIL: rejected [$1] ($2)"
    failed=1
  fi
}

mkdir -p -- "$work/gui-test.sub"
ln -s "/run/user/$uid" "/tmp/gui-test.link.$$" 2> /dev/null && link="/tmp/gui-test.link.$$" || link=""
reject "" "empty"
reject "/" "root"
reject "/run/user/$uid" "the real runtime dir"
reject "/tmp" "/tmp"
reject "$HOME" "home"
reject "/tmp/gui-test.x/../../run/user/$uid" "dot-dot escape"
reject "/tmp/gui-test.x/.." "trailing dot-dot"
reject "/tmp/gui-test. x" "a space"
reject "/tmp/gui-test.*" "a glob"
reject "/tmp/gui-test.[a-z]" "regex characters"
reject "/tmp/gui-test.nonexistent" "a missing directory"
reject "/tmp/other.abc" "another prefix"
reject "/tmp/gui-test." "an empty suffix"
reject "$work/gui-test.sub" "a prefixed dir that is not directly below the temp dir"
reject "$good/x" "a nested path"
if [[ -n "$link" ]]; then
  reject "$link" "a symlink to the real runtime dir"
  rm -f -- "$link"
fi
reject "$good/" "a trailing slash"
reject "/tmp//${good#/tmp/}" "a double slash"
reject "/proc/1" "a directory owned by someone else"
REAL_XDG_RUNTIME_DIR="$good" reject "$good" "the caller's real runtime dir"
accept "$good" "a fresh mktemp -d /tmp/gui-test.XXXXXX dir"
bench="$(mktemp -d /tmp/bench-seek.XXXXXX)"
amd="$(mktemp -d /tmp/amd-headless.XXXXXX)"
accept "$bench" "a bench-seek.* dir"
accept "$amd" "an amd-headless.* dir"
rmdir -- "$bench" "$amd"
mkdir -p -- "$work/tmpbase"
custom="$(mktemp -d "$work/tmpbase/gui-test.XXXXXX")"
TMPDIR="$work/tmpbase" accept "$custom" "a dir below a custom TMPDIR"
TMPDIR="$work/tmpbase/" accept "$custom" "a dir below a TMPDIR with a trailing slash"
reject "$custom" "a dir below a custom TMPDIR when TMPDIR is not set"
rmdir -- "$custom" "$work/tmpbase"
rmdir -- "$work/gui-test.sub"

# The real runtime dir is rejected also when REAL_XDG_RUNTIME_DIR is not exported at all.
unset REAL_XDG_RUNTIME_DIR
reject "/run/user/$uid" "the real runtime dir with REAL_XDG_RUNTIME_DIR unset"

# mounts_under against a fake mountinfo file: only mounts below the root, deepest first, octal escapes decoded.
fake="$work/mountinfo"
cat > "$fake" <<'INFO'
1 0 0:1 / /tmp/gui-test.abc rw - tmpfs x rw
2 1 0:2 / /tmp/gui-test.abc/doc rw - fuse.portal portal rw
3 1 0:3 / /tmp/gui-test.abc/with\040space/deep rw - tmpfs x rw
4 1 0:4 / /tmp/gui-test.abcd/other rw - tmpfs x rw
5 1 0:5 / /tmp/gui-test.abc/back\134slash rw - tmpfs x rw
INFO
got="$(mounts_under /tmp/gui-test.abc "$fake")"
want="$(printf '%s\n' '/tmp/gui-test.abc/with space/deep' '/tmp/gui-test.abc/doc' '/tmp/gui-test.abc/back\slash')"
if [[ "$got" == "$want" ]]; then
  echo "ok: mounts_under decodes escapes and ignores siblings"
else
  echo "FAIL: mounts_under gave:"; echo "$got"; failed=1
fi
rm -f -- "$fake"

exit "$failed"
