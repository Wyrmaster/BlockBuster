//! The user's preferences in `config.json` (seek steps, decoding, subtitle size, resume). A missing file gives the
//! defaults; an unreadable one is moved aside to `config.json.corrupt` and also gives the defaults; a single bad or
//! missing field falls back to its default without touching the others. No GTK types: the preferences window edits a
//! `Config` value and calls `save`.

use gtk::glib;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::atomic;
use super::json::{self, Json};
use crate::keymap::{self, KeyCombo, KeyMap, SeekStep, SeekSteps};
use crate::player::hwdec::HwDecoding;
use crate::player::subtitle_settings::SubtitleSettings;

const FILE_NAME: &str = "config.json";
const APP_DIR: &str = "blockbuster";

const SEEK_SMALL: &str = "seek_small_s";
const SEEK_MEDIUM: &str = "seek_medium_s";
const SEEK_LARGE: &str = "seek_large_s";
const HWDEC: &str = "hwdec";
const SUBTITLE_SIZE: &str = "subtitle_size_percent";
const RESUME: &str = "resume";
const NORMALIZE: &str = "normalize_loudness";
const FOLDER_SIBLINGS: &str = "load_folder_siblings";
const SHORTCUTS: &str = "shortcuts";

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
  pub seek_steps: SeekSteps,
  /// `None` until the user picks a decoding mode; then `BLOCKBUSTER_HWDEC` (developer override) or auto applies.
  pub hwdec: Option<HwDecoding>,
  pub subtitles: SubtitleSettings,
  /// Remember and restore the playback position of each file (AC-5.5).
  pub resume: bool,
  /// Even out loud and quiet parts and lift quiet files (`dynaudnorm`); on by default, it changes the dynamics.
  pub normalize_loudness: bool,
  /// Opening one video queues the other videos of its folder (FR-16).
  pub load_folder_siblings: bool,
  /// The keys of every action (FR-13). Only the differences from the defaults are stored in the file.
  pub shortcuts: KeyMap,
}

impl Default for Config {
  fn default() -> Self {
    Self {
      seek_steps: SeekSteps::default(),
      hwdec: None,
      subtitles: SubtitleSettings::default(),
      resume: true,
      normalize_loudness: true,
      load_folder_siblings: true,
      shortcuts: KeyMap::default(),
    }
  }
}

impl Config {
  /// The decoding mode to start the engine with: the stored preference wins over `BLOCKBUSTER_HWDEC`.
  pub fn effective_hwdec(&self) -> HwDecoding {
    self.hwdec.unwrap_or_else(HwDecoding::from_env)
  }

  /// `$XDG_CONFIG_HOME/blockbuster/config.json` (usually `~/.config/blockbuster/config.json`).
  pub fn default_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
      .map(PathBuf::from)
      .filter(|dir| dir.is_absolute())
      .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
      .unwrap_or_else(std::env::temp_dir);
    base.join(APP_DIR).join(FILE_NAME)
  }

  /// Loads the config from the default path; never fails (see the module comment).
  pub fn load() -> Self {
    Self::load_from(&Self::default_path())
  }

  /// Saves the config to the default path.
  pub fn save(&self) -> io::Result<()> {
    self.save_to(&Self::default_path())
  }

  pub fn load_from(path: &Path) -> Self {
    match fs::read_to_string(path) {
      Ok(text) => Self::from_text(&text).unwrap_or_else(|| {
        atomic::quarantine(path);
        Self::default()
      }),
      Err(error) => {
        if error.kind() == io::ErrorKind::InvalidData {
          atomic::quarantine(path);
        } else if error.kind() != io::ErrorKind::NotFound {
          glib::g_warning!("blockbuster", "could not read {}: {error}", path.display());
        }
        Self::default()
      }
    }
  }

  pub fn save_to(&self, path: &Path) -> io::Result<()> {
    atomic::write_atomic(path, &self.render())
  }

  fn from_text(text: &str) -> Option<Self> {
    let root = json::parse(text)?;
    matches!(root, Json::Obj(_)).then(|| Self::from_json(&root))
  }

  fn from_json(root: &Json) -> Self {
    let defaults = Self::default();
    let seek = |key: &str, step: SeekStep| {
      number(root, key).unwrap_or_else(|| defaults.seek_steps.seconds(step))
    };
    Self {
      seek_steps: SeekSteps::new(
        seek(SEEK_SMALL, SeekStep::Small),
        seek(SEEK_MEDIUM, SeekStep::Medium),
        seek(SEEK_LARGE, SeekStep::Large),
      ),
      hwdec: root
        .get(HWDEC)
        .and_then(Json::as_str)
        .and_then(HwDecoding::parse),
      subtitles: number(root, SUBTITLE_SIZE).map_or(defaults.subtitles, |percent| {
        SubtitleSettings::new(percent.round() as u32)
      }),
      resume: match root.get(RESUME) {
        Some(Json::Bool(flag)) => *flag,
        _ => defaults.resume,
      },
      normalize_loudness: match root.get(NORMALIZE) {
        Some(Json::Bool(flag)) => *flag,
        _ => defaults.normalize_loudness,
      },
      load_folder_siblings: match root.get(FOLDER_SIBLINGS) {
        Some(Json::Bool(flag)) => *flag,
        _ => defaults.load_folder_siblings,
      },
      shortcuts: shortcuts_from(root),
    }
  }

  fn render(&self) -> String {
    let steps = &self.seek_steps;
    let mut members = vec![
      (
        SEEK_SMALL.to_string(),
        Json::Num(steps.seconds(SeekStep::Small)),
      ),
      (
        SEEK_MEDIUM.to_string(),
        Json::Num(steps.seconds(SeekStep::Medium)),
      ),
      (
        SEEK_LARGE.to_string(),
        Json::Num(steps.seconds(SeekStep::Large)),
      ),
      (
        SUBTITLE_SIZE.to_string(),
        Json::Num(f64::from(self.subtitles.size_percent)),
      ),
      (RESUME.to_string(), Json::Bool(self.resume)),
      (NORMALIZE.to_string(), Json::Bool(self.normalize_loudness)),
      (
        FOLDER_SIBLINGS.to_string(),
        Json::Bool(self.load_folder_siblings),
      ),
    ];
    if let Some(hwdec) = self.hwdec {
      members.push((HWDEC.to_string(), Json::Str(hwdec.name().to_string())));
    }
    let overrides = self.shortcuts.overrides();
    if !overrides.is_empty() {
      members.push((SHORTCUTS.to_string(), shortcuts_to_json(&overrides)));
    }
    Json::Obj(members).to_json_string()
  }
}

fn number(root: &Json, key: &str) -> Option<f64> {
  root
    .get(key)
    .and_then(Json::as_f64)
    .filter(|value| value.is_finite())
}

/// The `shortcuts` object: only entries that are well formed count, so a damaged entry leaves that action on its
/// default (AC-13.7). An empty list clears the action.
fn shortcuts_from(root: &Json) -> KeyMap {
  let Some(Json::Obj(members)) = root.get(SHORTCUTS) else {
    return KeyMap::default();
  };
  let overrides: Vec<(&str, Vec<KeyCombo>)> = members
    .iter()
    .filter_map(|(id, value)| Some((id.as_str(), combos_from(value.as_array()?)?)))
    .collect();
  KeyMap::with_overrides(&overrides)
}

/// `None` when the list has entries but none of them is a usable key.
fn combos_from(items: &[Json]) -> Option<Vec<KeyCombo>> {
  let combos: Vec<KeyCombo> = items
    .iter()
    .filter_map(Json::as_str)
    .filter_map(keymap::parse_combo)
    .filter(|&combo| !KeyMap::reserved(combo))
    .collect();
  (items.is_empty() || !combos.is_empty()).then_some(combos)
}

fn shortcuts_to_json(overrides: &[(&'static str, Vec<KeyCombo>)]) -> Json {
  Json::Obj(
    overrides
      .iter()
      .map(|(id, combos)| {
        let keys = combos
          .iter()
          .map(|&combo| Json::Str(keymap::format_combo(combo)))
          .collect();
        ((*id).to_string(), Json::Arr(keys))
      })
      .collect(),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  fn tempdir(name: &str) -> PathBuf {
    let dir =
      std::env::temp_dir().join(format!("blockbuster-config-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
  }

  fn custom() -> Config {
    Config {
      seek_steps: SeekSteps::new(2.0, 15.5, 300.0),
      hwdec: Some(HwDecoding::Software),
      subtitles: SubtitleSettings::new(150),
      resume: false,
      normalize_loudness: false,
      load_folder_siblings: false,
      shortcuts: KeyMap::with_overrides(&[
        ("seek-forward-small", vec![combo("right"), combo("d")]),
        ("toggle-mute", Vec::new()),
      ]),
    }
  }

  fn combo(text: &str) -> KeyCombo {
    keymap::parse_combo(text).expect("valid combo")
  }

  #[test]
  fn a_missing_file_gives_the_defaults() {
    let dir = tempdir("missing");
    assert_eq!(Config::load_from(&dir.join(FILE_NAME)), Config::default());
  }

  #[test]
  fn the_defaults_match_the_spec() {
    let config = Config::default();
    assert_eq!(config.seek_steps.seconds(SeekStep::Small), 5.0);
    assert_eq!(config.seek_steps.seconds(SeekStep::Medium), 30.0);
    assert_eq!(config.seek_steps.seconds(SeekStep::Large), 60.0);
    assert_eq!(config.hwdec, None);
    assert!(config.resume);
    assert!(config.normalize_loudness);
    assert!(config.load_folder_siblings);
  }

  #[test]
  fn saved_values_load_back() {
    let path = tempdir("roundtrip").join("sub").join(FILE_NAME);
    custom().save_to(&path).unwrap();
    assert_eq!(Config::load_from(&path), custom());
  }

  #[test]
  fn an_unset_hwdec_stays_unset() {
    let path = tempdir("unset").join(FILE_NAME);
    Config::default().save_to(&path).unwrap();
    assert_eq!(Config::load_from(&path).hwdec, None);
  }

  #[test]
  fn every_hwdec_mode_round_trips() {
    let path = tempdir("modes").join(FILE_NAME);
    for mode in [HwDecoding::Auto, HwDecoding::Hardware, HwDecoding::Software] {
      let config = Config {
        hwdec: Some(mode),
        ..Config::default()
      };
      config.save_to(&path).unwrap();
      assert_eq!(Config::load_from(&path).hwdec, Some(mode));
    }
  }

  #[test]
  fn the_stored_hwdec_wins_over_the_environment_default() {
    let config = Config {
      hwdec: Some(HwDecoding::Hardware),
      ..Config::default()
    };
    assert_eq!(config.effective_hwdec(), HwDecoding::Hardware);
  }

  #[test]
  fn a_corrupt_file_is_moved_aside_and_defaults_are_used() {
    for (index, bad) in ["", "{", "not json", "[1,2]", "42", "{\"resume\":"]
      .into_iter()
      .enumerate()
    {
      let dir = tempdir(&format!("corrupt{index}"));
      let path = dir.join(FILE_NAME);
      fs::write(&path, bad).unwrap();
      assert_eq!(Config::load_from(&path), Config::default(), "{bad:?}");
      assert!(!path.exists());
      assert_eq!(
        fs::read_to_string(dir.join("config.json.corrupt")).unwrap(),
        bad
      );
      custom().save_to(&path).unwrap();
      assert_eq!(Config::load_from(&path), custom());
    }
  }

  #[test]
  fn a_file_that_is_not_utf8_is_moved_aside() {
    let dir = tempdir("binary");
    let path = dir.join(FILE_NAME);
    fs::write(&path, [0xff, 0xfe, 0x00, 0x80]).unwrap();
    assert_eq!(Config::load_from(&path), Config::default());
    assert!(!path.exists());
    assert_eq!(
      fs::read(dir.join("config.json.corrupt")).unwrap(),
      [0xff, 0xfe, 0x00, 0x80]
    );
  }

  #[test]
  fn bad_fields_fall_back_one_by_one() {
    let path = tempdir("fields").join(FILE_NAME);
    fs::write(
      &path,
      r#"{"seek_small_s":"x","seek_medium_s":20,"seek_large_s":null,"hwdec":"warp","subtitle_size_percent":true,"resume":0,"extra":[1]}"#,
    )
    .unwrap();
    let config = Config::load_from(&path);
    assert_eq!(config.seek_steps, SeekSteps::new(5.0, 20.0, 60.0));
    assert_eq!(config.hwdec, None);
    assert_eq!(config.subtitles, SubtitleSettings::default());
    assert!(config.resume);
    assert!(path.exists());
  }

  #[test]
  fn the_folder_siblings_switch_defaults_on_and_keeps_its_value() {
    let path = tempdir("siblings").join(FILE_NAME);
    for (text, expected) in [
      (r#"{"resume":false}"#, true),
      (r#"{"load_folder_siblings":"no"}"#, true),
      (r#"{"load_folder_siblings":false}"#, false),
      (r#"{"load_folder_siblings":true}"#, true),
    ] {
      fs::write(&path, text).unwrap();
      assert_eq!(Config::load_from(&path).load_folder_siblings, expected);
    }
    let off = Config {
      load_folder_siblings: false,
      ..Config::default()
    };
    off.save_to(&path).unwrap();
    assert!(!Config::load_from(&path).load_folder_siblings);
  }

  #[test]
  fn out_of_range_values_are_clamped() {
    let path = tempdir("clamp").join(FILE_NAME);
    fs::write(
      &path,
      r#"{"seek_small_s":0,"seek_medium_s":99999,"seek_large_s":-5,"subtitle_size_percent":9000}"#,
    )
    .unwrap();
    let config = Config::load_from(&path);
    assert_eq!(config.seek_steps, SeekSteps::new(1.0, 600.0, 1.0));
    assert_eq!(config.subtitles.size_percent, SubtitleSettings::MAX_PERCENT);
  }

  #[test]
  fn negative_subtitle_sizes_are_clamped_to_the_minimum() {
    let path = tempdir("negative").join(FILE_NAME);
    fs::write(&path, r#"{"subtitle_size_percent":-40}"#).unwrap();
    assert_eq!(
      Config::load_from(&path).subtitles.size_percent,
      SubtitleSettings::MIN_PERCENT
    );
  }

  #[test]
  fn saving_over_an_existing_file_replaces_it() {
    let path = tempdir("replace").join(FILE_NAME);
    Config::default().save_to(&path).unwrap();
    custom().save_to(&path).unwrap();
    assert_eq!(Config::load_from(&path), custom());
  }

  fn shortcuts_of(text: &str) -> KeyMap {
    let path = tempdir("shortcuts").join(FILE_NAME);
    fs::write(&path, text).unwrap();
    Config::load_from(&path).shortcuts
  }

  #[test]
  fn the_default_config_stores_no_shortcuts() {
    let path = tempdir("small").join(FILE_NAME);
    Config::default().save_to(&path).unwrap();
    assert!(!fs::read_to_string(&path).unwrap().contains(SHORTCUTS));
    assert_eq!(Config::load_from(&path).shortcuts, KeyMap::default());
  }

  #[test]
  fn only_the_changed_actions_are_stored() {
    let path = tempdir("overrides").join(FILE_NAME);
    custom().save_to(&path).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(
      text.contains(r#""seek-forward-small":["right","d"]"#),
      "{text}"
    );
    assert!(text.contains(r#""toggle-mute":[]"#), "{text}");
    assert!(!text.contains("toggle-pause"));
  }

  #[test]
  fn a_cleared_action_stays_cleared_and_a_missing_one_is_default() {
    let map =
      shortcuts_of(r#"{"shortcuts":{"toggle-mute":[],"seek-forward-small":["right","d"]}}"#);
    assert!(map.keys(keymap::Action::ToggleMute).is_empty());
    assert_eq!(
      map
        .keys(keymap::Action::Seek(
          keymap::Direction::Forward,
          SeekStep::Small
        ))
        .len(),
      2
    );
    assert!(map.is_default(keymap::Action::TogglePause));
  }

  #[test]
  fn damaged_shortcut_entries_are_ignored_one_by_one() {
    let map = shortcuts_of(
      r#"{"shortcuts":{"nope":["x"],"toggle-mute":"m","toggle-pause":["alt+p","???"],
      "speed-faster":["alt+c"],"speed-slower":[5,null],"frame-forward":["q"]}}"#,
    );
    assert!(map.is_default(keymap::Action::ToggleMute));
    assert!(map.is_default(keymap::Action::TogglePause));
    assert!(map.is_default(keymap::Action::Speed(keymap::SpeedChange::Faster)));
    assert!(map.is_default(keymap::Action::Speed(keymap::SpeedChange::Slower)));
    assert_eq!(
      map.keys(keymap::Action::Frame(keymap::Direction::Forward)),
      [combo("q")]
    );
  }

  #[test]
  fn a_damaged_shortcuts_object_never_fails_the_load() {
    for text in [
      r#"{"shortcuts":5}"#,
      r#"{"shortcuts":[1,2]}"#,
      r#"{"shortcuts":null}"#,
      r#"{"shortcuts":"x"}"#,
    ] {
      let path = tempdir("damaged").join(FILE_NAME);
      fs::write(&path, text).unwrap();
      let config = Config::load_from(&path);
      assert_eq!(config, Config::default(), "{text}");
      assert!(path.exists());
    }
  }

  #[test]
  fn a_key_claimed_by_two_overrides_goes_to_one_action() {
    let map = shortcuts_of(r#"{"shortcuts":{"toggle-mute":["q"],"speed-faster":["q"]}}"#);
    assert_eq!(map.conflict(combo("q")), Some(keymap::Action::ToggleMute));
    assert!(map
      .keys(keymap::Action::Speed(keymap::SpeedChange::Faster))
      .is_empty());
  }
}
