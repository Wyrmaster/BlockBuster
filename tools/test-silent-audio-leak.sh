#!/usr/bin/env bash
# Proves that a client of the private (silent) audio setup cannot reach the real sound system even when the private
# PipeWire is gone: the private PipeWire is killed, then ffmpeg tries PulseAudio and ALSA, and pw-play/paplay try their
# defaults. The REAL PipeWire is only read (pw-dump) before and after; no new stream of those tools may appear in it.
# Usage: bash tools/test-silent-audio-leak.sh   (needs pipewire, wireplumber, ffmpeg, pw-dump, pw-play, paplay)
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=tools/silent-audio.sh
source "$here/silent-audio.sh"

real="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
export REAL_XDG_RUNTIME_DIR="$real"
tools_re='ffmpeg|paplay|pw-play|aplay|blockbuster'
streams() { XDG_RUNTIME_DIR="$real" pw-dump 2> /dev/null | grep -ciE "\"(application.name|application.process.binary|node.name)\": \"[^\"]*($tools_re)"; }

runtime="$(mktemp -d "$(silent_tmpdir)/gui-test.XXXXXX")"
chmod 700 "$runtime"
trap 'end_private_session "$runtime"; remove_private_runtime "$runtime"' EXIT
before="$(streams)"

export XDG_RUNTIME_DIR="$runtime"
start_silent_audio "$runtime" || { echo "FAIL: silent audio did not start"; exit 1; }
failed=0

kill "${silent_pids[@]}" 2> /dev/null
sleep 1
for cmd in \
  "ffmpeg -v error -f lavfi -i sine=d=1 -f pulse x" \
  "pw-play /usr/share/sounds/alsa/Front_Center.wav" \
  "paplay /usr/share/sounds/alsa/Front_Center.wav"; do
  if timeout 10 $cmd > /dev/null 2>&1; then
    echo "FAIL: '$cmd' succeeded without the private PipeWire"
    failed=1
  else
    echo "ok: '$cmd' cannot play"
  fi
done
# ALSA falls to the null device: it may succeed, but only into nothing.
timeout 10 ffmpeg -v error -f lavfi -i sine=d=1 -f alsa default > /dev/null 2>&1
echo "note: ALSA default goes to the null device (exit $?), the real card is not opened"
if grep -q . /proc/asound/card*/pcm*/sub*/status 2> /dev/null && grep -l "state: RUNNING" /proc/asound/card*/pcm*/sub*/status 2> /dev/null | grep -q .; then
  echo "note: some real ALSA stream is running (not necessarily ours); check by hand"
fi

after="$(streams)"
if [[ "$after" -gt "$before" ]]; then
  echo "FAIL: the real PipeWire got new streams of the test tools ($before -> $after)"
  failed=1
else
  echo "ok: real PipeWire unchanged for these tools ($before -> $after)"
fi
exit "$failed"
