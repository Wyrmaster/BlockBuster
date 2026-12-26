#!/usr/bin/env bash
# Runs the seek benchmark on the AMD iGPU only, in a private headless mutter session, silent. Development only.
#
# Usage: tools/amd-headless.sh [--flatpak] <media file> [extra blockbuster flags, e.g. --bench-limit-ms 350]
#
# Mutter has no switch for the primary GPU in headless mode, so every NVIDIA node is hidden in a bubblewrap mount
# namespace around mutter and the app (renderD129, card2 and /dev/nvidia*; adjust them for another machine). Then mutter
# picks the AMD GPU and render and decode are AMD-only. Native: needs a release build. --flatpak: runs the installed
# Flatpak (mutter with --wayland-display=bbamd) with the Mesa VA-API driver paths of its runtime.
#
# Safety: NEVER run this recipe with the real XDG_RUNTIME_DIR. The script makes a private runtime dir, and inside the
# namespace the real /run/user/<uid> is replaced by an empty tmpfs, so a D-Bus-activated portal or gvfs of the private
# session can never mount or unmount anything of the real session (for example the document portal's /run/user/<uid>/doc).
# The private dir is created and removed through the guarded helpers of tools/silent-audio.sh.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
cd "$here/.."
flatpak=0
if [[ "${1:-}" == "--flatpak" ]]; then
  flatpak=1
  shift
fi
file="$(realpath -- "${1:?usage: tools/amd-headless.sh [--flatpak] <media file> [flags]}")"
shift

# shellcheck source=tools/silent-audio.sh
source "$here/silent-audio.sh"
uid="$(id -u)"
export REAL_XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$uid}"
tmpdir="$(silent_tmpdir)"
if [[ "$tmpdir" == /run/user/* || "$tmpdir" == "/run/user" ]]; then
  echo "TMPDIR must not be below /run/user (that is hidden inside the namespace): $tmpdir" >&2
  exit 2
fi
runtime="$(mktemp -d "$tmpdir/amd-headless.XXXXXX")"
chmod 700 "$runtime"
cleanup() {
  end_private_session "$runtime" || return 0
  remove_private_runtime "$runtime" || true
}
trap cleanup EXIT

masks=(--dev-bind / / --tmpfs "/run/user/$uid" --tmpfs /run/avahi-daemon --tmpfs /run/dbus --tmpfs /dev/snd)
for node in /dev/dri/renderD129 /dev/dri/card2 /dev/nvidia*; do
  [[ -e "$node" && ! -d "$node" ]] && masks+=(--bind /dev/null "$node")
done

if [[ "$flatpak" == 1 ]]; then
  app=(env WAYLAND_DISPLAY=bbamd flatpak run --no-documents-portal "--filesystem=$(dirname "$file"):ro"
    --env=LIBVA_DRIVER_NAME=radeonsi
    --env=LIBVA_DRIVERS_PATH=/usr/lib/x86_64-linux-gnu/GL/default/lib/dri
    --env=__EGL_VENDOR_LIBRARY_FILENAMES=/usr/lib/x86_64-linux-gnu/GL/glvnd/egl_vendor.d/50_mesa.json
    --command=blockbuster io.github.wyrmaster.BlockBuster --bench-seek "$file" "$@")
  mutter_args=(--wayland-display=bbamd)
else
  app=(env LIBVA_DRIVER_NAME=radeonsi __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json
    ./target/release/blockbuster --bench-seek "$file" "$@")
  mutter_args=()
fi

export XDG_RUNTIME_DIR="$runtime"
if [[ "$flatpak" == 0 ]]; then
  # Private data and config, so the run never touches the real resume file or settings. The Flatpak needs the real
  # XDG_DATA_HOME to find its installation (and uses its own ~/.var/app dirs whatever is set; see D-6).
  export XDG_DATA_HOME="$runtime/data" XDG_CONFIG_HOME="$runtime/config"
  mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME"
  if [[ -n "${BENCH_CONFIG:-}" ]]; then
    mkdir -p "$XDG_CONFIG_HOME/blockbuster"
    printf '%s' "$BENCH_CONFIG" > "$XDG_CONFIG_HOME/blockbuster/config.json"
  fi
fi
unset DISPLAY WAYLAND_DISPLAY

# The inner shell starts the silent PipeWire inside the namespace and then mutter with the app.
bwrap "${masks[@]}" bash -c '
  set -euo pipefail
  source "$1/silent-audio.sh"
  shift
  start_silent_audio "$XDG_RUNTIME_DIR" || exit 1
  mutter_args=() ; while [[ "$1" != -- ]]; do mutter_args+=("$1"); shift; done; shift
  timeout 1200 dbus-run-session -- mutter --headless --wayland --no-x11 "${mutter_args[@]}" --virtual-monitor 1920x1080 -- "$@"
' bash "$here" "${mutter_args[@]}" -- "${app[@]}"
