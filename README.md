# BlockBuster

A video player for Linux with instant, exact seeking, built with GTK 4, libadwaita and mpv.

![BlockBuster playing a video with the control bar](docs/screenshots/player.png)

BlockBuster is a native GNOME video player for people who jump around in videos a lot. Press an arrow key, click the
seek bar or drag it, and the picture at the new position is there at once, on the exact time and not on the nearest
keyframe. That is the reason it exists: the video players on Fedora wait about a second after a jump, and BlockBuster
does not. It looks like the other libadwaita apps (light and dark style follow the system) and is keyboard driven like
PotPlayer.

Author: Stefan Pichler

License: [MIT](LICENSE), copyright 2026 Stefan Pichler.

## Features

- **Instant, exact seeking** by key, seek bar click or drag and mouse wheel, with a preview of the frame under the
  mouse.
- **Keys for everything**, all of them rebindable; the player keys work everywhere except in text fields, menus and
  dialogs.
- **Playlist** with drag and drop (reorder, drop files and folders), repeat, shuffle and the other videos of the folder
  queued automatically. The window title shows the file that is playing.
- **Resume** where you stopped in each file, with automatic tidying of old positions.
- **Audio and subtitle tracks** with delay keys, subtitle files loaded next to the video or added by drop.
- **Hardware decoding** (NVDEC, VA-API) with a software fallback.
- **Adaptive layout** from phone width to desktop, fullscreen, always on top (X11), screenshot, rotate and flip.
- **Opens from everywhere:** command line, file manager, Open With, drag and drop, second start hands over to the
  running window.
- Packaged as a **Flatpak** and a **.deb**.

## Table of contents

- [Manual](#manual)
  - [Starting videos](#starting-videos)
  - [Default app for videos](#default-app-for-videos)
  - [Control bar](#control-bar)
  - [Seek bar and preview](#seek-bar-and-preview)
  - [Playlist](#playlist)
  - [Videos of the same folder](#videos-of-the-same-folder)
  - [Tracks and subtitles](#tracks-and-subtitles)
  - [Resume](#resume)
  - [Preferences](#preferences)
  - [Keyboard shortcuts](#keyboard-shortcuts)
  - [Hardware decoding](#hardware-decoding)
  - [Known limits](#known-limits)
- [Building and running](#building-and-running)
- [Flatpak](#flatpak)
- [Fedora](#fedora)
- [Debian and Ubuntu](#debian-and-ubuntu)
- [Development](#development)
  - [Seek benchmark](#seek-benchmark)
  - [GUI test harness (development only)](#gui-test-harness-development-only)
  - [Screenshots](#screenshots)
- [Icon](#icon)

## Manual

### Starting videos

BlockBuster plays a single file, several files or a whole folder. Any of these ways works:

- **Command line:** `blockbuster video.mkv`, `blockbuster a.mkv b.mkv` or `blockbuster ~/Videos/Series`. Several files
  or a folder become the playlist (a folder adds its media files, in natural order, without subfolders). With the
  Flatpak use `flatpak run io.github.wyrmaster.BlockBuster video.mkv`.
- **Second start:** if BlockBuster is already running, a second start does not open another window. It hands the files
  to the running one.
- **Double-click in the file manager:** works once BlockBuster is the default app for videos (see below).
- **Open With:** right-click a video in Files, choose "Open With", then BlockBuster.
- **Drag and drop:** drop video files or a folder on the window to play them. A subtitle file (`srt`, `ass`, `ssa`,
  `vtt`, `sub`) dropped on the window is added to the playing video.
- **Inside the player:** the menu in the header bar and the right-click menu have "Open Files..." and "Open Folder...".

### Default app for videos

On GNOME open Settings, then Apps, then Default Apps, and choose BlockBuster as the Video player. Or open Files,
right-click a video, choose Properties, then Open With, select BlockBuster and press Set as default. Both the `.deb` and
the Flatpak install the desktop file and the video types, so BlockBuster is offered in these lists.

From a terminal (the desktop file is the same for the `.deb` and the Flatpak):

```sh
xdg-mime default io.github.wyrmaster.BlockBuster.desktop video/mp4 video/x-matroska video/webm
```

### Control bar

The control bar sits over the bottom of the video and hides after 3 seconds without mouse movement while a video plays.
It shows again when you move the mouse or press a key. From left to right:

- **Previous**, **Back 10 s**, **Play/Pause**, **Forward 10 s**, **Next** and **Stop**. Hover over a button to see its
  key. Previous and Next follow the playlist (repeat and shuffle count) and are greyed out when there is nothing to go
  to. Stop pauses the video and rewinds it to the very first position; the file stays loaded and shows its first frame,
  and Play starts again from the beginning.
- the elapsed time, the seek bar and the total time,
- the **tracks** button (see below),
- the **volume** slider (0 to 130 %, 100 % is the original level).

In a narrow window, Back, Forward and Stop move into the header menu. BlockBuster follows the window width, so on a
phone-sized window or a narrow tile the controls and the header shrink to what fits:

![The phone-width layout](docs/screenshots/phone.png)

The header bar has the **Playlist** button and the main menu (open, preferences, About). The title in the header bar is
the name of the file that is playing, without its extension and without the folder, followed by "BlockBuster"
(`Episode 1 — BlockBuster`), so you can see what runs when the window is in the background or in the task list. It
changes when another file starts. While no video is current it is just "BlockBuster". A right click on the picture
opens a menu with open, tracks, speed, aspect ratio, rotate, flip, show or hide the playlist, always on top and
screenshot.

With the mouse: a single click on the picture pauses or plays, a double click toggles fullscreen, the wheel changes the
volume, and dragging the picture moves the window. In fullscreen the pointer and the controls hide after 3 seconds.

### Seek bar and preview

Click the seek bar or drag it to jump. The picture follows while you drag, and the jump lands on the exact time, not on
the nearest keyframe. Hovering over the seek bar shows a small preview of the frame at that time with its timestamp.
The mouse wheel over the seek bar seeks by the small step. The keys seek by three steps (5, 30 and 60 seconds by
default); you can change the steps in the preferences.

### Playlist

![The playlist panel next to the video](docs/screenshots/playlist.png)

Open the playlist with the Playlist button in the header bar or press `F6` (a key you can change in the preferences);
the same key closes it again. The key works from every focus, the tooltip of the button shows it, and the right-click
menu on the picture has the entry "Show or Hide Playlist". The current file is marked. Each row has
buttons to move it up or down and to remove it, and a click on a row plays it. The panel header has Previous, Next, a
repeat button (off, repeat one, repeat all) and a shuffle button. When a file ends, the next one starts.

- **Reorder by dragging:** drag a row to another place in the list; a line shows where it will land. The playing video
  keeps playing and stays marked, and Next, Previous, repeat and shuffle follow the new order. Dragging near the top
  or bottom edge of a long list scrolls it. The buttons on the rows still work.
- **Drop from the file manager:** drop video files or folders on the playlist panel and they are added where you
  drop them; other file types are ignored and the playing video keeps playing. Dropping on the video instead plays
  them (see "Starting videos"). If the playlist is empty, the dropped files start playing, without queuing the other
  files of their folder. A file that is already in the list is added again; there is no duplicate check.
- **Scroll position:** with a long list the panel stays where it is when you play a row (double click), when you add,
  move or remove entries and when you hide and show the panel. When the current file changes by itself (the next file
  starts, Next, Previous) the panel scrolls to it only if it is out of view.

### Videos of the same folder

If you open exactly one file, BlockBuster also queues the other media files of its folder (no subfolders, no hidden
files, natural order, so `ep2` comes before `ep10`). The file you opened plays first; the files before it are in front
of it, so Previous works. Opening several files or a folder is not changed by this. You can turn it off with "Load other
videos from the same folder" in the preferences. If the folder cannot be read (for example outside the folders the
Flatpak may see), the opened file still plays alone, without an error.

### Tracks and subtitles

The tracks button in the control bar lists the audio tracks, the subtitle tracks (with "Off") and "Add subtitle file...".
Subtitle files with the same name as the video, next to it, are loaded automatically. The keys `Shift+A` and `Shift+S`
go to the next audio or subtitle track, `V` shows or hides the subtitles, and the delay keys move audio or subtitles in
steps of 100 ms. The chosen audio and subtitle track of a file is remembered with its resume position. The subtitle size
is set in the preferences.

### Resume

BlockBuster remembers where you stopped in each file and continues there (3 seconds earlier) the next time you open it.
It starts from the beginning when less than 30 seconds were played or fewer than 30 seconds are left. The position is
saved on pause, on seek, on closing and every 10 seconds. Stop rewinds to the start and saves that, so a stopped file
opens from the start. The positions are in `~/.local/share/blockbuster` and the settings in `~/.config/blockbuster/config.json`
(inside `~/.var/app/io.github.wyrmaster.BlockBuster` for the Flatpak). Turn resume off or clear the saved positions in
the preferences.

Saved positions tidy themselves up. A position is forgotten when it was saved more than N days ago (default 7; 0 means
never), when it is at or beyond P percent of the video (default 95, from 50 to 100), or when the video played to its
end. The player stores each video's length with its position for that; positions saved by earlier versions have no
length and only expire by age until the video is played again. The limits are applied when BlockBuster starts, when a
position is saved and when you press "Clean up saved positions now" in the preferences, which shows how many were
removed. Positions of videos that no longer exist (for example on an unplugged drive) are never removed by these rules;
only "Clear" removes everything. The two limits are the rows "Forget positions after N days" and "Treat as watched at
P %" next to the Resume switch.

### Preferences

![The preferences dialog](docs/screenshots/preferences.png)

Open them with the main menu or `Ctrl+,`. The settings apply at once.

- **Seek steps:** the small, medium and large step, 1 second to 10 minutes.
- **Hardware decoding:** Automatic, Hardware or Software (see below). It applies to the next file or seek.
- **Subtitle size:** in percent.
- **Normalize loudness:** makes quiet videos louder and evens out loud and quiet parts. It is on by default; turn it off
  for the original dynamics.
- **Resume:** on or off, the two limits for forgetting saved positions (days and percent watched), a button to clean up
  saved positions now and a button to forget all of them.
- **Load other videos from the same folder:** on or off.
- **Keyboard shortcuts:** the second page of the preferences lists every action with its keys. Click a row and press the
  new key. `Escape` cancels and `Backspace` clears the key. An action can have several keys (use the + button). If the key
  belongs to another action, BlockBuster asks whether to swap or cancel. Each row has a reset button, and "Reset all"
  restores the defaults. Keys that text fields or the window system need cannot be used. Tooltips and menus show the
  current keys.

### Keyboard shortcuts

![The keyboard shortcut page of the preferences](docs/screenshots/shortcuts.png)

The player keys work everywhere except in text fields, menus and dialogs: when the seek bar, a button or a row of the
playlist has the focus, the arrows still change the volume or seek, `Space` still pauses and `Enter` still toggles
fullscreen. Text fields (for example a search or rename field), open menus and dialogs keep their own keys. The
trade-off: `Space` and `Enter` no longer press a button that has the focus, and the arrow keys no longer move the seek
slider or the selection in the playlist. The mouse works as before for all of these.

These are the default keys. The keys `A` (next aspect ratio), `R` (rotate), `S` (screenshot) and `T` (always on top)
are fixed and cannot be changed. The screenshot is saved as a PNG in the Pictures folder.

<!-- keys:start -->
| Group | Action | Default keys |
| --- | --- | --- |
| Playback | Play or pause | `Space` |
| Playback | Faster | `C` |
| Playback | Slower | `X` |
| Playback | Normal speed | `Z` |
| Playback | Next frame | `.` |
| Playback | Previous frame | `,` |
| Seeking | Seek back, small step | `Left` |
| Seeking | Seek forward, small step | `Right` |
| Seeking | Seek back, medium step | `Shift+Left` |
| Seeking | Seek forward, medium step | `Shift+Right` |
| Seeking | Seek back, large step | `Ctrl+Left` |
| Seeking | Seek forward, large step | `Ctrl+Right` |
| Seeking | Back 10 s (button step) | `Ctrl+Shift+Left` |
| Seeking | Forward 10 s (button step) | `Ctrl+Shift+Right` |
| Audio | Volume up | `Up` |
| Audio | Volume down | `Down` |
| Audio | Mute or unmute | `M` |
| Audio | Audio earlier (100 ms) | `J` |
| Audio | Audio later (100 ms) | `K` |
| Audio | Reset audio delay | `Shift+J` |
| Subtitles | Subtitles earlier (100 ms) | `G` |
| Subtitles | Subtitles later (100 ms) | `H` |
| Subtitles | Reset subtitle delay | `Shift+G` |
| Audio | Next audio track | `Shift+A` |
| Subtitles | Show or hide subtitles | `V` |
| Subtitles | Next subtitle track | `Shift+S` |
| Window | Fullscreen | `F`, `Enter` |
| Window | Leave fullscreen | `Escape` |
| Window | Open files | `Ctrl+O` |
| Window | Open folder | `Ctrl+Shift+O` |
| Window | Preferences | `Ctrl+,` |
| Playlist | Next in playlist | `N` |
| Playlist | Previous in playlist | `P` |
| Playlist | Show or hide playlist | `F6` |
| Playback | Stop | `Shift+Space` |
<!-- keys:end -->

The table is generated from the program. After a change to the default keys, run
`BLOCKBUSTER_UPDATE_README=1 cargo test readme_key_table_is_current`; without the variable the test fails when the
table is out of date.

### Hardware decoding

The setting "Hardware decoding" in the preferences has three modes. **Automatic** uses NVIDIA hardware decoding (NVDEC)
where it works and software decoding otherwise. **Hardware** also tries VA-API, which is good for low power but seeks
slower than software on some AMD GPUs. **Software** never uses the GPU. If hardware decoding fails in the middle of a
file, playback continues in software. More detail is in "Building and running" below.

### Known limits

- **Always on top:** GTK 4 has no function for it and Wayland gives apps none. On X11 with `wmctrl` installed the key
  `T` and the menu entry work. On Wayland (GNOME) BlockBuster shows a hint to use the window menu (`Alt+Space`) instead.
- **Window position:** BlockBuster remembers the size and the maximized state of the window, but not its position. GTK 4
  cannot read or set it, so the compositor decides.
- **Flatpak and folders:** the Flatpak sees `~/Videos`, `~/Pictures`, `~/Downloads`, `/media` and `/run/media`. Files
  chosen through the file dialog are always readable, but the other videos of their folder (and a subtitle next to
  the video) are only found when the folder is one of these. To give it more, run
  `flatpak override --user --filesystem=<folder> io.github.wyrmaster.BlockBuster`.
- **Network and streams:** local files are the goal. Network shares may work through mpv, but there is no promise for the
  seek speed.
- **H.264 and HEVC in the Flatpak** need the `codecs-extra` extension (see "Flatpak" below).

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

## Fedora

Any current Fedora (Workstation or Silverblue). The Flatpak is the recommended install: it brings its own codecs (H.264 and HEVC through the
`codecs-extra` extension) and a Mesa build with hardware decoding, which the Fedora host packages do not have.

```sh
sudo dnf install flatpak
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
```

Download `blockbuster-vMAJOR.MINOR.PATCH.<run>.x86_64.flatpak` from the
[latest release](https://github.com/Wyrmaster/BlockBuster/releases/latest) and install it. The GNOME 51 runtime and
the codecs extension are fetched from Flathub automatically:

```sh
flatpak install --user blockbuster-*.flatpak
flatpak run io.github.wyrmaster.BlockBuster some-video.mkv
```

BlockBuster then appears in the application grid and in "Open With" for videos. To make it the default app, see
"Default app for videos" above. Update by installing the newer bundle the same way; remove it with
`flatpak uninstall io.github.wyrmaster.BlockBuster` (add `--delete-data` to also delete the saved positions and
settings).

To build and install from source instead (Fedora 45 or newer; a native build with the host's Mesa, which decodes AV1 only), follow
"Building and running" above and finish with `sudo bash tools/install-data.sh` for the menu entry and icons. To build
the Flatpak yourself, see "Flatpak" above.

## Debian and Ubuntu

The release has a `.deb` for amd64 next to the Flatpak. It needs Debian 13 (trixie) or Ubuntu 25.04 or newer. Debian 12
and Ubuntu 24.04 and older have libraries that are too old (GTK 4.18, libadwaita 1.7 and libmpv 0.40 are needed): use the
Flatpak there, which brings its own libraries.

Install the `.deb` from the release (the file name has the version and the CI build number):

```sh
sudo apt install ./blockbuster_1.1.0.5_amd64.deb
```

`apt` fetches the dependencies from the Debian repositories. `sudo apt remove blockbuster` removes the program; your
settings and saved positions stay.

To build it yourself on Debian 13 (or any machine with podman, the build runs in a `debian:trixie` container):

```sh
bash tools/deb-build.sh      # the last line printed is the path of the .deb, in ~/.cache/blockbuster-deb/out
```

Without podman, on a Debian 13 system, install the build dependencies and run the script in CI mode (it installs its
own Rust toolchain through `rustup`, because Debian 13 ships rustc 1.85 and the crates need 1.92):

```sh
sudo apt install build-essential debhelper devscripts dpkg-dev pkg-config ca-certificates git rustup \
  libgtk-4-dev libadwaita-1-dev libmpv-dev
sudo BLOCKBUSTER_DEB_WORK=$HOME/.cache/blockbuster-deb bash tools/deb-build.sh --ci
```

The recipe is in `packaging/debian/`. The version is the git tag plus the build number (`tools/deb-version.sh`).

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

### Screenshots

The images in `docs/screenshots/` are made by a headless script, never on a desktop. It plays generated test media
(colour bars with a drawn title and timecode, no real video) in the dark style inside the private mutter session of
the GUI test harness and writes the PNGs (player, playlist, preferences, shortcuts, phone), cropped to the window. It
needs `ffmpeg` and Pillow (besides the harness requirements above). The PNGs are optimized with `oxipng` or `pngquant`
when installed; without them the script reduces them to a 256-colour palette with Pillow.

```sh
cargo build --release
RELEASE=1 tools/gui-test.sh tools/gui-test/screenshots_scenario.py target/screenshots
```

The PNGs are written to `docs/screenshots/` (the environment variable `BB_DOCS_SHOTS` selects another folder); the
`target/screenshots` folder only receives the harness's own temporary shots. The generated test videos are cached in
`~/.cache/blockbuster-screenshot-media` and made again when the episode list, the font or the title text changes.

## Icon

The app icon is `io.github.wyrmaster.BlockBuster` (the app ID). Installed builds (packages, Flatpak) must install

- `data/icons/hicolor/scalable/apps/io.github.wyrmaster.BlockBuster.svg` to `<prefix>/share/icons/hicolor/scalable/apps/`
- `data/icons/hicolor/symbolic/apps/io.github.wyrmaster.BlockBuster-symbolic.svg` to `<prefix>/share/icons/hicolor/symbolic/apps/`
- `data/io.github.wyrmaster.BlockBuster.desktop` to `<prefix>/share/applications/`

(`<prefix>` is `/app` in Flatpak.) Debug builds (`cargo run`) additionally search `data/icons` in the source tree, so
the icon shows without installing; release builds rely on the installed files only.
