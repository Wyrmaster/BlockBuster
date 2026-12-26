//! mpv options as plain data, so they can be checked without a running player.

use gtk::glib;
use libmpv2::{MpvInitializer, Result};

use super::hwdec::{self, HwDecoding};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OptionValue {
  Text(&'static str),
  Flag(bool),
  Int(i64),
  Float(f64),
  Bytes(u64),
}

/// Renders a value the way mpv's option parser expects it.
pub fn format_value(value: &OptionValue) -> String {
  match value {
    OptionValue::Text(text) => (*text).to_string(),
    OptionValue::Flag(true) => "yes".to_string(),
    OptionValue::Flag(false) => "no".to_string(),
    OptionValue::Int(number) => number.to_string(),
    OptionValue::Float(number) => number.to_string(),
    OptionValue::Bytes(bytes) => format_bytes(*bytes),
  }
}

fn format_bytes(bytes: u64) -> String {
  const MIB: u64 = 1024 * 1024;
  if bytes.is_multiple_of(MIB) {
    format!("{}MiB", bytes / MIB)
  } else {
    bytes.to_string()
  }
}

const MIB: u64 = 1024 * 1024;

pub const OUTPUT_OPTIONS: &[(&str, OptionValue)] = &[
  ("vo", OptionValue::Text("libmpv")),
  // Only local files for now; do not run yt-dlp hooks for URLs.
  ("ytdl", OptionValue::Flag(false)),
  // Without this render() blocks until the frame is due and caps rendering at the video frame rate.
  ("video-timing-offset", OptionValue::Float(0.0)),
];

/// The app has its own controls and shortcuts: mpv's built-in scripts (on-screen controller, stats, console,
/// selector) and its default key bindings stay off, so no mpv overlay or binding appears in the player.
pub const UI_OPTIONS: &[(&str, OptionValue)] = &[
  ("osc", OptionValue::Flag(false)),
  ("input-default-bindings", OptionValue::Flag(false)),
  ("input-vo-keyboard", OptionValue::Flag(false)),
  ("load-stats-overlay", OptionValue::Flag(false)),
  ("load-console", OptionValue::Flag(false)),
  ("load-select", OptionValue::Flag(false)),
];

pub const SEEK_OPTIONS: &[(&str, OptionValue)] = &[
  ("hr-seek", OptionValue::Text("yes")),
  ("hr-seek-framedrop", OptionValue::Flag(false)),
  // New in this project (mpv's default is 0). With 0, a target just before a keyframe can land on that keyframe,
  // up to 2 frames late: the frames before the keyframe in presentation order are stored after it (B-frame
  // reordering) and the demuxer seek starts behind them. Seen on 4K HEVC in Matroska (target 83.942 s, keyframe at
  // 84.0 s, nvdec, after earlier seeks). Measured on that clip: 0.02 s and 0.05 s still fail (0.05 s: 6 of 60
  // targets, always one frame late at keyframe - 1 frame), 0.1 s and 0.25 s are exact (3 runs each, plus HD clips
  // at 0.1 s). Cost: for targets within this offset after a keyframe decoding starts one GOP earlier (up to 4 s of
  // frames on the 4K file, 10 s on a 10 s-keyframe file), so the affected window is offset / GOP length.
  ("hr-seek-demuxer-offset", OptionValue::Float(0.1)),
  ("cache", OptionValue::Text("yes")),
  ("demuxer-max-bytes", OptionValue::Bytes(512 * MIB)),
  ("demuxer-max-back-bytes", OptionValue::Bytes(512 * MIB)),
  ("demuxer-readahead-secs", OptionValue::Int(60)),
  ("vd-lavc-threads", OptionValue::Int(0)),
  ("audio-buffer", OptionValue::Float(0.1)),
  ("keep-open", OptionValue::Flag(true)),
];

/// Sidecar subtitles (AC-4.2): `fuzzy` loads files next to the video whose name contains the video's name (`film.srt`,
/// `film.en.srt`, `film.de.forced.ass`), limited to the formats of the spec.
pub const SUBTITLE_OPTIONS: &[(&str, OptionValue)] = &[
  ("sub-auto", OptionValue::Text("fuzzy")),
  ("sub-auto-exts", OptionValue::Text("srt,ass,ssa,vtt,sub")),
];

pub const DIAGNOSTIC_OPTIONS: &[(&str, OptionValue)] = &[
  ("terminal", OptionValue::Flag(true)),
  ("msg-level", OptionValue::Text("all=warn")),
];

/// The production seek options on a player without window or sound, paused so positions are deterministic.
#[cfg(test)]
pub fn apply_headless(init: &MpvInitializer) -> Result<()> {
  const HEADLESS: &[(&str, &str)] = &[
    ("vo", "null"),
    ("ao", "null"),
    ("mute", "yes"),
    ("pause", "yes"),
    ("hwdec", "no"),
    ("ytdl", "no"),
  ];
  for (name, value) in HEADLESS {
    init.set_option(name, *value)?;
  }
  for (name, value) in SEEK_OPTIONS.iter().chain(SUBTITLE_OPTIONS) {
    init.set_option(name, format_value(value).as_str())?;
  }
  Ok(())
}

#[cfg(test)]
const ALL_TABLES: &[&[(&str, OptionValue)]] = &[
  OUTPUT_OPTIONS,
  UI_OPTIONS,
  SEEK_OPTIONS,
  SUBTITLE_OPTIONS,
  DIAGNOSTIC_OPTIONS,
];

/// Diagnostics are on in debug builds, or when `BLOCKBUSTER_MPV_LOG` is set.
fn diagnostics_enabled() -> bool {
  cfg!(debug_assertions) || std::env::var_os("BLOCKBUSTER_MPV_LOG").is_some()
}

/// `BLOCKBUSTER_MPV_LOG=<level>` (`v`, `debug`, `trace`, ...) raises the log level of every mpv module; any other
/// value (such as `1`) only turns the default diagnostics on.
fn msg_level_override(value: Option<&str>) -> Option<String> {
  const LEVELS: [&str; 7] = ["fatal", "error", "warn", "info", "v", "debug", "trace"];
  let level = value?.trim();
  LEVELS.contains(&level).then(|| format!("all={level}"))
}

pub fn apply(init: &MpvInitializer, hwdec: HwDecoding) -> Result<()> {
  hwdec::apply(init, hwdec)?;
  let diagnostics = diagnostics_enabled().then_some(DIAGNOSTIC_OPTIONS);
  let tables = [OUTPUT_OPTIONS, SEEK_OPTIONS, SUBTITLE_OPTIONS]
    .into_iter()
    .chain(diagnostics);
  for (name, value) in tables.flat_map(|table| table.iter()) {
    init.set_option(name, format_value(value).as_str())?;
  }
  if let Some(level) = msg_level_override(std::env::var("BLOCKBUSTER_MPV_LOG").ok().as_deref()) {
    init.set_option("msg-level", level.as_str())?;
  }
  let unknown = apply_lenient(UI_OPTIONS, |name, value| init.set_option(name, value));
  for name in unknown {
    glib::g_warning!(
      "blockbuster",
      "this mpv does not know the option {name}; skipped"
    );
  }
  Ok(())
}

/// Sets every option of `table` through `set` and returns the names `set` refused. The UI options only switch off
/// mpv's own overlays; an older mpv without one of them (`load-select`) must still start.
fn apply_lenient<E>(
  table: &[(&'static str, OptionValue)],
  mut set: impl FnMut(&str, &str) -> std::result::Result<(), E>,
) -> Vec<&'static str> {
  table
    .iter()
    .filter(|(name, value)| set(name, format_value(value).as_str()).is_err())
    .map(|(name, _)| *name)
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  fn lookup(name: &str) -> Option<String> {
    ALL_TABLES
      .iter()
      .flat_map(|table| table.iter())
      .find(|(key, _)| *key == name)
      .map(|(_, value)| format_value(value))
  }

  #[test]
  fn formats_each_kind() {
    assert_eq!(format_value(&OptionValue::Text("x")), "x");
    assert_eq!(format_value(&OptionValue::Flag(true)), "yes");
    assert_eq!(format_value(&OptionValue::Flag(false)), "no");
    assert_eq!(format_value(&OptionValue::Int(-3)), "-3");
    assert_eq!(format_value(&OptionValue::Float(0.1)), "0.1");
  }

  #[test]
  fn formats_bytes_as_mib_when_exact() {
    assert_eq!(format_value(&OptionValue::Bytes(512 * MIB)), "512MiB");
    assert_eq!(format_value(&OptionValue::Bytes(1000)), "1000");
  }

  #[test]
  fn seek_options_match_the_plan() {
    assert_eq!(lookup("hr-seek").as_deref(), Some("yes"));
    assert_eq!(lookup("hr-seek-framedrop").as_deref(), Some("no"));
    assert_eq!(lookup("hr-seek-demuxer-offset").as_deref(), Some("0.1"));
    assert_eq!(lookup("cache").as_deref(), Some("yes"));
    assert_eq!(lookup("demuxer-max-bytes").as_deref(), Some("512MiB"));
    assert_eq!(lookup("demuxer-max-back-bytes").as_deref(), Some("512MiB"));
    assert_eq!(lookup("demuxer-readahead-secs").as_deref(), Some("60"));
    assert_eq!(lookup("vd-lavc-threads").as_deref(), Some("0"));
    assert_eq!(lookup("audio-buffer").as_deref(), Some("0.1"));
    assert_eq!(lookup("keep-open").as_deref(), Some("yes"));
  }

  #[test]
  fn sidecar_subtitles_are_loaded_by_the_spec_formats() {
    assert_eq!(lookup("sub-auto").as_deref(), Some("fuzzy"));
    let formats = lookup("sub-auto-exts").expect("set");
    let formats: Vec<&str> = formats.split(',').collect();
    assert_eq!(formats, super::super::subtitle_files::SUBTITLE_EXTENSIONS);
  }

  #[test]
  fn output_options_match_the_plan() {
    assert_eq!(lookup("vo").as_deref(), Some("libmpv"));
    assert_eq!(
      lookup("hwdec"),
      None,
      "hwdec comes from the HwDecoding setting"
    );
  }

  #[test]
  fn mpv_builtin_ui_is_off() {
    for name in [
      "osc",
      "input-default-bindings",
      "input-vo-keyboard",
      "load-stats-overlay",
      "load-console",
      "load-select",
    ] {
      assert_eq!(lookup(name).as_deref(), Some("no"), "{name}");
    }
  }

  #[test]
  fn mpv_log_variable_can_raise_the_level() {
    assert_eq!(msg_level_override(Some("v")).as_deref(), Some("all=v"));
    assert_eq!(
      msg_level_override(Some(" debug ")).as_deref(),
      Some("all=debug")
    );
    assert_eq!(msg_level_override(Some("1")), None);
    assert_eq!(msg_level_override(Some("all=trace,x=y")), None);
    assert_eq!(msg_level_override(None), None);
  }

  /// A real mpv accepts every option of every table (mpv 0.41 names; the Flatpak build has Lua, the others need it
  /// for `ytdl` and the script options).
  #[test]
  fn real_mpv_accepts_the_ui_options() {
    let result = libmpv2::Mpv::with_initializer(|init| {
      init.set_option("vo", "null")?;
      init.set_option("ao", "null")?;
      for (name, value) in UI_OPTIONS {
        init.set_option(name, format_value(value).as_str())?;
      }
      Ok(())
    });
    assert!(result.is_ok(), "{:?}", result.err());
  }

  #[test]
  fn an_unknown_ui_option_is_skipped_and_the_rest_still_apply() {
    let mut applied = Vec::new();
    let unknown = apply_lenient(UI_OPTIONS, |name, _| {
      if name == "load-select" {
        return Err(());
      }
      applied.push(name.to_string());
      Ok(())
    });
    assert_eq!(unknown, ["load-select"]);
    assert_eq!(applied.len(), UI_OPTIONS.len() - 1);
  }

  #[test]
  fn option_names_are_unique() {
    let mut names: Vec<&str> = ALL_TABLES
      .iter()
      .flat_map(|table| table.iter())
      .map(|(name, _)| *name)
      .collect();
    let total = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), total);
  }
}
