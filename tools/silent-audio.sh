#!/usr/bin/env bash
# Sourced by the headless tools (bench-seek.sh, gui-test.sh). `start_silent_audio <runtime dir>` starts a private
# PipeWire in that dir (XDG_RUNTIME_DIR must already point to it) whose only sink is a null sink, with ALSA, Bluetooth
# and the other device monitors of the session manager switched off. Benchmarks and tests then run silent: nothing
# reaches a sound card, a Bluetooth headset or a network speaker: the private PipeWire has no AirPlay discovery and no
# device monitors, and the client environment (see `start_silent_audio`) has no way around it if that PipeWire dies.
# Sets `silent_pids` (the processes to end afterwards) and returns 1 when the silent sink did not come up (the caller
# must then not run anything audible). `end_private_session` and `remove_private_runtime` clean up, and only ever
# accept a private runtime dir of these tools (see `private_runtime_ok`). Development only.

silent_pids=()

# The temp dir, normalised: absolute, canonical, no trailing slash.
silent_tmpdir() {
  local tmp
  tmp="$(realpath -- "${TMPDIR:-/tmp}" 2> /dev/null)" || tmp=/tmp
  printf '%s\n' "${tmp%/}"
}

# True only for a private runtime dir made by one of our tools: an absolute, canonical path (no `..`, no symlink)
# directly below the temp dir with one of our prefixes, a directory we own, and never `/`, the real /run/user/<uid> or
# the real XDG_RUNTIME_DIR of the caller's session.
private_runtime_ok() {
  local runtime="${1:-}" tmp base name
  tmp="$(silent_tmpdir)"
  [[ -n "$runtime" && "$runtime" == /* && "$runtime" != "/" ]] || return 1
  [[ "$runtime" != *..* && "$runtime" != *//* && "$runtime" != */ && ! -L "$runtime" ]] || return 1
  [[ "$runtime" != "/run/user/$(id -u)" && "$runtime" != "${REAL_XDG_RUNTIME_DIR:-/run/user/$(id -u)}" ]] || return 1
  for base in /tmp "$tmp"; do
    [[ "$runtime" == "$base"/* ]] || continue
    name="${runtime#"$base"/}"
    [[ "$name" != */* ]] || continue
    case "$name" in
      gui-test.?* | bench-seek.?* | amd-headless.?*) ;;
      *) continue ;;
    esac
    [[ -d "$runtime" && -O "$runtime" && "$(realpath -- "$runtime")" == "$runtime" ]] && return 0
  done
  return 1
}

# The mount points that /proc/self/mountinfo lists under `runtime` (deepest first), one per line, escapes decoded.
# The mountinfo file can be given as the second argument (for tests).
mounts_under() {
  ROOT="$1" awk '{ if (index($5, ENVIRON["ROOT"] "/") == 1) print $5 }' "${2:-/proc/self/mountinfo}" | sort -r |
    while IFS= read -r mount; do
      printf '%b\n' "${mount//\\/\\0}"
    done
}

signal_private_session() {
  local runtime="$1" signal="$2" environ pid
  for environ in /proc/[0-9]*/environ; do
    pid="${environ#/proc/}"
    pid="${pid%/environ}"
    [[ "$pid" == 1 || "$pid" == "$$" || "$pid" == "$PPID" ]] && continue
    if tr '\0' '\n' 2> /dev/null < "$environ" | grep -qxF -- "XDG_RUNTIME_DIR=$runtime"; then
      kill "-$signal" "$pid" 2> /dev/null || true
    fi
  done
}

# Ends everything that was started with that XDG_RUNTIME_DIR and unmounts what it mounted under it (gvfs, doc portal).
# Refuses (returns 1) for anything but a private runtime dir, so it can never touch the real session.
end_private_session() {
  local runtime="${1:-}" mount
  if ! private_runtime_ok "$runtime"; then
    echo "refusing to clean up '$runtime': not a private runtime dir of these tools" >&2
    return 1
  fi
  [[ -n "${silent_pids[*]:-}" ]] && kill "${silent_pids[@]}" 2> /dev/null || true
  signal_private_session "$runtime" TERM
  sleep 1
  signal_private_session "$runtime" KILL
  sleep 0.3
  while IFS= read -r mount; do
    [[ "$mount" == "$runtime"/* ]] || continue
    fusermount3 -u "$mount" 2> /dev/null || fusermount3 -uz "$mount" 2> /dev/null || true
  done < <(mounts_under "$runtime")
}

# Deletes the private runtime dir without crossing into other file systems; leaves it (with a warning) if a mount
# is still under it.
remove_private_runtime() {
  local runtime="${1:-}"
  private_runtime_ok "$runtime" || return 1
  if [[ -n "$(mounts_under "$runtime")" ]]; then
    echo "not removing '$runtime': a mount is still under it" >&2
    return 1
  fi
  rm -rf --one-file-system -- "$runtime"
}

start_silent_audio() {
  local runtime="$1"
  local conf="$runtime/cfg/wireplumber/wireplumber.conf.d" pwconf="$runtime/cfg/pipewire/pipewire.conf.d"
  mkdir -p "$conf" "$pwconf" "$runtime/state"
  # The system config of PipeWire loads the AirPlay (RAOP) discovery: an empty file of the same name switches it off.
  : > "$pwconf/50-raop.conf"
  cat > "$conf/90-silent.conf" <<'CONF'
wireplumber.profiles = {
  main = {
    monitor.alsa = disabled
    monitor.alsa-midi = disabled
    monitor.bluez = disabled
    monitor.bluez-midi = disabled
    monitor.libcamera = disabled
    monitor.v4l2 = disabled
  }
}
CONF
  # Nothing of the real desktop's audio, bus or config may be inherited by the private daemons.
  unset PIPEWIRE_REMOTE PULSE_SERVER PIPEWIRE_RUNTIME_DIR PULSE_RUNTIME_PATH PIPEWIRE_CORE PIPEWIRE_CONFIG_DIR \
    PIPEWIRE_CONFIG_NAME PIPEWIRE_CONFIG_PREFIX_DIR WIREPLUMBER_CONFIG_DIR WIREPLUMBER_DATA_DIR WIREPLUMBER_CONFIG_FILE
  export DBUS_SESSION_BUS_ADDRESS=disabled:
  # The daemons get their own config and state (no saved default devices of the real session) and no system bus (no
  # Avahi, Bluetooth or other device discovery).
  local -a private_env=(
    XDG_CONFIG_HOME="$runtime/cfg" XDG_CONFIG_DIRS="$runtime/cfg" XDG_STATE_HOME="$runtime/state"
    XDG_DATA_HOME="$runtime/share" XDG_DATA_DIRS=/usr/local/share:/usr/share DBUS_SYSTEM_BUS_ADDRESS=disabled:
  )
  env "${private_env[@]}" pipewire > "$runtime/pipewire.log" 2>&1 &
  silent_pids=($!)
  local waited=0
  while [[ ! -S "$runtime/pipewire-0" ]]; do
    sleep 0.2
    waited=$((waited + 1))
    if [[ $waited -gt 50 ]]; then
      echo "silent audio: private PipeWire did not start" >&2
      return 1
    fi
  done
  pw-cli create-node adapter '{ factory.name=support.null-audio-sink node.name=silent media.class=Audio/Sink object.linger=true audio.position=[FL FR] }' > /dev/null
  # Without a session manager nothing links streams (and the screen cast of the GUI harness) to their peers.
  env "${private_env[@]}" wireplumber > "$runtime/wireplumber.log" 2>&1 &
  silent_pids+=($!)
  silent_graph_clean || return 1
  silent_client_env "$runtime"
}

# The private graph must hold exactly one audio device, the null sink `silent`, and it must be the default; the same
# clean result is required twice, a second apart (a monitor that starts late must not slip through).
silent_graph_clean() {
  local tries=0 pass=0 count
  while [[ $pass -lt 2 ]]; do
    count="$(pw-cli ls Node 2> /dev/null | grep -c 'media.class = "Audio/')"
    if [[ "$count" == 1 ]] && pw-cli ls Node 2> /dev/null | grep -q 'node.name = "silent"' \
      && pw-metadata -n default 0 default.audio.sink 2> /dev/null | grep -q '"name":"silent"'; then
      pass=$((pass + 1))
      if [[ $pass -lt 2 ]]; then
        sleep 1
      fi
    else
      pass=0
      tries=$((tries + 1))
      if [[ $tries -gt 40 ]]; then
        echo "silent audio: the private graph is not 'only the sink silent as default' ($count audio devices)" >&2
        return 1
      fi
      sleep 0.25
    fi
  done
  return 0
}

# The environment of everything started afterwards (mutter, the app): if the private PipeWire ever dies, a client can
# fall back to nothing real: PulseAudio points at a socket that does not exist, ALSA at a null device, and there is no
# system bus. The private daemons above are started before this and never see it.
silent_client_env() {
  local runtime="$1"
  cat > "$runtime/asound.conf" <<'CONF'
pcm.!default { type null }
ctl.!default { type null }
CONF
  export PULSE_SERVER="unix:$runtime/no-pulse" ALSA_CONFIG_PATH="$runtime/asound.conf" DBUS_SYSTEM_BUS_ADDRESS=disabled:
}
