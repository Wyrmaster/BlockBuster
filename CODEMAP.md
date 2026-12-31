# Code map

<!-- Navigation aid for Claude, maintained with the code-map skill. Keep it under ~150 lines.
     No line numbers and no lists of every class: those live in .codemap/symbols.tsv. -->

Updated: 2026-12-26, based on commit `953aedf`; the working tree is uncommitted and well ahead of it (almost all code below is untracked)

## What this is

BlockBuster is a Linux video player with instant (exact, coalesced) seeking, written in Rust on GTK4/libadwaita with
libmpv rendering into a `GtkGLArea`. Author Stefan Pichler. Product spec: `specs/Product.md`; the feature spec, plan and
tasks are in `specs/001-blockbuster-player/`. User-facing docs (benchmark, GUI harness, icon install): `README.md`.

## Commands

| Task | Command |
|---|---|
| Build | `cargo build` (add `--release` for the benchmark) |
| All checks (fmt, clippy, tests, complexity) | `BLOCKBUSTER_REQUIRE_FFMPEG=1 bash tools/check.sh` (as CI does; without the variable ffmpeg tests skip silently) |
| Complexity only | `bash tools/complexity.sh` (rust-code-analysis-cli; cognitive <= 10, cyclomatic <= 11) |
| Seek benchmark (headless) | `tools/bench-seek.sh <file> [--bench-limit-ms N]` on a release build; media from `tools/make-testmedia.sh` |
| GUI test (headless) | `tools/gui-test.sh [scenario.py] [shot dir]`, `RELEASE=1` for release; default scenario `tools/gui-test/scenario.py` |
| Version | from the git tag or `BLOCKBUSTER_VERSION` via `build.rs`; else `0.0.0-dev` |

## Areas

| Folder | Responsibility | Start here |
|---|---|---|
| `src/` (root) | process start, app constants, version | `main.rs` (bench flag parse, `adw::Application`), `app.rs`, `version.rs` |
| `src/player/` | mpv engine, options, render, seek coalescing, tracks, subtitles, hwdec, thumbnails, `audio_settings`, `video_adjust`, `screenshot`, `engine_events` (mpv events to `PlayerEvent`); no widgets except `render.rs` | `engine.rs` (+ `engine_keys.rs`, `engine_props.rs`, `engine_tracks.rs`), `options.rs`, `seek_controller.rs`, `thumbs.rs` |
| `src/ui/` | GTK widgets: window, chrome (controls overlay), seek bar, preview card, OSD, menus, input | `window.rs`, `chrome.rs`, `keys.rs`, `seekbar.rs`, `preview.rs` |
| `src/ui/` (window behaviour) | `adaptive` (phone/desktop layout), `window_actions`, `window_geometry`, `ontop`, `inhibit` (idle inhibit), `context_menu`, `snapshot` (screenshot action) | `window_actions.rs`, `adaptive.rs` |
| `src/ui/` (transport row) | `transport` (Previous, Back 10 s, Play/Pause, Forward 10 s, Next, Stop buttons, `run`, the `win.transport-*` menu actions for phone width) | `transport.rs` |
| `src/ui/` (session, lists, dialogs) | `session` (playback session: load, end of file, resume, notices) with pure `session_rules`; `playlist_panel` (+ pure `playlist_math`: drop slot, scroll target), `preferences`, `open_dialogs` | `session.rs`, `session_rules.rs` |
| `src/store/` | JSON persistence under the user dirs: `atomic` (write via temp file + rename), `json`, `config`, `resume` (+ FR-17 `prune`) + `resume_cache`, `window_state`; `attack_tests` holds hostile-input tests | `atomic.rs`, `config.rs`, `resume.rs` |
| `src/mpris/` | MPRIS2 D-Bus service (`org.mpris.MediaPlayer2`): `model` (pure state), `interfaces` (zbus objects) | `mod.rs` |
| `src/playlist.rs`, `src/media_files.rs` | playlist model (order, repeat, shuffle, remove rules); media/subtitle file-type detection and folder scanning | `playlist.rs`, `media_files.rs` |
| `src/keymap.rs` | `ACTIONS` table (ids, labels, default keys), `KeyCombo` text form, `KeyMap` (assign/swap/reset), active map, `AppAction` (GTK accelerators), seek steps, key-repeat guard; no GTK types | `lookup`, `KeyMap` |
| `src/bench/` | `--bench-seek` benchmark inside the real window (scenario, runner, stats, report, audio probe) | `mod.rs` (doc comment defines the verdict rules) |
| `tools/` | `check.sh`, `complexity.sh`, `bench-seek.sh`, `make-testmedia.sh`, `gui-test.sh` + `gui-test/` (harness), `install-data.sh` (desktop/icons/metainfo), `flatpak-build.sh`, `flatpak-sources.sh` (regenerates `cargo-sources.json`) | `check.sh`, `gui-test/harness.py` (`Session`) |
| `packaging/flatpak/` | Flatpak manifest (GNOME runtime, codecs extension `lib/codecs-extra`), vendored `cargo-sources.json`; built by `tools/flatpak-build.sh` (writes the ignored `.build-manifest.yml`) | `io.github.wyrmaster.BlockBuster.yml` |
| `data/` | desktop file and icons (app id `io.github.wyrmaster.BlockBuster`) | see README "Icon" |
| `specs/` | spec-driven development: spec, plan, tasks (+ human-readable twins) | `001-blockbuster-player/plan.md` |
| `.github/` | CI (Fedora 45 container, runs `tools/check.sh`) | `workflows/ci.yml` |

Modules: `src/player/` files ending in `_math` or `_tests`/`test_support` are pure logic or test helpers
(`thumbs_math`, `seek_tests`, `thumbs_tests`); `src/ui/` has the same split (`preview_math`, `seek_math`).

## Key flows

- **Key press**: `ui/keys.rs` (capture-phase controller) -> `keymap::lookup` -> `Engine::perform` (`engine_keys.rs`)
  -> `Outcome` -> OSD message; window-level actions (fullscreen) are handled in `ui/keys.rs` itself; `App` actions (Open, Preferences) are GTK accelerators registered from the map by `keys::apply_shortcuts`. User keys: `store/config.rs` `shortcuts` overrides, `ui/shortcuts_page.rs` (preferences page, key capture), `ui/shortcut_label.rs` (accelerator and label text). Playback goes to
  mpv via `Engine` and `ffi.rs`.
- **Seek bar**: `ui/seekbar.rs` (drag, click, wheel) -> `Engine::seek_absolute` / `seek_relative` ->
  `SeekController` (`seek_controller.rs`, latest wins, one seek in flight) -> `seek.rs` sink -> mpv with the exact
  options from `options.rs`; mpv events (`PlaybackRestart`, ...) come back through the engine event loop into the controller.
- **Hover preview**: `ui/seekbar.rs` hover -> `ui/preview.rs` (`Preview::hover`, `preview_math`) -> `player/thumbs.rs`
  worker (second mpv handle, `vo=null`, keyframe seeks, `screenshot-raw`) -> `thumbs_math::ThumbCache` (bucketed
  cache) -> card picture.
- **File load**: open/drop (`ui/drop.rs`, `main.rs` open handler) -> `Engine::load` -> mpv -> `Event::FileLoaded` ->
  engine hooks (tracks in `engine_tracks.rs`, `SeekController::on_file_loaded`, preview `load` for thumbnails).
- **Benchmark**: `bench::parse_args` (`main.rs`) -> `bench/runner.rs` drives `bench/scenario.rs` seeks through the
  window and waits for the first render after `PlaybackRestart` -> `bench/stats.rs` -> `bench/report.rs`.

## Conventions

- 2-space indent (`.editorconfig`, `rustfmt.toml`); `cargo fmt`, clippy `-D warnings` and `tools/complexity.sh` must pass.
- Complexity limits per function: cognitive 10, cyclomatic 11. Refactor instead of raising limits (`clippy.toml`).
- Widgets stay thin: logic that needs no display lives in plain modules with unit tests (`keymap`, `seek_controller`,
  `*_math`, `timefmt`, `levels`, `tracks`); `ui/` only wires GTK to them.
- `unsafe` only in `player/ffi.rs` (e.g. `mpv_command_async`, C numeric locale). Dependency versions are pinned exactly.
- Spec-driven development: features go through `specs/NNN-name/` (spec, plan, tasks, readable twins) before code.
- All GUI runs (tests, screenshots, benchmark) go through the headless harness and never touch the user's desktop.

## Gotchas

- Exact seeks: `player/options.rs` sets `hr-seek=yes`, `hr-seek-framedrop=no` and `hr-seek-demuxer-offset=0.1`. With
  mpv's default 0, a target just before a keyframe can land on that keyframe up to 2 frames late (B-frame reordering;
  seen on 4K HEVC in Matroska); 0.02 and 0.05 still failed, 0.1 and 0.25 are exact. Cost: decoding starts one GOP earlier
  for targets within 0.1 s after a keyframe. A unit test pins these values.
- mpv shows the first frame at or after the target; exactness checks allow one frame duration.
- The app is single-instance (D-Bus, `HANDLES_OPEN`): a benchmark or test started against a session with a running
  BlockBuster hands off to it. Use `tools/bench-seek.sh` / `tools/gui-test.sh` (private mutter + D-Bus session). A covered
  or locked window gets no frame callbacks and every seek times out.
- Run one benchmark or GUI session at a time; `gui-test.sh` refuses to start while a benchmark runs and benchmarks need
  the GPU alone.
- `/tmp` is tmpfs and small: keep cargo build dirs under `~/.cache` (the harness also creates runtime dirs in `/tmp`).
- ffmpeg-dependent tests skip silently unless `BLOCKBUSTER_REQUIRE_FFMPEG=1`.
- Hardware decoding (`player/hwdec.rs`): the mode comes from preferences; the developer-only env var
  `BLOCKBUSTER_HWDEC_API` (e.g. `vaapi`, `nvdec`) forces that raw mpv API over the mode.
- H.264/HEVC decoders are not in the Flatpak runtime; without the codecs extension `PlayerEvent::NoVideoDecoder` shows
  `NO_DECODER_NOTICE`.
- `plan.md` architecture table may still list modules under other names (`ui/prefs` is `ui/preferences`,
  `integration/*` is `mpris/`); check the index.
