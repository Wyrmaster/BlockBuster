# BlockBuster media player: tasks

[spec](spec.md) · [spec (readable)](spec-humanreadable.md) · [plan](plan.md) · [plan (readable)](plan-humanreadable.md) · [tasks](tasks.md) · [tasks (readable)](tasks-humanreadable.md)

Status: In progress (Steps 10 to 16 approved, Step 16 on 2026-12-28; Steps 17 to 21 approved and done 2026-12-31)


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

## Step 10: Customizable keys

- [x] <a id="t-37"></a>**T-37** Keymap model: stable action ids, labels and defaults in one `ACTIONS` table, `KeyCombo` with canonical text form, `KeyMap` with assign/swap/clear/reset/conflict/reserved; `lookup` reads the active map; pure unit tests ([FR-13](spec.md#fr-13-customizable-keyboard-shortcuts), [AC-13.1](spec.md#ac-13-1), [AC-13.3](spec.md#ac-13-3), [AC-13.4](spec.md#ac-13-4), [AC-13.5](spec.md#ac-13-5), [AC-13.8](spec.md#ac-13-8))
- [x] <a id="t-38"></a>**T-38** Config store: `shortcuts` overrides object, tolerant parsing (unknown ids and keys ignored), round trip and corrupt-file tests ([FR-13](spec.md#fr-13-customizable-keyboard-shortcuts), [AC-13.6](spec.md#ac-13-6), [AC-13.7](spec.md#ac-13-7))
- [x] <a id="t-39"></a>**T-39** Key dispatch through `KeyMap` (window keys and the GTK accelerators for Open, Preferences, playlist panel); live update without restart ([FR-13](spec.md#fr-13-customizable-keyboard-shortcuts), [AC-13.6](spec.md#ac-13-6))
- [x] <a id="t-40"></a>**T-40** Preferences page "Keyboard shortcuts": rows per action, capture dialog (Escape cancels, Backspace clears), several keys per action, Swap/Cancel dialog, reset per action and Reset all with confirmation; GUI scenario ([FR-13](spec.md#fr-13-customizable-keyboard-shortcuts), [AC-13.1](spec.md#ac-13-1), [AC-13.2](spec.md#ac-13-2), [AC-13.3](spec.md#ac-13-3), [AC-13.4](spec.md#ac-13-4), [AC-13.5](spec.md#ac-13-5))
- [x] <a id="t-41"></a>**T-41** `shortcut_label` shows the user's keys in tooltips, the right-click menu and the shortcut overview ([FR-13](spec.md#fr-13-customizable-keyboard-shortcuts), [AC-13.9](spec.md#ac-13-9))

## Step 11: Transport buttons

- [x] <a id="t-42"></a>**T-42** New actions `Stop` and `Seek(Direction, Button)` (10 s) in the keymap table with default keys; Stop in the session: pause and exact seek to 0, file, playlist and current item kept, old position not saved for resume, same path for button, key and MPRIS (changed by the user on 2026-12-28) ([FR-12](spec.md#fr-12-transport-buttons), [AC-12.3](spec.md#ac-12-3), [AC-12.4](spec.md#ac-12-4))
- [x] <a id="t-43"></a>**T-43** Playlist neighbour query (`has_previous` / `has_next` with repeat and shuffle); MPRIS `CanGoNext` / `CanGoPrevious` use it ([FR-12](spec.md#fr-12-transport-buttons), [AC-12.2](spec.md#ac-12-2))
- [x] <a id="t-44"></a>**T-44** Control bar row Previous, Back 10 s, Play/Pause, Forward 10 s, Next, Stop: icons, tooltips with keys, enabled states, accessible labels, auto-hide and keyboard focus ([FR-12](spec.md#fr-12-transport-buttons), [AC-12.1](spec.md#ac-12-1), [AC-12.2](spec.md#ac-12-2), [AC-12.5](spec.md#ac-12-5))
- [x] <a id="t-45"></a>**T-45** Phone width: Back, Forward and Stop move to the overflow menu; GUI scenario for all buttons at desktop and phone width ([FR-12](spec.md#fr-12-transport-buttons), [AC-12.5](spec.md#ac-12-5), [AC-12.6](spec.md#ac-12-6))

## Step 12: Debian package

- [x] <a id="t-46"></a>**T-46** Spike: build on a `debian:trixie` container, list every API above GTK 4.18 / libadwaita 1.7 / rustc 1.85, gate them behind a cargo feature with fallbacks; report anything that would change visible behaviour to the Technical Lead ([FR-14](spec.md#fr-14-install-on-debian), [AC-14.2](spec.md#ac-14-2), [AC-14.5](spec.md#ac-14-5))
- [x] <a id="t-47"></a>**T-47** `packaging/debian/` recipe (native format, offline build from vendored crates, `dpkg-shlibdeps`, desktop/icon/metainfo/MIME, cache-refresh scripts) and `tools/deb-build.sh` (podman, build dir under `~/.cache`) ([FR-14](spec.md#fr-14-install-on-debian), [AC-14.3](spec.md#ac-14-3), [AC-14.4](spec.md#ac-14-4), [AC-14.5](spec.md#ac-14-5))
- [x] <a id="t-48"></a>**T-48** Release workflow: `deb` job on `debian:trixie`, version `X.Y.Z.<run>` from the tag, attached to the release next to the Flatpak; `ci.yml` builds the `.deb` on `main` ([FR-14](spec.md#fr-14-install-on-debian), [AC-14.1](spec.md#ac-14-1)) **Progress:** YAML validated with actionlint; the proof in CI comes after the push of the tag.
- [x] <a id="t-49"></a>**T-49** Check in a clean `debian:trixie` container: `apt install ./*.deb`, no missing libraries, validators, headless start, `apt purge` leaves only user data ([FR-14](spec.md#fr-14-install-on-debian), [AC-14.2](spec.md#ac-14-2), [AC-14.3](spec.md#ac-14-3), [AC-14.4](spec.md#ac-14-4))

## Step 13: Manual and release

- [x] <a id="t-50"></a>**T-50** README "Manual": starting videos (command line, double-click, Open With, drag and drop), default app, control bar, seek bar, playlist, tracks and subtitles, resume, preferences, hardware decoding, known limits; key table generated from `ACTIONS` between markers with the test `readme_key_table_is_current` ([FR-15](spec.md#fr-15-manual-in-the-readme), [AC-15.1](spec.md#ac-15-1), [AC-15.2](spec.md#ac-15-2), [AC-15.3](spec.md#ac-15-3), [AC-15.4](spec.md#ac-15-4), [AC-15.5](spec.md#ac-15-5))
- [x] <a id="t-51"></a>**T-51** README Debian section: apt build dependencies, `.deb` install, supported releases, Debian 12 uses the Flatpak ([FR-14](spec.md#fr-14-install-on-debian), [AC-14.6](spec.md#ac-14-6))
- [x] <a id="t-52"></a>**T-52** Acceptance for FR-12 to FR-15 (headless, silent), full regression, metainfo release entry 1.1.0; the Technical Lead asks the user before the next tag ([FR-12](spec.md#fr-12-transport-buttons), [AC-12.1](spec.md#ac-12-1), [FR-13](spec.md#fr-13-customizable-keyboard-shortcuts), [AC-13.6](spec.md#ac-13-6), [FR-14](spec.md#fr-14-install-on-debian), [AC-14.2](spec.md#ac-14-2), [FR-15](spec.md#fr-15-manual-in-the-readme), [AC-15.4](spec.md#ac-15-4))

Order: T-37 first (T-42 adds actions to its table). Steps 10, 11 and 12 can run in parallel after T-37 except where they touch the same file; T-46 (spike) comes before T-47. Step 14 is independent of Steps 10 to 12 and can start at once (it only touches `media_files.rs`, `session.rs`, the config and the preferences page: coordinate with T-40, which also edits the preferences). Step 13 comes last and its manual (T-50) must also describe FR-16.

## Step 14: Folder siblings

- [x] <a id="t-53"></a>**T-53** `media_files::siblings_of`: list the folder of the opened file (no subfolders, no hidden files, natural order, opened file kept and indexed, read errors give `None`); unit tests including odd names and unreadable folders ([FR-16](spec.md#fr-16-load-the-other-videos-of-the-folder), [AC-16.1](spec.md#ac-16-1), [AC-16.5](spec.md#ac-16-5), [AC-16.6](spec.md#ac-16-6))
- [x] <a id="t-54"></a>**T-54** Open path: exactly one file and the setting on builds the playlist from the siblings with the opened file current, listing in the background so playback starts at once; config key `load_folder_siblings` (default on) and the preferences switch with its explanation ([FR-16](spec.md#fr-16-load-the-other-videos-of-the-folder), [AC-16.1](spec.md#ac-16-1), [AC-16.2](spec.md#ac-16-2), [AC-16.3](spec.md#ac-16-3), [AC-16.4](spec.md#ac-16-4), [AC-16.7](spec.md#ac-16-7), [AC-16.8](spec.md#ac-16-8))
- [x] <a id="t-55"></a>**T-55** GUI scenario: one file, several files, folder, switch off, 5,000-file folder, unreadable folder, second-start hand-over; the manual (T-50) and acceptance (T-52) cover FR-16 ([FR-16](spec.md#fr-16-load-the-other-videos-of-the-folder), [AC-16.1](spec.md#ac-16-1), [AC-16.2](spec.md#ac-16-2), [AC-16.7](spec.md#ac-16-7))

## Step 15: Track keys

- [x] <a id="t-56"></a>**T-56** Subtitle on/off, subtitle cycle (tracks, then off) and audio cycle: engine functions, actions `toggle-subtitles`, `cycle-subtitle`, `cycle-audio` in the key table (defaults V, Shift+S, Shift+A), on-screen messages naming the track, choices remembered with the resume position; unit and GUI tests ([FR-4](spec.md#fr-4-subtitles-and-audiosubtitle-tracks), [AC-4.7](spec.md#ac-4-7), [AC-4.8](spec.md#ac-4-8), [AC-4.9](spec.md#ac-4-9), [AC-13.1](spec.md#ac-13-1))

## Step 16: Tidy the saved positions

- [x] <a id="t-57"></a>**T-57** Resume store: optional `duration` per entry, pure `prune` (age and percent rules, missing-file entries untouched), applied on load and on save; unit tests including old files without a length ([FR-17](spec.md#fr-17-tidy-the-saved-positions), [AC-17.1](spec.md#ac-17-1), [AC-17.2](spec.md#ac-17-2), [AC-17.3](spec.md#ac-17-3), [AC-17.4](spec.md#ac-17-4), [AC-17.6](spec.md#ac-17-6), [AC-17.7](spec.md#ac-17-7))
- [x] <a id="t-58"></a>**T-58** Session: store the length with the position, drop the entry when a file plays to its end; config keys `resume_forget_days` and `resume_watched_percent` ([FR-17](spec.md#fr-17-tidy-the-saved-positions), [AC-17.2](spec.md#ac-17-2), [AC-17.4](spec.md#ac-17-4), [AC-17.7](spec.md#ac-17-7))
- [x] <a id="t-59"></a>**T-59** Preferences: the two rows and the "Clean up saved positions now" button with the number removed; GUI test ([FR-17](spec.md#fr-17-tidy-the-saved-positions), [AC-17.5](spec.md#ac-17-5))
- [x] <a id="t-60"></a>**T-60** One-time cleanup of the two existing resume files (backup, probe lengths with ffprobe, drop test-run entries); report what was removed ([FR-17](spec.md#fr-17-tidy-the-saved-positions), [AC-17.1](spec.md#ac-17-1), [AC-17.2](spec.md#ac-17-2)) **Done 2026-12-28:** backups `resume.json.bak-20261228-111232` next to both files; 17 test-run entries removed (host 18 to 2, Flatpak 10 to 9), Flatpak portal entries kept.


## Step 17: Player keys from every focus

- [x] <a id="t-61"></a>**T-61** `ui/keys.rs`: add `Focused::Dialog` (anything inside an `adw::Dialog` keeps every key); buttons, sliders and list rows keep none; text fields and open popovers as before; rewrite the `focus_keeps` unit tests ([FR-18](spec.md#fr-18-player-keys-work-from-every-focus), [AC-18.1](spec.md#ac-18-1), [AC-18.4](spec.md#ac-18-4))
- [x] <a id="t-62"></a>**T-62** GUI scenario: click the seek bar then Up changes the volume; toggle the playlist with the mouse then Space pauses and resumes; Left/Right/Enter from a focused button and a playlist row; preferences and the key capture dialog still take their keys ([AC-18.2](spec.md#ac-18-2), [AC-18.3](spec.md#ac-18-3), [AC-18.4](spec.md#ac-18-4))

## Step 18: Playlist panel

- [x] <a id="t-63"></a>**T-63** `Playlist::insert_at` (keeps the current item, clamps the position) and tests for `insert_at` and `move_item` with the current item before, at and after the move ([FR-19](spec.md#fr-19-playlist-drag-and-drop-and-a-key-for-the-panel), [AC-19.1](spec.md#ac-19-1), [AC-19.2](spec.md#ac-19-2), [AC-19.3](spec.md#ac-19-3))
- [x] <a id="t-64"></a>**T-64** Panel update without rebuilding when only the current item changed; rebuild with the scroll position restored otherwise; pure `scroll_target` for scrolling a new current row into view only when out of view; unit tests ([FR-21](spec.md#fr-21-playlist-keeps-its-scroll-position), [AC-21.1](spec.md#ac-21-1) to [AC-21.4](spec.md#ac-21-4))
- [x] <a id="t-65"></a>**T-65** Drag and drop in the panel: row drag source, list drop target for rows and files, pure `drop_slot`, drop line, `Request::Insert` handled by the session with `media_files::expand`; the video-area drop stays as is ([AC-19.1](spec.md#ac-19-1), [AC-19.3](spec.md#ac-19-3), [AC-19.4](spec.md#ac-19-4))
- [x] <a id="t-66"></a>**T-66** Action `TogglePlaylist` (default F6, label "Show or hide playlist") in the key table, `session::toggle_playlist`, tooltip of the playlist button with the current key, shortcut preferences and overview; tests for the table and conflicts ([AC-19.5](spec.md#ac-19-5))
- [x] <a id="t-67"></a>**T-67** GUI scenario: 200-entry playlist, double-click far down keeps the scroll position, Next scrolls an off-screen current entry into view, F6 from every focus, file drop at a position, reorder through the request path ([AC-19.1](spec.md#ac-19-1) to [AC-19.5](spec.md#ac-19-5), [AC-21.1](spec.md#ac-21-1) to [AC-21.4](spec.md#ac-21-4))

## Step 19: Title

- [x] <a id="t-68"></a>**T-68** Pure `window_title` in `session_rules` (file stem + " — BlockBuster", plain name without a current item) with unit tests for odd names; the session sets the window title in `refresh_panel`; checked in the GUI scenario on desktop and phone width ([FR-20](spec.md#fr-20-current-video-in-the-title-bar), [AC-20.1](spec.md#ac-20-1) to [AC-20.3](spec.md#ac-20-3))

## Step 20: README

- [x] <a id="t-69"></a>**T-69** `tools/gui-test/screenshots_scenario.py`: dark style, generated media, writes optimized PNGs to `docs/screenshots/` (player, playlist, preferences, shortcuts, phone width) ([FR-22](spec.md#fr-22-readme-with-screenshots), [AC-22.2](spec.md#ac-22-2), [AC-22.3](spec.md#ac-22-3))
- [x] <a id="t-70"></a>**T-70** README rework: introduction, feature list, table of contents, screenshots, the new behaviour of FR-18 to FR-21 including the key trade-off, F6 in the key table; old sections and install/development content kept ([AC-22.1](spec.md#ac-22-1), [AC-22.4](spec.md#ac-22-4), [AC-22.5](spec.md#ac-22-5))

## Step 21: Acceptance and release

- [x] <a id="t-71"></a>**T-71** Acceptance for FR-18 to FR-22 (headless, silent), full regression with `tools/check.sh`, complexity, `cargo check --no-default-features`, metainfo release entry 1.2.0; the Technical Lead asks the user before the tag ([FR-18](spec.md#fr-18-player-keys-work-from-every-focus) to [FR-22](spec.md#fr-22-readme-with-screenshots))

Order: T-61 and T-63 are independent. T-64 to T-66 touch `playlist_panel.rs` and `session.rs` and run one after the other; T-66 touches `keymap.rs` and `keys.rs` after T-61. T-68 after T-64 (same `refresh_panel`). T-69 needs T-61 to T-68 done so the screenshots show the final player; T-70 follows T-69.
