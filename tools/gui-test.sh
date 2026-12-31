#!/usr/bin/env bash
# GUI test harness: runs a Python scenario against the real app inside a private headless mutter session. Keys,
# clicks, wheel and drags are injected through mutter's RemoteDesktop D-Bus API and screenshots come from its
# ScreenCast API (PipeWire), so nothing touches your desktop and nothing opens on it. Development only.
#
# Usage: tools/gui-test.sh [scenario.py] [screenshot dir]   (default: tools/gui-test/scenario.py, target/gui-test)
# Needs: mutter, pipewire, gst-launch-1.0 with pipewiresrc, ffmpeg, python3 with gi (PyGObject) and PIL, a debug or
# release build (RELEASE=1 for release). Run one at a time, and not while a benchmark uses the GPU.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
cd "$here/.."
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

# shellcheck source=tools/silent-audio.sh
source "$here/silent-audio.sh"

# A private runtime dir keeps this session's wayland socket and PipeWire apart from the real desktop. The real one
# is remembered so the clean-up can never be pointed at it.
REAL_XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
runtime="$(mktemp -d /tmp/gui-test.XXXXXX)"
chmod 700 "$runtime"
cleanup() {
  end_private_session "$runtime" || return 0
  remove_private_runtime "$runtime" || true
}
trap cleanup EXIT

export XDG_RUNTIME_DIR="$runtime"
# Whatever a scenario forgets to isolate still never reaches the real resume file, config or window state.
export XDG_DATA_HOME="$runtime/data" XDG_CONFIG_HOME="$runtime/config"
mkdir -p "$runtime/tmp"
unset DISPLAY WAYLAND_DISPLAY
start_silent_audio "$runtime" || exit 1

# TMPDIR inside the private runtime dir: the temp folders of the scenarios are deleted with it.
limit="${GUI_TEST_TIMEOUT:-180}"
status=0
TMPDIR="$runtime/tmp" BB_BINARY="$binary" BB_CLIP="$clip" BB_SHOTS="$shots" timeout "$limit" \
  dbus-run-session -- mutter --headless --wayland --no-x11 --virtual-monitor 1920x1080 -- \
  python3 -I -X utf8 "$scenario" || status=$?
if [[ "$status" -eq 124 ]]; then
  # A killed scenario prints no result line; say so. Slow scenarios (shortcuts ~455 s) need GUI_TEST_TIMEOUT=600.
  echo "TIMEOUT after $limit s: $scenario was killed (raise GUI_TEST_TIMEOUT)" >&2
fi
exit "$status"
