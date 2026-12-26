#!/usr/bin/env bash
# GUI test harness: runs a Python scenario against the real app inside a private headless mutter session. Keys,
# clicks, wheel and drags are injected through mutter's RemoteDesktop D-Bus API and screenshots come from its
# ScreenCast API (PipeWire), so nothing touches your desktop and nothing opens on it. Development only.
#
# Usage: tools/gui-test.sh [scenario.py] [screenshot dir]   (default: tools/gui-test/scenario.py, target/gui-test)
# Needs: mutter, pipewire, gst-launch-1.0 with pipewiresrc, ffmpeg, python3 with gi (PyGObject) and PIL, a debug or
# release build (RELEASE=1 for release). Run one at a time, and not while a benchmark uses the GPU.
set -euo pipefail

cd "$(dirname "$0")/.."
scenario="${1:-tools/gui-test/scenario.py}"
shots="${2:-target/gui-test}"
binary="./target/debug/blockbuster"
[[ -n "${RELEASE:-}" ]] && binary="./target/release/blockbuster"



if pgrep -f '^[^ ]*blockbuster --bench' > /dev/null; then
  echo "a benchmark is running; not starting (it needs the GPU to itself)" >&2
  exit 3
fi

mkdir -p "$shots"
clip="$shots/clip.mp4"
if [[ ! -f "$clip" ]]; then
  # Eight 40 px tiles, white or black, hold the whole seconds as a binary number (left = lowest bit), so the position
  # can be read from a screenshot without OCR or any brightness calibration. 120 s, 320x180.
  ffmpeg -v error -y -f lavfi -i "color=c=black:s=320x180:r=25:d=120,geq=lum='if(gte(mod(floor(T/pow(2,floor(X/40))),2),1),235,16)':cb=128:cr=128" \
    -f lavfi -i "sine=f=440:d=120" -c:v libx264 -preset ultrafast -g 25 -pix_fmt yuv420p -c:a aac -shortest "$clip"
fi

# One run at a time: a second call waits for the first (the GPU and the single virtual monitor are shared).
exec 9> "${TMPDIR:-/tmp}/gui-test.lock"
flock 9

# A private runtime dir keeps this session's wayland socket and PipeWire apart from the real desktop.
runtime="$(mktemp -d /tmp/gui-test.XXXXXX)"
chmod 700 "$runtime"
cleanup() {
  [[ -n "${wp:-}" ]] && kill "$wp" 2> /dev/null || true
  [[ -n "${pw:-}" ]] && kill "$pw" 2> /dev/null || true
  # Whatever the private session left behind (portals, gvfs, ...) is found by its runtime dir and ended.
  for environ in /proc/[0-9]*/environ; do
    if tr "\\0" "\\n" 2> /dev/null < "$environ" | grep -qx "XDG_RUNTIME_DIR=$runtime"; then
      kill "$(basename "$(dirname "$environ")")" 2> /dev/null || true
    fi
  done
  sleep 1
  for mount in "$runtime"/gvfs "$runtime"/doc; do fusermount3 -uz "$mount" 2> /dev/null || true; done
  rm -rf "$runtime" 2> /dev/null || true
}
trap cleanup EXIT

export XDG_RUNTIME_DIR="$runtime"
# Whatever a scenario forgets to isolate still never reaches the real resume file, config or window state.
export XDG_DATA_HOME="$runtime/data" XDG_CONFIG_HOME="$runtime/config"
unset DISPLAY WAYLAND_DISPLAY
pipewire > "$runtime/pipewire.log" 2>&1 &
pw=$!
sleep 0.5
# Without a session manager nothing links the capture stream to gst's pipewiresrc.
wireplumber > "$runtime/wireplumber.log" 2>&1 &
wp=$!
sleep 1

BB_BINARY="$binary" BB_CLIP="$clip" BB_SHOTS="$shots" timeout "${GUI_TEST_TIMEOUT:-180}" \
  dbus-run-session -- mutter --headless --wayland --no-x11 --virtual-monitor 1920x1080 -- \
  python3 -I -X utf8 "$scenario"
