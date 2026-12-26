#!/usr/bin/env bash
# Runs the seek benchmark (`blockbuster --bench-seek <file>`) in a private headless mutter session, so no window
# opens on your desktop, nothing can cover or lock the window (a covered or locked window gets no frame callbacks
# and every seek times out), and no D-Bus handoff to a running instance can happen. GPU rendering and nvdec work
# there; it uses the same GL path as the real window.
#
# Usage: tools/bench-seek.sh <media file> [extra blockbuster flags, e.g. --bench-limit-ms 350]
# Needs: mutter, dbus-run-session, a release build (cargo build --release). Exit code: 0 pass, 1 limit missed.
# Run one benchmark at a time and keep other GPU work off the machine, or the numbers are not comparable.
set -euo pipefail

cd "$(dirname "$0")/.."
file="${1:?usage: tools/bench-seek.sh <media file> [flags]}"
shift

# `env -u DISPLAY`: the app can only reach mutter's own Wayland display, never the real X display. The timeout
# signals the whole chain (dbus-run-session ends mutter and its children with it).
# Private XDG dirs, so the run never touches the real resume file or window state.
XDG_DATA_HOME="$(mktemp -d)" XDG_CONFIG_HOME="$(mktemp -d)"
export XDG_DATA_HOME XDG_CONFIG_HOME
# BENCH_CONFIG: optional config.json content for the run, e.g. '{"normalize_loudness":false}'.
if [ -n "${BENCH_CONFIG:-}" ]; then
  mkdir -p "$XDG_CONFIG_HOME/blockbuster"
  printf '%s' "$BENCH_CONFIG" > "$XDG_CONFIG_HOME/blockbuster/config.json"
fi
trap 'rm -rf "$XDG_DATA_HOME" "$XDG_CONFIG_HOME"' EXIT
timeout 1200 env -u DISPLAY dbus-run-session -- \
  mutter --headless --wayland --no-x11 --virtual-monitor 1920x1080 -- \
  env -u DISPLAY ./target/release/blockbuster --bench-seek "$file" "$@"
