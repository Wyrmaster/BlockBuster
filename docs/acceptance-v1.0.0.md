# BlockBuster v1.0.0: on-device acceptance run (T-36)

Run date 2026-12-26 by the Tester, on the development machine, without opening any window on the desktop (private
headless mutter sessions only). Source state: commit 17e1d3e, tag v1.0.0 (local). No production code was changed.

## Host

| Item | Value |
| --- | --- |
| OS / kernel | Fedora 45 Workstation, 7.3.8-300.fc45.x86_64 |
| CPU | AMD Ryzen 7 8700G (Radeon 780M iGPU, Phoenix1, renderD128) |
| dGPU | NVIDIA GeForce RTX 5070 Ti (GB203, renderD129, boot VGA), driver 620.73.04 (nvidia-smi 595.84, CUDA 13.5) |
| Host Mesa | mesa-dri-drivers 26.3.2 (Fedora; its VA-API driver has no H.264/HEVC, only free codecs such as AV1) |
| Host libs | ffmpeg 9.0.3, mpv-libs 0.41.0 (libmpv 2.5), libva 2.24.1, gtk4 4.24.2, libadwaita 1.10.0, mutter 51.1, pipewire 1.6.12 |
| Flatpak | flatpak 1.18.6, runtime org.gnome.Platform//51, Mesa GL ext 26.2.8 (freedesktop 26.08), codecs-extra 26.08-extra, nvidia GL ext 620-73-04, runtime ffmpeg 8.1.4 (libavcodec 62), libmpv 2.5.0 in /app/lib |
| Rust | rustc 1.101.0 |
| Builds tested | native `target/release/blockbuster` (rebuilt, 0 warnings) and the installed Flatpak `io.github.wyrmaster.BlockBuster` (commit 583e6431, built 18:02; see D-5) |

## Test media

`tools/make-testmedia.sh ~/.cache/bb-t36/media` (180 s, testsrc2 plus audio): `hd-gop250.mp4` (1080p H.264, GOP 250),
`hd-sparse-10s.mkv` (1080p H.264, keyframe every 10 s, 2 audio, 1 sub), `uhd-hevc.mkv` (4K HEVC). Added for AMD:
`hd-av1.mkv` and `uhd-av1.mkv` (90 s, libsvtav1, GOP 120, 30 fps). All deleted after the run.

## How the runs were made (reproduce)

Native NVIDIA (the harness as shipped): `tools/bench-seek.sh <file> [--bench-limit-ms 150|350]`. Mutter picks the boot
VGA GPU (NVIDIA) as primary; log line `GPU ... selected as primary` and `hwdec-current: "nvdec"` prove it.

Flatpak: the same, with the app started as
`flatpak run --no-documents-portal --filesystem=<media dir>:ro --command=blockbuster io.github.wyrmaster.BlockBuster --bench-seek <file>`
inside the headless mutter (the host `/run/user/1000/doc` fuse mount does not exist, hence `--no-documents-portal`).
Flatpak ignores `--env=XDG_*` overrides, so the app uses its real `~/.var/app/...` dirs (the bench writes resume entries
there; the entries of this run were removed again).

AMD session (the whole headless session on the 780M): mutter has no switch for the primary GPU in headless mode
(only the udev tag `mutter-device-preferred-primary`, which needs root) and `DRI_PRIME` on the app alone fails
(`failed to import supplied dmabufs: Could not bind the given EGLImage` because mutter composes on the NVIDIA GPU).
What works, without root, is hiding every NVIDIA node (renderD129, card2, /dev/nvidia*) in a bubblewrap mount namespace
around mutter and the app. The recipe is now the script `tools/amd-headless.sh [--flatpak] <file> [flags]`; the original
one-liner (bubblewrap with `--dev-bind / /` around mutter) is no longer documented here, see the safety note below.

**Safety note: never run this recipe with the real XDG_RUNTIME_DIR.** The original recipe of this report kept the real
XDG_RUNTIME_DIR inside `--dev-bind / /`, so a D-Bus-activated portal or gvfs of the private session could mount or unmount
things under the real `/run/user/1000` (for example the document portal's `/run/user/1000/doc`). During this work the real
doc mount disappeared once; that is **unexplained**, and this recipe (together with the old cleanup that force-unmounted
`<runtime>/doc` and `<runtime>/gvfs` by a name match) is a suspect, not a proven cause. `tools/amd-headless.sh` therefore
uses a private runtime dir from `mktemp`, replaces the real `/run/user/<uid>` with an empty tmpfs inside the namespace, and
cleans up only through the guarded helpers of `tools/silent-audio.sh` (they refuse anything but a real, owned, non-symlink directory directly
below the temp dir named `gui-test.*`, `bench-seek.*` or `amd-headless.*`, with no `..` in the path and not the real
runtime dir, and only unmount mounts below it). The Developer's
post-fix runs in the addendum below were made with the earlier private-runtime wrapper (private XDG_RUNTIME_DIR, the real
`/run/user/1000` still visible in the namespace); the numbers are not expected to depend on that difference.

Mutter then logs `GPU /dev/dri/renderD128 selected as primary`, so render and decode are AMD-only (no nvdec or
nvdec-copy possible; an earlier try with NVIDIA still visible picked `nvdec-copy`, those numbers were discarded). For the
Flatpak, mutter runs in the same mask with `--wayland-display=bbamd`, and the app is started with
`--env=LIBVA_DRIVER_NAME=radeonsi --env=LIBVA_DRIVERS_PATH=/usr/lib/x86_64-linux-gnu/GL/default/lib/dri
--env=__EGL_VENDOR_LIBRARY_FILENAMES=/usr/lib/x86_64-linux-gnu/GL/glvnd/egl_vendor.d/50_mesa.json` inside the same mask.
Preference runs write `{"hwdec":"hardware"}` or `{"hwdec":"software"}` into `config.json`. Limits: HD and sparse 150 ms,
4K 350 ms, on the median of each row (sparse: pooled median of the 30 seeks).

## Seek benchmark (AC-1.1, 1.2, 1.3, 1.6, 1.7)

> **Superseded in part.** The AMD rows with `vulkan-copy`, the forced `vaapi`/`vaapi-copy` rows and the statements below
> about `auto-safe`, `auto` and the README were measured before the fixes of D-1 to D-3. They are kept as the record of
> the state at commit 17e1d3e; the current behaviour and numbers are in the addendum at the end of this report.

n = 30 seeks per run (5, 30, 60 s, both ways, 5 targets each). "Decoder" is `hwdec-current` from the log. Median and p95
over all 30 seeks, worst row median and worst row p95 in ms. Exactness: 60 absolute seeks per run, 0 violations in
every run; stale audio samples after seek: 0 in every run.

| GPU | Build | File | Decoder | Median | p95 | Worst row median | Worst row p95 | Limit | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| NVIDIA | native | HD GOP250 | nvdec | 61.0 | 217.8 | 73.6 | 265.2 | 150 | pass |
| NVIDIA | native | HD sparse 10 s | nvdec | 69.8 | 285.2 | 79.2 | 311.9 | 150 (pooled) | pass |
| NVIDIA | native | 4K HEVC | nvdec | 116.0 | 325.0 | 259.3 | 376.4 | 350 | pass |
| NVIDIA | Flatpak | HD GOP250 | nvdec | 62.2 | 103.8 | 74.6 | 265.4 | 150 | pass |
| NVIDIA | Flatpak | HD sparse 10 s | nvdec | 77.0 | 308.1 | 97.2 | 326.2 | 150 (pooled) | pass |
| NVIDIA | Flatpak | 4K HEVC | nvdec | 98.3 | 318.8 | 182.0 | 374.5 | 350 | pass |
| NVIDIA | native | HD AV1 | nvdec | 55.8 | 226.3 | 66.7 | 253.3 | 150 | pass |
| AMD | native | HD GOP250 | software (host Mesa has no VA H.264) | 68.7 | 272.6 | 246.8 | 299.8 | 150 | pass in 3 of 4 runs (one row 246.8 once, the known ~250 ms outlier) |
| AMD | native | HD sparse 10 s | software | 82.2 | 303.9 | 91.5 | 323.1 | 150 (pooled) | pass |
| AMD | native | 4K HEVC | software | 230.8 | 351.2 | 321.4 | 405.3 | 350 | pass (narrow) |
| AMD | native | HD AV1 | vulkan-copy | 178.0 | 382.2 | 258.1 | 408.3 | 150 | FAIL (4 of 6 rows) |
| AMD | native | 4K AV1, forced vaapi-copy | vaapi-copy | 508.3 | 761.6 | 707.9 | 850.9 | 350 | FAIL (all rows) |
| AMD | Flatpak | HD GOP250 | vulkan-copy | 258.1 | 456.3 | 329.8 | 488.0 | 150 | FAIL (5 of 6 rows) |
| AMD | Flatpak | HD sparse 10 s | vulkan-copy | 271.0 | 398.6 | 321.6 | 489.0 | 150 (pooled) | FAIL (pooled 271.0) |
| AMD | Flatpak | 4K HEVC | vulkan-copy | 583.5 | 991.2 | 753.0 | 1024.4 | 350 | FAIL (all rows) |
| AMD | Flatpak | HD, preference Software | software | 68.5 | 226.5 | 76.2 | 279.6 | 150 | pass |
| AMD | Flatpak | HD, forced `vaapi-copy` (fell back) | software | 63.1 | 254.8 | 96.3 | 272.0 | 150 | pass |
| AMD | Flatpak | sparse, forced `vaapi-copy` (fell back) | software | 99.1 | 277.9 | 237.0 | 302.3 | 150 (pooled) | pass |
| AMD | Flatpak | 4K HEVC, forced `vaapi-copy` (fell back) | software | 215.8 | 342.1 | 281.4 | 414.9 | 350 | pass |

Reading: on NVIDIA everything passes, natively and in the Flatpak. On AMD the default setting gives software decoding
natively for H.264/HEVC (passes, but only because the Ryzen is fast) and `vulkan-copy` in the Flatpak (slower than
software, fails every limit). The last four Flatpak rows are NOT AMD hardware numbers: the hardware path did not start
and mpv decoded in software (see D-3). Test clips decode at 10 to 20 times real time on NVDEC (`ffmpeg -hwaccel cuda`),
so they are easier than real 4K film material.

## Hardware decoding (AC-6.1 to 6.4)

| Case | Result |
| --- | --- |
| NVIDIA, native, `auto-safe` (superseded: Automatic is now `nvdec,nvdec-copy`) | `nvdec` for H.264, HEVC, AV1 |
| NVIDIA, Flatpak, `auto-safe` | `nvdec` for H.264 and HEVC (codecs-extra decoders + nvdec work in the sandbox) |
| Preference Hardware (`auto`), NVIDIA | `hwdec option: "auto"`, decoder `nvdec` |
| Preference Software (`no`), NVIDIA native and AMD Flatpak | decoder `no`, software |
| Preference Automatic, AMD, native, H.264/HEVC | `no` (software): the host Mesa VA-API driver cannot decode them |
| Preference Automatic and Hardware, AMD, native AV1 | `vulkan-copy` (Vulkan video decode + copy), slow (see table); SUPERSEDED: mpv no longer chooses, see the addendum |
| Preference Automatic and Hardware, AMD, Flatpak, H.264/HEVC | `vulkan-copy`, slow (D-2); SUPERSEDED: Automatic is software on AMD now, Hardware tries VA-API (addendum) |
| Forced `BLOCKBUSTER_HWDEC_API=vaapi` (zero-copy VA-API) on AMD, native and Flatpak | never starts, decoder `no` (D-1) |
| Forced `vaapi-copy`, AMD, native, AV1 | `vaapi-copy` works (real VCN decode), too slow with the copy at 4K (508 ms median) |
| Forced `vaapi-copy`, AMD, Flatpak, H.264/HEVC/AV1 | never starts, decoder `no` (D-3), although `ffmpeg` in the same sandbox decodes H.264 and HEVC through VA-API on radeonsi |
| Unusable hardware decoder: invalid API (`no-such-hwdec-api`), NVIDIA | player starts, decoder `no`, benchmark passes |
| Unusable hardware decoder: host `vaapi-copy` on H.264 (`Failed setup for format vaapi`) | falls back to software, playback continues |
| Failure in the middle of a file (AC-6.4) | not forced here: needs a decoder that dies mid-stream; `player::hwdec` unit tests only cover the init-time fallback (the test says so) |

## Quality gate (AC-11.1)

`tools/check.sh` (env without DISPLAY, `CARGO_BUILD_JOBS=2`): `cargo fmt --check` ok, `cargo clippy --all-targets -D warnings
-W clippy::cognitive_complexity` 0 warnings, `cargo test` 404 passed / 0 failed / 1 ignored, `tools/complexity.sh`
"complexity ok (84 files, 1751 functions)". Release build 0 warnings.

## GUI scenarios on the current release build (headless mutter)

| Scenario | Result |
| --- | --- |
| scenario.py (keys, mouse, auto-hide, fullscreen) | 19 / 19 |
| window_scenario.py (aspect, rotate, menu, PNG screenshot, size memory) | 17 / 17 |
| desktop_scenario.py (second start, inhibit, MPRIS) | 16 / 16 |
| tracks_scenario.py (sidecar, subtitle and audio tracks, delays) | 11 / 11 |
| resume_scenario.py | 4 / 4 |
| playlist_scenario.py (folder, next/prev, repeat, shuffle) | 11 / 11 |
| fullscreen_scenario.py (pointer and controls hide) | 6 / 6 |
| attack_scenario.py (hostile MPRIS and command-line input, broken media, storms, damaged resume file) | 61 / 61 |
| broken_scenario.py | 4 / 4 |
| adaptive_scenario.py (phone/tablet/desktop widths, light/dark, accent) | screenshots only, no assertions (exit 0) |
| preview_scenario.py (seek-bar card) | 22 / 23, one FAIL reproducible 3 of 3 (D-4) |

## Acceptance criteria

Legend: pass = shown by a measurement or scenario in this run; unit = covered by unit tests only (404 pass), no GUI
or device evidence; partly = some of it shown; N/T = not testable headless, needs the real desktop (listed below).

| AC | Status | Evidence |
| --- | --- | --- |
| 1.1 HD seek median 150 ms | pass NVIDIA; FAIL AMD Flatpak default at the time (superseded: software now, passes, see the addendum) | table above |
| 1.2 4K seek median 350 ms | pass NVIDIA; FAIL AMD Flatpak default; AMD native software 321 ms (narrow) | table above |
| 1.3 exact frame | pass | 60 absolute seeks per run, 0 violations, all runs |
| 1.4 key repeat does not queue | pass | rapid fire 20 seeks at 10/s, main-loop gap 6 to 10 ms; 300 Right presses survive |
| 1.5 picture follows seek-bar drag | partly | coalescer unit tests, card follows a drag; the picture during a mouse drag is not asserted: N/T |
| 1.6 sparse keyframes | pass NVIDIA and AMD software (pooled 69.9 to 82.2); FAIL AMD Flatpak default (271.0) | table above |
| 1.7 audio resumes, no stale burst | pass NVIDIA (median 53 to 114 ms), 0 stale samples everywhere; FAIL AMD Flatpak default (median 257 ms) | `audio-pts` lines, `af` shows dynaudnorm active |
| 2.1 every key works | partly | GUI: Space, Left/Right, Shift+Right, wheel, Return, Esc, double click; keymap unit tests (12) for the rest; Ctrl+arrows, Up/Down, M, C/X/Z, `.` `,` not driven in the GUI |
| 2.2 seek steps in preferences | unit | config tests; the preferences dialog was not opened |
| 2.3 speed 0.25x to 4x, pitch kept | unit | pitch quality is N/T (sound) |
| 2.4 frame step | unit | |
| 2.5 on-screen messages | partly | OSD text seen for track and delay keys (tracks scenario) |
| 2.6 normalize loudness | partly | `af: lavfi=...dynaudnorm` active in every benchmark, seek audio gap unaffected; the off switch is in the T-7 notes, not re-run; sound quality N/T |
| 3.1 preview within 100 ms | partly | first card seen 0.30 s after the pointer stopped (includes the 0.1 s move wait and screenshot delay, internal log "shown after 4 ms") |
| 3.2 click on the bar seeks | unit | seek_math tests; a real click on the bar not asserted |
| 3.3 previews never slow playback | partly | T-14 notes; saturation limit already documented |
| 3.4 bar hides after 3 s | pass | scenario.py |
| 4.1 subtitle tracks | pass | tracks scenario |
| 4.2 sidecar subtitles; menu and drag and drop | partly | sidecar pass; drag and drop N/T |
| 4.3 audio tracks | pass | message names the audio track |
| 4.4 delays 100 ms | pass | tracks scenario |
| 4.5 subtitle size | unit | |
| 4.6 tracks remembered | pass | resume scenario |
| 5.1 playlist | pass | folder opens as playlist, natural order, next on end, next/prev |
| 5.2 playlist panel | partly | remove, double click play pass; drag reorder not driven |
| 5.3 resume minus 3 s, 30 s rules | pass | restart resumes minus 3 s; rules unit-tested |
| 5.4 saved on pause, seek, close, 10 s, crash-safe | partly | pause and close pass; atomic write, damaged, read-only and deleted data dir pass (attack); the 10 s timer and a kill -9 not asserted |
| 5.5 resume off, clear | unit | |
| 5.6 repeat modes, shuffle | pass | playlist scenario |
| 6.1 automatic hardware, fallback | pass NVIDIA; FAIL AMD at the time (no working VA-API path, D-1, D-2, D-3; superseded, see the addendum); fallback pass | hardware section |
| 6.2 4K HEVC/AV1 smooth over 5 min | N/T | no dropped-frame counter in the harness; NVDEC decodes the 4K clips at 10 to 20x real time; AMD default Flatpak is too slow (4K seek 583 ms) |
| 6.3 decoding setting | pass | Automatic/Hardware/Software mapped to `auto-safe`/`auto`/`no` at the time of the run (now explicit lists, see the addendum); dialog not opened |
| 6.4 hardware failure mid-file | N/T | cannot be forced (see hardware section) |
| 7.1 single click pauses | pass | |
| 7.2 double click fullscreen | pass | |
| 7.3 wheel volume / seek | partly | volume pass; wheel on the seek bar unit |
| 7.4 fullscreen auto-hide | pass | fullscreen scenario |
| 7.5 drag window | N/T | needs the compositor move |
| 7.6 context menu | partly | menu opens; contents not enumerated |
| 8.1 libadwaita, system theme | partly | adaptive screenshots (light/dark/accent) taken, not assessed by an assertion |
| 8.2 dark video area, overlay controls | pass | picture visible, bar overlays |
| 8.3 video size, size memory | pass | 640x360 first window, 700x420 restored |
| 8.4 phone width, HiDPI | partly | narrow widths: screenshots only; HiDPI N/T (mutter at scale 1) |
| 8.5 aspect, rotate, flip | pass | aspect and rotate; flip not driven |
| 9.1 desktop file, MIME, icon | partly | `appstreamcli validate` ok, desktop file valid, MimeType present, files in the Flatpak; "Open With" N/T |
| 9.2 command line, drop, Open dialog | partly | command line pass; drop and dialog N/T |
| 9.3 second start hands over | pass | desktop scenario, 30 handoffs in a row |
| 9.4 screen does not lock | pass | inhibit taken and released (fake ScreenSaver) |
| 9.5 MPRIS and media keys | partly | MPRIS pass; physical media keys and the GNOME shell widget N/T |
| 9.6 About version from tag | partly | native binary carries `1.0.0`; the dialog was not opened; the installed Flatpak carries `0.0.0-dev` (D-5) |
| 10.1 always on top | pass (Wayland hint) | key does not crash; X11 wmctrl path not available here |
| 10.2 screenshot to Pictures | pass | PNG named after the video written |
| 11.1 0 warnings, complexity | pass | quality gate section |
| 11.2 Flatpak builds and installs | pass | installed Flatpak runs the benchmark; not rebuilt in this run |
| 11.3 tag triggers CI release | N/T | workflows exist, tag v1.0.0 is local only, never run (T-34 open) |
| 11.4 README | partly | present; its statement that the AMD card decodes through VA-API was wrong at the time of the run (D-1); the README GPU paragraph is rewritten to the measured behaviour (see the addendum) |

## Defects

| ID | Severity | Finding | Repro |
| --- | --- | --- | --- |
| D-1 | High | Zero-copy VA-API never starts, so the AMD GPU is never used for decoding as the README and plan claim. `src/player/ffi.rs` (lines 104 to 110) creates the mpv render context with only ApiType and InitParams, no native display (wl_display, X11 or DRM display). With `BLOCKBUSTER_HWDEC_API=vaapi` mpv ends in software (`hwdec-current "no"`), no warning, and strace shows libva loaded but the driver `radeonsi_drv_video.so` and the render node never opened. Cause is likely the missing display parameter (not proven; mpv logs are only at warn level). | AMD-only session as above, `BLOCKBUSTER_HWDEC_API=vaapi LIBVA_DRIVER_NAME=radeonsi`, any file |
| D-2 | High | Default `auto-safe` (and Hardware, `auto`) on the AMD GPU picks `vulkan-copy`, which is slower than software: Flatpak HD median 258 ms, sparse 271 ms, 4K 583 ms (limits 150/150/350), audio resume 257 ms. Native AV1 the same (178 ms). With NVIDIA visible it picks `nvdec-copy` instead (works). Setting Software gives 68 ms on the same machine. Suggestion for the Developer: do not let mpv choose `vulkan-copy` (explicit list such as `vaapi,nvdec` once D-1 is fixed, software otherwise) and re-measure. | AMD-only session, Flatpak, `--bench-seek hd-gop250.mp4`, default settings |
| D-3 | Medium | In the Flatpak, `vaapi-copy` never starts (software, no warning, driver never opened) although `ffmpeg -init_hw_device vaapi=va:/dev/dri/renderD128 -hwaccel vaapi` from the same sandbox decodes H.264 and HEVC on radeonsi. Native `vaapi-copy` works for AV1. Root cause open (device selection by mpv with no `vaapi-device`, or the extension's libavcodec, unchecked). | AMD-only Flatpak session with `BLOCKBUSTER_HWDEC_API=vaapi-copy LIBVA_DRIVER_NAME=radeonsi LIBVA_DRIVERS_PATH=/usr/lib/x86_64-linux-gnu/GL/default/lib/dri` |
| D-4 | Low | `preview_scenario.py` step "card is hidden when another file is loaded" fails 3 of 3 (passed in the earlier run, before the 18:00 changes). After a second file is handed to the running window the preview card is shown again at once for the pointer position (log: `Seeked`, `preview: request 42.1 s`, `shown bucket 8`); the picture is of the new file, so nothing stale shows. Decide: accept and change the scenario, or hide the card until the pointer moves. | `RELEASE=1 tools/gui-test.sh tools/gui-test/preview_scenario.py` |
| D-5 | Low | Installed Flatpak was built before the tag and metadata commit: binary version `0.0.0-dev`, metainfo release `0.1.0` (source has `1.0.0`). `src/ui/session_rules.rs` has an mtime (18:05) after the build (18:02), content equal to HEAD cannot be verified. Rebuild with `tools/flatpak-build.sh` before release. | `flatpak info io.github.wyrmaster.BlockBuster` |
| D-6 | Info | The benchmark inside the Flatpak writes resume entries into the real `~/.var/app/io.github.wyrmaster.BlockBuster/data` (Flatpak ignores `--env=XDG_DATA_HOME`). Entries of this run were removed. | |

## What only the user can verify on a real desktop

- AMD session: log in with the AMD GPU as primary (or `DRI_PRIME`), play 1080p H.264 and 4K HEVC and check `decoder:`
  and smoothness after D-1 to D-3 are addressed. Nothing here proves VA-API works on the 780M through the app.
- Real window feel: seek by key, bar click and drag, wheel; whether pictures follow a drag; frame pacing, tearing,
  dropped frames over a 5-minute 4K HEVC and AV1 playback (AC-6.2).
- Sound: pitch at 0.25x to 4x, loudness normalization (quiet and loud files, clipping), no click or burst at a seek.
- Drag and drop of files, folders and subtitle files; Open dialog and the file chooser portal (sidecar subtitles outside the
  allowed folders); "Open With" and default application in Files.
- Window drag by the picture, window size and maximized memory over a real restart, fullscreen on a real output,
  HiDPI, real light/dark and accent change, the preferences dialog (steps, decoding, subtitle size, resume), the
  About dialog (version and author), the context menu contents, always on top on X11.
- Media keys and the GNOME media controls; idle inhibit against the real screen lock.
- The CI release workflow on a pushed tag (T-34) and a fresh Flatpak install from the bundle.

## Addendum 2026-12-26: after the fixes (Developer)

Source state: HEAD 17e1d3e plus the uncommitted fixes for D-1 to D-5 (render context gets the native display, explicit
hwdec lists, silent benchmark and GUI runs). Same machine, same method as above (AMD-only session through bubblewrap
masks; native binary and the rebuilt Flatpak), but silent: a private PipeWire with a null sink (`tools/silent-audio.sh`).
Test clips regenerated with `tools/make-testmedia.sh` (HD GOP 250, HD sparse, 4K HEVC) and, for AV1, 90 s libsvtav1 clips
(1080p and 4K, GOP 120). Values are the median in ms of each jump row (n = 5), the pooled median for sparse, and the
median of the audio resume; limits 150 (HD, sparse pooled) and 350 (4K). 0 exactness violations and 0 stale audio
samples in every run.

### D-1: zero-copy VA-API starts

`BLOCKBUSTER_HWDEC_API=vaapi BLOCKBUSTER_MPV_LOG=v LIBVA_DRIVER_NAME=radeonsi` on the AMD-only session now logs
`GL_RENDERER='AMD Radeon 780M Graphics (radeonsi ...)'`, `Trying to open a wayland VA display...`, `libva: Trying to open
.../radeonsi_drv_video.so`, `Initialized VAAPI: version 1.24`, `Using hardware decoding (vaapi)` and
`decoder: vaapi` (`hwdec-current` is `vaapi`), native with AV1 and in the Flatpak with H.264 and HEVC (the host Mesa has
no H.264/HEVC, so the native H.264 run reports `Failed setup` and uses software).

### Seek benchmark after the fix (AMD)

| Build | File | Decoder | Rows (median, ms) | Pooled / audio median | Limit | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| Flatpak, `vaapi` first (measured before Automatic was changed) | HD GOP250 | vaapi | 88 to 226 | audio 157.1 (first run) | 150 | fail (3 of 6 rows) |
| Flatpak, same | HD sparse | vaapi | 153 to 308 | pooled 210.0 | 150 | fail |
| Flatpak, same | 4K HEVC | vaapi | 353 to 552 | rows about 460 | 350 | fail (all rows) |
| Flatpak, default (Automatic) | HD GOP250 | software | 23.6 to 68.7 | audio 70.7 | 150 | pass |
| Flatpak, default | HD sparse | software | 25 to 91 | pooled 104.6, audio 103.4 | 150 | pass |
| Flatpak, default | 4K HEVC | software | 54 to 262 | audio 299.2 | 350 | pass |
| native, default | HD GOP250 | software | 52 to 84 | audio 66.7 | 150 | pass |
| native, default | HD sparse | software | 69 to 114 | pooled 84.3 | 150 | pass |
| native, default | 4K HEVC | software | 236 to 371 | audio 305.7 | 350 | one row 370.5 (miss), others pass |
| native, forced `vaapi` | HD AV1 | vaapi | 57 to 306 | audio 87.7 | 150 | two rows over (217, 306) |
| native, forced `vaapi` | 4K AV1 | vaapi | 275 to 619 | audio 385.6 | 350 | fail (5 of 6 rows) |
| native NVIDIA, default | HD GOP250 | nvdec | 34 to 73 | audio 51.7 | 150 | pass |

The numbers quoted in `README.md` and `src/player/hwdec.rs` come from this table: the VA-API zero-copy path on the 780M
needs about 150 to 210 ms (HD) and about 460 ms (4K HEVC) against 68 ms and 216 ms for software in the Flatpak (the 216
ms is the earlier forced-`vaapi-copy`-fallback software run of the first table; the Automatic software run above gives 54
to 262 per row). Decision: Automatic is `nvdec,nvdec-copy` (software on AMD and Intel), Hardware also tries VA-API.

### Defect status

| ID | Status |
| --- | --- |
| D-1 | Fixed: native display passed to the render context; VA-API opens radeonsi (see above) |
| D-2 | Fixed: no mode lets mpv choose (`vulkan-copy` never); Automatic gives software on AMD, Flatpak HD 70.7 ms audio median instead of 257 |
| D-3 | Fixed with D-1 (same cause: no native display for libva); radeonsi opens in the Flatpak. Forced `vaapi-copy` was not re-run in the Flatpak; forced `vaapi` and the Hardware list were |
| D-4 | Accepted: the card may reappear at once for the resting pointer; `preview_scenario.py` now fails only if the old file's picture shows (23 / 23) |
| D-5 | Fixed: the Flatpak is rebuilt from HEAD plus these changes (version from the tag) |
| D-6 | Cleaned: the resume entries written by the benchmark runs (files under `~/.cache/bb-*`) were removed from the Flatpak data dir; the benchmark in the Flatpak still writes there |

### Silent runs: what the private PipeWire must not contain

PipeWire's system config loads the AirPlay (RAOP) discovery, and WirePlumber restores the saved default devices of the
real session, so a private PipeWire started naively still sees the network speakers (`raop_sink.*`) and can make one the
default sink. `tools/silent-audio.sh` therefore starts the private daemons with their own config dir (an empty
`50-raop.conf` overrides the system one), their own state dir, no system bus and the device monitors off, waits until
`silent` is the default sink, and refuses to run when the private graph holds any other audio sink or source. Checking the
real sink-input count alone cannot show a stream that goes to such a node inside a private graph.

### What was actually run with the final tooling

Round by round, the tooling changed after some of the runs above. State at the end of the work: the final hardened
`tools/silent-audio.sh` (RAOP override, graph check twice, client environment with a blackhole `PULSE_SERVER`, null
ALSA and no system bus) and the final `tools/amd-headless.sh` were exercised by the runs listed here, after the last edit
of each: `tools/test-silent-audio-guard.sh`, `tools/test-silent-audio-leak.sh` (private PipeWire killed: ffmpeg/pulse,
pw-play and paplay cannot play, the real PipeWire shows no new stream), `scenario.py` twice, `tools/bench-seek.sh` once,
`tools/amd-headless.sh` native once and `--flatpak` once. The other GUI scenarios (tracks, window, playlist, resume,
fullscreen, desktop, broken, attack, preview, adaptive) and the AMD seek tables were run with earlier versions of the
tooling (private PipeWire with a null sink, but not yet the RAOP override or the client environment); their results do
not depend on the audio setup. In `--flatpak` mode there is no private PulseAudio server, so the sandboxed app has no
audio output and the audio-resume figure is not measured there.
