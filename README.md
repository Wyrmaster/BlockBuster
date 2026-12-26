# BlockBuster

A video player for Linux with instant seeking, built with GTK 4, libadwaita and mpv.

Author: Stefan Pichler

License: [MIT](LICENSE), copyright 2026 Stefan Pichler.

## Building and running

BlockBuster needs GTK 4.24, libadwaita 1.10 and mpv 2.5 or newer (Fedora 45 ships them). On Fedora, `mpv-devel` comes
from RPM Fusion Free (`sudo dnf install https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm`).

```sh
sudo dnf install rustup gcc gcc-c++ clang pkgconf-pkg-config gtk4-devel libadwaita-devel mpv-devel git
rustup-init
cargo build --release
./target/release/blockbuster some-video.mkv
```

To get the desktop file, icons and metainfo for a local install, run `bash tools/install-data.sh [prefix]` (default
`/usr/local`; `sudo` if needed). The Flatpak uses the same script with the prefix `/app`.

Hardware decoding, as measured on the development machine (acceptance run, `docs/acceptance-v1.0.0.md`): the NVIDIA
RTX 5070 Ti decodes through NVDEC and meets the seek limits. The AMD Radeon 780M decodes through VA-API (zero-copy,
H.264 and HEVC only with Mesa builds that include those codecs, as in the Flatpak; the Fedora host Mesa has AV1 only),
but its seeks are slower than the Ryzen's software decoding (Flatpak HD about 150 ms median, 4K about 460 ms, against
68 ms and 216 ms in software), so it misses the limits. The preferences therefore are: Automatic uses NVDEC where it
works and software otherwise (never mpv's `vulkan-copy`, which is slower than software on AMD); Hardware additionally
tries VA-API (`nvdec`, `nvdec-copy`, `vaapi`, `vaapi-copy`) for people who prefer low power over the fastest seeks;
Software never uses the GPU (`BLOCKBUSTER_HWDEC` overrides the setting for development). In the Flatpak
the GPU stack comes from `--device=dri`, the Mesa and NVIDIA GL extensions of the runtime, and
`org.freedesktop.Platform.VAAPI.nvidia` for the NVIDIA VA-API driver (install it with the matching runtime branch if
the NVIDIA card should decode through VA-API). To choose a GPU, use `DRI_PRIME=1` (Mesa) or
`__NV_PRIME_RENDER_OFFLOAD=1` on the host, or `flatpak run --env=DRI_PRIME=1 io.github.wyrmaster.BlockBuster`.

## Flatpak

The manifest is `packaging/flatpak/io.github.wyrmaster.BlockBuster.yml` (GNOME 51 runtime, Rust SDK extension, mpv, libplacebo,
libass and Lua built as modules, the runtime's ffmpeg, crates from `packaging/flatpak/cargo-sources.json`).

```sh
sudo dnf install flatpak flatpak-builder
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub org.gnome.Platform//51 org.gnome.Sdk//51 org.freedesktop.Sdk.Extension.rust-stable//26.08
bash tools/flatpak-build.sh                          # builds and installs for the current user
flatpak run io.github.wyrmaster.BlockBuster some-video.mkv
bash tools/flatpak-build.sh --bundle blockbuster.flatpak --no-install   # only a bundle file
```

The build uses 2 parallel jobs (`FLATPAK_BUILDER_N_JOBS`, also used for cargo and Lua) and keeps its working files in `~/.cache/blockbuster-flatpak` (delete it afterwards).
The GNOME runtime's own ffmpeg decodes AV1 (and other free codecs) but has no H.264 or HEVC decoder. Those come from the
freedesktop extension `org.freedesktop.Platform.codecs-extra//26.08-extra`, which the manifest declares (`add-extensions`
with `autodownload`), so installing or updating the Flatpak fetches it automatically; it is mounted at
`/app/lib/codecs-extra` and its libavcodec takes precedence. If it is missing anyway (for example an installation
without the Flathub remote), install it by hand: `flatpak install flathub org.freedesktop.Platform.codecs-extra//26.08-extra`;
until then the player shows "No decoder for this video format". Hardware decoding of H.264/HEVC (VA-API or NVDEC) goes
through the same libavcodec. For testing, `BLOCKBUSTER_HWDEC_API=vaapi` (or `nvdec`, any mpv `hwdec` value) forces
that API over the decoding setting (developer-only, not stored).
After changing `Cargo.lock`, run `bash tools/flatpak-sources.sh` to regenerate the crate list.

Pushing a version tag `vMAJOR.MINOR.PATCH` makes the Release workflow build the Flatpak and attach
`blockbuster-vMAJOR.MINOR.PATCH.<run>.x86_64.flatpak` to the GitHub release (`<run>` is the CI run number). Install it
with `flatpak install --user blockbuster-*.flatpak`; the bundle names the Flathub runtime repository, so the GNOME 51
runtime is fetched automatically (after the `flatpak remote-add` step above if Flathub is not set up yet).

## Development

Install the build tools and libraries (Fedora):

```sh
sudo dnf install rustup gcc gcc-c++ clang pkgconf-pkg-config gtk4-devel libadwaita-devel mpv-devel flatpak-builder git
rustup-init
rustup component add clippy rustfmt
cargo install rust-code-analysis-cli --locked --version 0.0.25
```

Run all checks (format, clippy, tests, complexity limits) with:

```sh
bash tools/check.sh
```

The version is taken from the latest git tag (`v1.2.3`) or, when set, from the `BLOCKBUSTER_VERSION` environment
variable. Without either it is `0.0.0-dev`.

### Seek benchmark

`blockbuster --bench-seek <file> [--bench-limit-ms 150]` opens the window, plays the file for 2 s and then runs a
scripted series of relative seeks (5, 30 and 60 s, forward and back, 5 times each from varied start positions). For each
seek it measures the time from the command to the end of the first render callback after the seek's `PlaybackRestart`
event and prints min/median/p95/max per jump size and direction. It also checks that the shown frame is the requested
one (absolute seeks between frames, within one frame duration), runs a rapid-fire scenario (10 seeks per second for 2 s,
reporting the longest main-loop delay) and samples `audio-pts` around each seek. The process exits with code 0, or 1 if
a median exceeds the limit or a check fails. It exits right after the report without closing the window. The
`tools/make-testmedia.sh` script generates suitable files (one with sparse keyframes, one 4K HEVC). The flag does not
change normal playback.

To run it without opening a window on your desktop (and without a covered or locked window starving it of frame
callbacks, which makes every seek time out), use `tools/bench-seek.sh <file>`: it starts the benchmark inside a private
headless mutter session with its own Wayland display and D-Bus session. The limit defaults to 150 ms up to 1080 lines
and 350 ms above.

Clips with a median keyframe gap of 9 s or more (one keyframe every 10 s) switch to a pooled verdict: the median of all
seeks and the median of the deepest third of the keyframe interval must each stay within the limit, while a normal GOP
(for example the 8.3 s clip) keeps the limit on every jump row. The reason is that an exact seek decodes from the
previous keyframe, so its cost grows with the target's distance after it, and a few jumps landing deep in a 10 s
interval would otherwise decide a per-row median by chance.

### GUI test harness (development only)

`tools/gui-test.sh [scenario.py] [screenshot dir]` runs the real app in a private headless mutter session and drives it
like a user: keys, clicks, double clicks, drags and the mouse wheel are injected through mutter's
`org.gnome.Mutter.RemoteDesktop` D-Bus API, and screenshots of the virtual 1920x1080 monitor come from
`org.gnome.Mutter.ScreenCast` (PipeWire, saved by `gst-launch-1.0`). Nothing touches your desktop. The default scenario
(`tools/gui-test/scenario.py`) plays a generated 120 s clip whose binary-coded seconds are readable from a screenshot, and
checks pause, seeking, volume wheel, double click fullscreen, Return/Escape, single click pause and the control bar
auto-hide. It prints `PASS`/`FAIL` per check, exits 1 on a failure, and leaves screenshots (default `target/gui-test/`).

```sh
cargo build                 # or cargo build --release and RELEASE=1 tools/gui-test.sh
tools/gui-test.sh           # default scenario
tools/gui-test.sh my.py out # own scenario (uses tools/gui-test/harness.py: Session.key/click/drag/wheel/move/shot)
```

Needs `mutter`, `pipewire`, `wireplumber`, `gst-launch-1.0` with the PipeWire plugin, `ffmpeg`, and Python 3 with PyGObject
and Pillow. It starts its own PipeWire and WirePlumber in a private runtime directory, runs one session at a time (a
second call waits) and refuses to start while a `--bench-seek` run is active.

## Icon

The app icon is `io.github.wyrmaster.BlockBuster` (the app ID). Installed builds (packages, Flatpak) must install

- `data/icons/hicolor/scalable/apps/io.github.wyrmaster.BlockBuster.svg` to `<prefix>/share/icons/hicolor/scalable/apps/`
- `data/icons/hicolor/symbolic/apps/io.github.wyrmaster.BlockBuster-symbolic.svg` to `<prefix>/share/icons/hicolor/symbolic/apps/`
- `data/io.github.wyrmaster.BlockBuster.desktop` to `<prefix>/share/applications/`

(`<prefix>` is `/app` in Flatpak.) Debug builds (`cargo run`) additionally search `data/icons` in the source tree, so
the icon shows without installing; release builds rely on the installed files only.
