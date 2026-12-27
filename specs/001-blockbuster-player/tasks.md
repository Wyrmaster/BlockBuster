# BlockBuster media player: tasks

[spec](spec.md) · [spec (readable)](spec-humanreadable.md) · [plan](plan.md) · [plan (readable)](plan-humanreadable.md) · [tasks](tasks.md) · [tasks (readable)](tasks-humanreadable.md)

Status: Draft


## Step 1: Setup

- [x] <a id="t-1"></a>**T-1** Dev environment: enable RPM Fusion if needed, document and run `dnf` installs (rustup, gtk4-devel, libadwaita-devel, mpv-devel, flatpak-builder) with the user ([FR-11](spec.md#fr-11-build-and-release), [AC-11.4](spec.md#ac-11-4))
- [x] <a id="t-2"></a>**T-2** Scaffold Cargo project: `.editorconfig`, `rustfmt.toml` (2 spaces), `clippy.toml` (cognitive 10), `.gitignore`, author, `build.rs` version from tag, `tools/check.sh`, `tools/complexity.sh`, empty window with About dialog ([FR-11](spec.md#fr-11-build-and-release), [FR-9](spec.md#fr-9-desktop-integration), [AC-11.1](spec.md#ac-11-1), [AC-9.6](spec.md#ac-9-6))
- [x] <a id="t-3"></a>**T-3** CI: GitHub Actions workflow running `tools/check.sh` on push and pull request ([FR-11](spec.md#fr-11-build-and-release), [AC-11.1](spec.md#ac-11-1))

## Step 2: Playback engine and instant seeking

- [x] <a id="t-4"></a>**T-4** `player/engine` + `player/render`: mpv handle with tuned options, GL render into `GtkGLArea`, play a file from the command line ([FR-1](spec.md#fr-1-instant-seeking), [FR-8](spec.md#fr-8-look-and-feel), [AC-1.1](spec.md#ac-1-1), [AC-8.2](spec.md#ac-8-2))
- [x] <a id="t-5"></a>**T-5** Test media: `tools/make-testmedia.sh` (1080p GOP 250, 1080p keyframe every 10 s, 4K HEVC) and engine integration test harness (`vo=null`) ([FR-1](spec.md#fr-1-instant-seeking), [AC-1.6](spec.md#ac-1-6))
- [x] <a id="t-6"></a>**T-6** `player/seek` coalescer (latest wins, one in flight, exact seeks) with unit tests; wire to engine ([FR-1](spec.md#fr-1-instant-seeking), [AC-1.3](spec.md#ac-1-3), [AC-1.4](spec.md#ac-1-4), [AC-1.5](spec.md#ac-1-5))
- [x] <a id="t-7"></a>**T-7** `--bench-seek` benchmark (5/30/60 s both ways, command to first drawn frame) and audio-gap check; tune options until limits hold on HD and sparse-keyframe files ([FR-1](spec.md#fr-1-instant-seeking), [AC-1.1](spec.md#ac-1-1), [AC-1.2](spec.md#ac-1-2), [AC-1.6](spec.md#ac-1-6), [AC-1.7](spec.md#ac-1-7))
- [x] <a id="t-8"></a>**T-8** Hardware decoding: `hwdec` setting auto/hardware/software, active-decoder logging, forced-failure fallback test, run on NVIDIA and AMD ([FR-6](spec.md#fr-6-hardware-decoding), [AC-6.1](spec.md#ac-6-1), [AC-6.2](spec.md#ac-6-2), [AC-6.3](spec.md#ac-6-3), [AC-6.4](spec.md#ac-6-4))

## Step 3: Controls

- [x] <a id="t-9"></a>**T-9** `keymap` + `Action` enum with unit tests; key controller on the window; configurable seek steps; speed with pitch correction; frame stepping; volume, mute ([FR-2](spec.md#fr-2-keyboard-control), [AC-2.1](spec.md#ac-2-1), [AC-2.2](spec.md#ac-2-2), [AC-2.3](spec.md#ac-2-3), [AC-2.4](spec.md#ac-2-4))
- [x] <a id="t-10"></a>**T-10** On-screen message overlay for key actions ([FR-2](spec.md#fr-2-keyboard-control), [AC-2.5](spec.md#ac-2-5))
- [x] <a id="t-11"></a>**T-11** Control bar overlay: play/pause, time labels, seek bar (click, drag, wheel), volume, auto-hide after 3 s ([FR-3](spec.md#fr-3-seek-bar-with-thumbnail-preview), [FR-1](spec.md#fr-1-instant-seeking), [AC-3.2](spec.md#ac-3-2), [AC-3.4](spec.md#ac-3-4), [AC-1.5](spec.md#ac-1-5))
- [x] <a id="t-12"></a>**T-12** Mouse controls: click pause (delayed for double click), double-click fullscreen, wheel volume, drag to move window, fullscreen pointer hiding ([FR-7](spec.md#fr-7-mouse-control-and-fullscreen), [AC-7.1](spec.md#ac-7-1), [AC-7.2](spec.md#ac-7-2), [AC-7.3](spec.md#ac-7-3), [AC-7.4](spec.md#ac-7-4), [AC-7.5](spec.md#ac-7-5))

## Step 4: Seek-bar preview

- [x] <a id="t-13"></a>**T-13** `player/thumbs`: second mpv handle, keyframe seek + `screenshot-raw`, 5 s bucket cache, request coalescing, bucket-math unit tests ([FR-3](spec.md#fr-3-seek-bar-with-thumbnail-preview), [AC-3.1](spec.md#ac-3-1), [AC-3.3](spec.md#ac-3-3))
- [x] <a id="t-14"></a>**T-14** Preview popover on seek-bar hover with timestamp ([FR-3](spec.md#fr-3-seek-bar-with-thumbnail-preview), [AC-3.1](spec.md#ac-3-1)). Note: remove the `#[expect(dead_code)]` markers on `player/thumbs` and `thumbs_math` when the popover uses them; clamp requested times to the duration; show the actual frame time delivered with the thumbnail (`Thumbnail::time`); create `Thumbnails` on the GTK main thread, call `load` on file change and `cancel` on pointer leave, drop it early on file change and window close; watch for a preview one request behind during fast scrubbing; check playback smoothness on 4K while previews decode (AC-3.3)

## Step 5: Tracks and subtitles

- [x] <a id="t-15"></a>**T-15** Audio and subtitle track menus from `track-list`, sidecar subtitle loading, drag and drop of subtitle files ([FR-4](spec.md#fr-4-subtitles-and-audiosubtitle-tracks), [AC-4.1](spec.md#ac-4-1), [AC-4.2](spec.md#ac-4-2), [AC-4.3](spec.md#ac-4-3))
- [x] <a id="t-16"></a>**T-16** Subtitle and audio delay keys (100 ms), reset; subtitle size setting ([FR-4](spec.md#fr-4-subtitles-and-audiosubtitle-tracks), [AC-4.4](spec.md#ac-4-4), [AC-4.5](spec.md#ac-4-5)) **Progress:** engine side, keys and delays approved; AC-4.5 is met once the preferences window applies `Config.subtitles` at startup and on change.

## Step 6: Playlist and resume

- [x] <a id="t-17"></a>**T-17** `playlist` model (items, next, previous, repeat off/one/all, shuffle) with unit tests; open folder and several files ([FR-5](spec.md#fr-5-playlist-and-resume-position), [AC-5.1](spec.md#ac-5-1), [AC-5.6](spec.md#ac-5-6)) **Progress:** playlist model done and approved (`src/playlist.rs`); open folder/several files comes with T-18/T-28.
- [x] <a id="t-18"></a>**T-18** Playlist side panel: show/hide, reorder, remove, play selected ([FR-5](spec.md#fr-5-playlist-and-resume-position), [AC-5.2](spec.md#ac-5-2))
- [x] <a id="t-19"></a>**T-19** `store/resume`: atomic JSON, rules (3 s back, 30 s limits), 10 s timer plus pause/seek/quit saves, 5000 entry cap, unit tests including crash simulation ([FR-5](spec.md#fr-5-playlist-and-resume-position), [AC-5.3](spec.md#ac-5-3), [AC-5.4](spec.md#ac-5-4)) **Progress:** store, rules and atomic save done and approved (`src/store/resume.rs`); the 10 s timer and pause/seek/quit saves are still to be wired into the window.
- [x] <a id="t-20"></a>**T-20** Remember audio and subtitle track per file in the resume store ([FR-4](spec.md#fr-4-subtitles-and-audiosubtitle-tracks), [AC-4.6](spec.md#ac-4-6))
- [x] <a id="t-21"></a>**T-21** Resume switch and clear action (needs preferences, see T-22) ([FR-5](spec.md#fr-5-playlist-and-resume-position), [AC-5.5](spec.md#ac-5-5))

## Step 7: Window, preferences, look

- [x] <a id="t-22"></a>**T-22** `store/config` (atomic JSON, corrupt-file recovery, unit tests) and `AdwPreferencesDialog (libadwaita replacement for the deprecated AdwPreferencesWindow)` (seek steps, hwdec, subtitle size, resume) ([FR-2](spec.md#fr-2-keyboard-control), [FR-6](spec.md#fr-6-hardware-decoding), [FR-5](spec.md#fr-5-playlist-and-resume-position), [AC-2.2](spec.md#ac-2-2), [AC-6.3](spec.md#ac-6-3), [AC-5.5](spec.md#ac-5-5)). Note: the stored hwdec preference must win over the developer override `BLOCKBUSTER_HWDEC`, which the README documents **Progress:** `store/config` done and approved; the preferences window is still open (also: quarantine non-UTF-8 config, wire `Config::load().effective_hwdec()` into the engine).
- [x] <a id="t-23"></a>**T-23** Aspect ratio, rotate, flip ([FR-8](spec.md#fr-8-look-and-feel), [AC-8.5](spec.md#ac-8-5))
- [x] <a id="t-24"></a>**T-24** Remember window size and position; open at video size limited to screen ([FR-8](spec.md#fr-8-look-and-feel), [AC-8.3](spec.md#ac-8-3))
- [x] <a id="t-25"></a>**T-25** Adaptive layout with `AdwBreakpoint`, HiDPI check, light/dark/accent check ([FR-8](spec.md#fr-8-look-and-feel), [AC-8.1](spec.md#ac-8-1), [AC-8.4](spec.md#ac-8-4)) **Progress:** breakpoints and light/dark/accent checked headless; the HiDPI half of AC-8.4 is unverified (the headless mutter runs at scale 1).
- [x] <a id="t-26"></a>**T-26** Right-click context menu ([FR-7](spec.md#fr-7-mouse-control-and-fullscreen), [AC-7.6](spec.md#ac-7-6))

## Step 8: Desktop integration

- [x] <a id="t-27"></a>**T-27** Desktop file with MIME types, icons, AppStream metainfo (author) ([FR-9](spec.md#fr-9-desktop-integration), [AC-9.1](spec.md#ac-9-1)). Note: the scalable and symbolic icons (popcorn bucket, chosen by the user), a desktop file without MimeType and the debug icon search path already exist (data/); remaining: MimeType, AppStream metainfo, install rules, window-icon check on a real desktop **Progress:** desktop file, metainfo and install script approved; window icon on a real desktop and.
- [x] <a id="t-28"></a>**T-28** `HANDLES_OPEN`: command line args, Open dialog, drag and drop, second start hands files to running window ([FR-9](spec.md#fr-9-desktop-integration), [AC-9.2](spec.md#ac-9-2), [AC-9.3](spec.md#ac-9-3))
- [x] <a id="t-29"></a>**T-29** Idle inhibit while playing ([FR-9](spec.md#fr-9-desktop-integration), [AC-9.4](spec.md#ac-9-4))
- [x] <a id="t-30"></a>**T-30** MPRIS and media keys ([FR-9](spec.md#fr-9-desktop-integration), [AC-9.5](spec.md#ac-9-5))
- [x] <a id="t-31"></a>**T-31** Always on top toggle (best effort on Wayland) and screenshot to Pictures ([FR-10](spec.md#fr-10-always-on-top-and-screenshot), [AC-10.1](spec.md#ac-10-1), [AC-10.2](spec.md#ac-10-2)) **Progress:** done and approved; always on top works on X11 with wmctrl only (hint otherwise); maximized-then-close path of window size memory not exercised in the GUI.

## Step 9: Release

- [x] <a id="t-32"></a>**T-32** Complexity gate: rust-code-analysis check wired into `tools/check.sh` and CI; refactor anything above cognitive 10 / cyclomatic 11 ([FR-11](spec.md#fr-11-build-and-release), [AC-11.1](spec.md#ac-11-1))
- [x] <a id="t-33"></a>**T-33** Flatpak manifest (GNOME 51, Rust SDK, mpv modules, the runtime's FFmpeg, permissions) with vendored crates; local build and install ([FR-11](spec.md#fr-11-build-and-release), [AC-11.2](spec.md#ac-11-2)) **Progress:** manifest, vendored sources and build script written, NOT built (needs GNOME 51 Sdk download; mpv/libplacebo/libass pins and ffmpeg-full 26.08 unverified). **Verified:** built and installed on GNOME 51, headless run with nvdec, MPRIS and seek benchmark inside the sandbox; codecs-extra declared as extension (auto-download untested), AMD VA-API unverified (T-36).
- [x] <a id="t-34"></a>**T-34** Release workflow: tag `vMAJOR.MINOR.PATCH` builds the Flatpak, build number from the CI run, attached to the release ([FR-11](spec.md#fr-11-build-and-release), [AC-11.3](spec.md#ac-11-3)) **Progress:** proven in CI on tag v1.0.0 (run 4): checks, Flatpak build and release job passed; release v1.0.0 has `blockbuster-v1.0.0.4.x86_64.flatpak` attached. Needed fixes on the way: libx264-free test media, runner disk space.
- [x] <a id="t-35"></a>**T-35** README: building on Fedora with `dnf`, running, installing the Flatpak, both GPUs ([FR-11](spec.md#fr-11-build-and-release), [AC-11.4](spec.md#ac-11-4)) **Progress:** README written; GPU paragraph matches the measured behaviour (T-36).
- [x] <a id="t-36"></a>**T-36** On-device acceptance run: seek benchmark table (HD, sparse, 4K; NVIDIA and AMD), hardware decoding inside the Flatpak, checklist of all ACs ([FR-1](spec.md#fr-1-instant-seeking), [FR-6](spec.md#fr-6-hardware-decoding), [FR-11](spec.md#fr-11-build-and-release), [AC-1.1](spec.md#ac-1-1), [AC-1.2](spec.md#ac-1-2), [AC-6.2](spec.md#ac-6-2), [AC-11.2](spec.md#ac-11-2)) **Progress:** headless run done, report in `docs/acceptance-v1.0.0.md`. NVIDIA passes all seek limits (native and Flatpak). AMD 780M: VA-API works but seeks slower than software, so Automatic is NVDEC-only; software meets HD and sparse limits, 4K HEVC is marginal (median about 300 ms, one row 370 ms). Left for the user on a real desktop: AMD session, sound, drag and drop, file chooser, HiDPI, 5-minute dropped frames, AC-6.4.
