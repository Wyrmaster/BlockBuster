//! Resume positions (FR-5, AC-5.3, AC-5.4): which file was left where, plus its audio and subtitle track.
//!
//! Pure logic and a JSON file, no GTK and no mpv. The caller supplies the clock (unix seconds) and the duration.
//! The file is written atomically (temp file in the same folder, fsync, rename), so a kill leaves the old file intact.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gtk::glib;

use super::atomic;
use super::json::{self, Json};

/// Oldest entries are dropped beyond this many.
pub const MAX_ENTRIES: usize = 5000;
/// Playback is resumed this many seconds before the saved position.
pub const REWIND_SECS: f64 = 3.0;
/// Nothing is resumed if less than this was played, or less than this is left.
pub const MIN_PLAYED_SECS: f64 = 30.0;
pub const MIN_LEFT_SECS: f64 = 30.0;
/// The player saves at least this often while playing (the timer lives in the window code).
pub const SAVE_INTERVAL_SECS: u64 = 10;

/// FR-17: positions older than this many days are forgotten (0 = never).
pub const DEFAULT_FORGET_DAYS: u32 = 7;
pub const MAX_FORGET_DAYS: u32 = 3650;
/// FR-17: positions at or beyond this percent of the video's length count as watched and are forgotten.
pub const DEFAULT_WATCHED_PERCENT: u32 = 95;
pub const MIN_WATCHED_PERCENT: u32 = 50;
pub const MAX_WATCHED_PERCENT: u32 = 100;
const DAY_SECS: u64 = 86_400;

const FORMAT_VERSION: f64 = 1.0;

/// The two limits of FR-17.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PruneRules {
  /// Forget positions saved more than this many days ago; 0 means never.
  pub days: u32,
  /// Forget positions at or beyond this percent of the video's length.
  pub percent: u32,
}

impl Default for PruneRules {
  fn default() -> Self {
    Self {
      days: DEFAULT_FORGET_DAYS,
      percent: DEFAULT_WATCHED_PERCENT,
    }
  }
}

impl PruneRules {
  /// A value outside its range falls back to its default (AC-17.7).
  pub fn new(days: u32, percent: u32) -> Self {
    let defaults = Self::default();
    Self {
      days: if days <= MAX_FORGET_DAYS {
        days
      } else {
        defaults.days
      },
      percent: if (MIN_WATCHED_PERCENT..=MAX_WATCHED_PERCENT).contains(&percent) {
        percent
      } else {
        defaults.percent
      },
    }
  }

  /// Saved more than `days` days before `now`.
  pub fn is_old(&self, saved: u64, now: u64) -> bool {
    self.days > 0 && now.saturating_sub(saved) > u64::from(self.days) * DAY_SECS
  }

  /// At or beyond the percent limit; false when the length is not known, not finite or not above zero.
  pub fn is_watched(&self, position: f64, duration: Option<f64>) -> bool {
    duration.is_some_and(|duration| {
      duration.is_finite()
        && duration > 0.0
        && position * 100.0 >= duration * f64::from(self.percent)
    })
  }

  fn applies(&self, entry: &ResumeEntry, now: u64) -> bool {
    self.is_old(entry.saved, now) || self.is_watched(entry.position, entry.duration)
  }
}

/// Splits `entries` into the ones to keep and the number removed: entries that are old or watched go, unless
/// `exists` says their file is gone (the drive may be unplugged, AC-17.6). `exists` is asked only for entries the
/// rules would remove.
pub fn prune(
  entries: Vec<ResumeEntry>,
  now: u64,
  rules: PruneRules,
  exists: impl Fn(&str) -> bool,
) -> (Vec<ResumeEntry>, usize) {
  let total = entries.len();
  let kept: Vec<ResumeEntry> = entries
    .into_iter()
    .filter(|entry| !rules.applies(entry, now) || !exists(&entry.path))
    .collect();
  let removed = total - kept.len();
  (kept, removed)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResumeEntry {
  /// Canonical path of the file.
  pub path: String,
  pub position: f64,
  pub audio: Option<i64>,
  pub subtitle: Option<i64>,
  /// Unix seconds of the last save.
  pub saved: u64,
  /// Length of the video in seconds, when known (FR-17); entries of earlier versions have none.
  pub duration: Option<f64>,
}

impl ResumeEntry {
  fn to_json(&self) -> Json {
    let mut members = vec![
      ("path".into(), Json::Str(self.path.clone())),
      ("position".into(), Json::Num(self.position)),
      (
        "aid".into(),
        self.audio.map_or(Json::Null, |n| Json::Num(n as f64)),
      ),
      (
        "sid".into(),
        self.subtitle.map_or(Json::Null, |n| Json::Num(n as f64)),
      ),
      ("saved".into(), Json::Num(self.saved as f64)),
    ];
    if let Some(duration) = self.duration {
      members.push(("duration".into(), Json::Num(duration)));
    }
    Json::Obj(members)
  }

  fn from_json(value: &Json) -> Option<Self> {
    let position = value.get("position")?.as_f64()?;
    if !valid_position(position) {
      return None;
    }
    Some(Self {
      path: value.get("path")?.as_str()?.to_string(),
      position,
      audio: value.get("aid").and_then(Json::as_f64).map(|n| n as i64),
      subtitle: value.get("sid").and_then(Json::as_f64).map(|n| n as i64),
      saved: value
        .get("saved")
        .and_then(Json::as_f64)
        .map_or(0, |n| n.max(0.0) as u64),
      duration: value
        .get("duration")
        .and_then(Json::as_f64)
        .filter(|duration| valid_duration(*duration)),
    })
  }
}

fn valid_position(position: f64) -> bool {
  position.is_finite() && position >= 0.0
}

fn valid_duration(duration: f64) -> bool {
  duration.is_finite() && duration > 0.0
}

/// The position to start at for a saved `position` in a file of `duration` seconds, or `None` to start at the beginning.
pub fn resume_position(position: f64, duration: f64) -> Option<f64> {
  if !valid_position(position) || !duration.is_finite() {
    return None;
  }
  if position < MIN_PLAYED_SECS || duration - position < MIN_LEFT_SECS {
    return None;
  }
  Some(position - REWIND_SECS)
}

/// The resume file below the data folder: an absolute `xdg_data_home`, else `home/.local/share`, else `fallback`.
fn path_in(xdg_data_home: Option<OsString>, home: Option<OsString>, fallback: PathBuf) -> PathBuf {
  let base = xdg_data_home
    .map(PathBuf::from)
    .filter(|dir| dir.is_absolute())
    .or_else(|| home.map(|home| PathBuf::from(home).join(".local/share")))
    .unwrap_or(fallback);
  base.join("blockbuster").join("resume.json")
}

/// All saved positions, least recently saved first.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ResumeStore {
  entries: Vec<ResumeEntry>,
}

impl ResumeStore {
  pub fn new() -> Self {
    Self::default()
  }

  /// `$XDG_DATA_HOME/blockbuster/resume.json` (usually `~/.local/share/blockbuster/resume.json`).
  pub fn default_path() -> PathBuf {
    path_in(
      std::env::var_os("XDG_DATA_HOME"),
      std::env::var_os("HOME"),
      std::env::temp_dir(),
    )
  }

  /// Reads the file; a missing or unreadable file gives an empty store, bad entries are skipped. A file that exists
  /// but is not a resume file is moved aside to `<name>.corrupt` first, so the next save does not destroy it.
  pub fn load(path: &Path) -> Self {
    let text = match fs::read_to_string(path) {
      Ok(text) => text,
      Err(error) => {
        if error.kind() == io::ErrorKind::InvalidData {
          atomic::quarantine(path);
        } else if error.kind() != io::ErrorKind::NotFound {
          glib::g_warning!("blockbuster", "could not read {}: {error}", path.display());
        }
        return Self::new();
      }
    };
    Self::parse(&text).unwrap_or_else(|| {
      atomic::quarantine(path);
      Self::new()
    })
  }

  #[allow(dead_code, reason = "used by tests and tools only")]
  pub fn from_json_str(text: &str) -> Self {
    Self::parse(text).unwrap_or_default()
  }

  fn parse(text: &str) -> Option<Self> {
    let root = json::parse(text)?;
    let list = root.get("entries")?.as_array()?;
    let mut store = Self::new();
    for entry in list.iter().filter_map(ResumeEntry::from_json) {
      store.put(entry);
    }
    Some(store)
  }

  pub fn to_json_string(&self) -> String {
    Json::Obj(vec![
      ("version".into(), Json::Num(FORMAT_VERSION)),
      (
        "entries".into(),
        Json::Arr(self.entries.iter().map(ResumeEntry::to_json).collect()),
      ),
    ])
    .to_json_string()
  }

  /// Writes the file atomically; creates the parent folder if needed.
  pub fn save(&self, path: &Path) -> io::Result<()> {
    atomic::write_atomic(path, &self.to_json_string())
  }

  #[allow(dead_code, reason = "used by tests and tools only")]
  pub fn len(&self) -> usize {
    self.entries.len()
  }

  #[allow(dead_code, reason = "used by tests and tools only")]
  pub fn is_empty(&self) -> bool {
    self.entries.is_empty()
  }

  pub fn get(&self, file: &str) -> Option<&ResumeEntry> {
    self.entries.iter().find(|e| e.path == file)
  }

  /// Where to start `file` (of `duration` seconds), applying the 3 s / 30 s rules.
  pub fn start_position(&self, file: &str, duration: f64) -> Option<f64> {
    resume_position(self.get(file)?.position, duration)
  }

  /// Saves the position of `file` (called on the 10 s timer, pause, seek and quit); keeps its saved tracks.
  /// Invalid positions (NaN, negative) are ignored. A known `duration` is stored with it (FR-17); `None` keeps the
  /// length stored before.
  pub fn record_position(&mut self, file: &str, position: f64, duration: Option<f64>, now: u64) {
    if !valid_position(position) {
      return;
    }
    let mut entry = self.take(file).unwrap_or_else(|| blank(file));
    entry.position = position;
    entry.duration = duration
      .filter(|duration| valid_duration(*duration))
      .or(entry.duration);
    entry.saved = now;
    self.put(entry);
  }

  /// Remembers the audio and subtitle track of `file` (T-20); `None` means off or default.
  pub fn record_tracks(&mut self, file: &str, audio: Option<i64>, subtitle: Option<i64>, now: u64) {
    let mut entry = self.take(file).unwrap_or_else(|| blank(file));
    entry.audio = audio;
    entry.subtitle = subtitle;
    entry.saved = now;
    self.put(entry);
  }

  pub fn remove(&mut self, file: &str) {
    self.entries.retain(|e| e.path != file);
  }

  /// Applies the FR-17 rules; returns how many entries were removed (see `prune`).
  pub fn prune(&mut self, now: u64, rules: PruneRules, exists: impl Fn(&str) -> bool) -> usize {
    let (kept, removed) = prune(std::mem::take(&mut self.entries), now, rules, exists);
    self.entries = kept;
    removed
  }

  /// "Clear saved positions" (AC-5.5).
  pub fn clear(&mut self) {
    self.entries.clear();
  }

  fn take(&mut self, file: &str) -> Option<ResumeEntry> {
    let index = self.entries.iter().position(|e| e.path == file)?;
    Some(self.entries.remove(index))
  }

  /// Appends as the newest entry (replacing one for the same file) and drops the oldest beyond the cap.
  fn put(&mut self, entry: ResumeEntry) {
    self.remove(&entry.path);
    self.entries.push(entry);
    if self.entries.len() > MAX_ENTRIES {
      let excess = self.entries.len() - MAX_ENTRIES;
      self.entries.drain(..excess);
    }
  }
}

fn blank(file: &str) -> ResumeEntry {
  ResumeEntry {
    path: file.to_string(),
    position: 0.0,
    audio: None,
    subtitle: None,
    saved: 0,
    duration: None,
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn data_path_follows_xdg_then_home_then_fallback() {
    let tail = "blockbuster/resume.json";
    let os = |text: &str| Some(OsString::from(text));
    let fallback = PathBuf::from("/tmp");
    assert_eq!(
      path_in(os("/x"), os("/h"), fallback.clone()),
      Path::new("/x").join(tail)
    );
    assert_eq!(
      path_in(os("rel"), os("/h"), fallback.clone()),
      Path::new("/h/.local/share").join(tail)
    );
    assert_eq!(
      path_in(None, os("/h"), fallback.clone()),
      Path::new("/h/.local/share").join(tail)
    );
    assert_eq!(path_in(None, None, fallback), Path::new("/tmp").join(tail));
  }
  use std::path::PathBuf;

  fn tmp(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.tmp", path.display()))
  }

  fn temp_dir(name: &str) -> PathBuf {
    let dir =
      std::env::temp_dir().join(format!("blockbuster-resume-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
  }

  #[test]
  fn rules_rewind_three_seconds() {
    assert_eq!(resume_position(100.0, 3600.0), Some(97.0));
    assert_eq!(resume_position(30.0, 3600.0), Some(27.0));
  }

  #[test]
  fn rules_start_over_when_little_was_played() {
    assert_eq!(resume_position(29.9, 3600.0), None);
    assert_eq!(resume_position(0.0, 3600.0), None);
  }

  #[test]
  fn rules_start_over_when_little_is_left() {
    assert_eq!(resume_position(3570.0, 3600.0), Some(3567.0));
    assert_eq!(resume_position(3570.1, 3600.0), None);
    assert_eq!(resume_position(3600.0, 3600.0), None);
  }

  #[test]
  fn rules_reject_bad_numbers() {
    assert_eq!(resume_position(f64::NAN, 100.0), None);
    assert_eq!(resume_position(50.0, f64::NAN), None);
    assert_eq!(resume_position(-5.0, 100.0), None);
    assert_eq!(resume_position(50.0, f64::INFINITY), None);
  }

  #[test]
  fn short_file_never_resumes() {
    assert_eq!(resume_position(40.0, 50.0), None);
  }

  #[test]
  fn store_gives_start_position_for_known_file() {
    let mut store = ResumeStore::new();
    store.record_position("/a.mkv", 500.0, None, 1);
    assert_eq!(store.start_position("/a.mkv", 3600.0), Some(497.0));
    assert_eq!(store.start_position("/b.mkv", 3600.0), None);
  }

  #[test]
  fn record_ignores_invalid_positions() {
    let mut store = ResumeStore::new();
    store.record_position("/a", f64::NAN, None, 1);
    store.record_position("/a", -1.0, None, 1);
    assert!(store.is_empty());
  }

  #[test]
  fn tracks_survive_position_updates() {
    let mut store = ResumeStore::new();
    store.record_tracks("/a", Some(2), None, 1);
    store.record_position("/a", 100.0, None, 2);
    let entry = store.get("/a").unwrap();
    assert_eq!(
      (entry.audio, entry.subtitle, entry.position, entry.saved),
      (Some(2), None, 100.0, 2)
    );
    assert_eq!(store.len(), 1);
  }

  #[test]
  fn cap_drops_oldest_and_update_refreshes_age() {
    let mut store = ResumeStore::new();
    for i in 0..MAX_ENTRIES {
      store.record_position(&format!("/f{i}"), 60.0, None, i as u64);
    }
    store.record_position("/f0", 70.0, None, 9999);
    store.record_position("/new", 60.0, None, 10_000);
    assert_eq!(store.len(), MAX_ENTRIES);
    assert!(store.get("/f0").is_some());
    assert!(store.get("/f1").is_none());
    assert!(store.get("/new").is_some());
  }

  #[test]
  fn loading_an_oversized_file_keeps_the_newest() {
    let mut big = ResumeStore::new();
    for i in 0..(MAX_ENTRIES + 10) {
      big.entries.push(ResumeEntry {
        saved: i as u64,
        ..blank(&format!("/f{i}"))
      });
    }
    let loaded = ResumeStore::from_json_str(&big.to_json_string());
    assert_eq!(loaded.len(), MAX_ENTRIES);
    assert!(loaded.get("/f9").is_none());
    assert!(loaded.get("/f10").is_some());
  }

  #[test]
  fn json_round_trip_keeps_everything() {
    let mut store = ResumeStore::new();
    store.record_position("/music/ä \"quoted\" 😀.mkv", 123.456, None, 1_700_000_000);
    store.record_tracks("/b.mp4", Some(1), Some(3), 5);
    assert_eq!(ResumeStore::from_json_str(&store.to_json_string()), store);
  }

  #[test]
  fn corrupt_content_gives_empty_store() {
    for text in [
      "",
      "garbage",
      "{\"entries\": 5}",
      "[1,2]",
      "{\"entries\":[{\"path\":1}]}",
      "{\"entries\":[",
    ] {
      assert!(ResumeStore::from_json_str(text).is_empty(), "{text}");
    }
  }

  #[test]
  fn bad_entries_are_skipped_good_ones_kept() {
    let text =
      r#"{"entries":[{"path":"/a","position":-1},{"path":"/b","position":50},5,{"position":3}]}"#;
    let store = ResumeStore::from_json_str(text);
    assert_eq!(store.len(), 1);
    assert!(store.get("/b").is_some());
  }

  #[test]
  fn save_and_load_round_trip_leaves_no_temp_file() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("sub").join("resume.json");
    let mut store = ResumeStore::new();
    store.record_position("/a", 90.0, None, 7);
    store.save(&path).unwrap();
    assert_eq!(ResumeStore::load(&path), store);
    assert!(!tmp(&path).exists());
    fs::remove_dir_all(dir).unwrap();
  }

  #[test]
  fn missing_file_gives_empty_store() {
    assert!(ResumeStore::load(Path::new("/nonexistent/blockbuster/resume.json")).is_empty());
  }

  #[test]
  fn crash_while_writing_leaves_old_file_intact() {
    let dir = temp_dir("crash");
    let path = dir.join("resume.json");
    let mut store = ResumeStore::new();
    store.record_position("/a", 90.0, None, 1);
    store.save(&path).unwrap();
    // Simulate a kill in the middle of the next save: a truncated temp file exists, the rename never happened.
    let mut newer = store.clone();
    newer.record_position("/a", 200.0, None, 2);
    let json = newer.to_json_string();
    fs::write(tmp(&path), &json.as_bytes()[..json.len() / 2]).unwrap();
    assert_eq!(ResumeStore::load(&path), store);
    // The next save replaces the stale temp file and succeeds.
    newer.save(&path).unwrap();
    assert_eq!(ResumeStore::load(&path), newer);
    assert!(!tmp(&path).exists());
    fs::remove_dir_all(dir).unwrap();
  }

  #[test]
  fn unparseable_file_is_quarantined() {
    let dir = temp_dir("quarantine");
    let path = dir.join("resume.json");
    fs::write(&path, "not json").unwrap();
    assert!(ResumeStore::load(&path).is_empty());
    assert!(!path.exists());
    assert_eq!(
      fs::read_to_string(dir.join("resume.json.corrupt")).unwrap(),
      "not json"
    );
    fs::remove_dir_all(dir).unwrap();
  }

  #[test]
  fn truncated_main_file_is_survived_without_panic() {
    let dir = temp_dir("truncated");
    let path = dir.join("resume.json");
    let mut store = ResumeStore::new();
    store.record_position("/a", 90.0, None, 1);
    let json = store.to_json_string();
    fs::write(&path, &json.as_bytes()[..json.len() - 3]).unwrap();
    assert!(ResumeStore::load(&path).is_empty());
    fs::remove_dir_all(dir).unwrap();
  }

  #[test]
  fn failed_write_removes_temp_file() {
    let dir = temp_dir("failed");
    let target = dir.join("is-a-dir");
    fs::create_dir_all(&target).unwrap();
    assert!(atomic::write_atomic(&target, "x").is_err());
    assert!(!tmp(&target).exists());
    fs::remove_dir_all(dir).unwrap();
  }

  fn entry(path: &str, position: f64, duration: Option<f64>, saved: u64) -> ResumeEntry {
    ResumeEntry {
      position,
      duration,
      saved,
      ..blank(path)
    }
  }

  const NOW: u64 = 100 * DAY_SECS;

  fn everything_exists(_: &str) -> bool {
    true
  }

  fn kept_paths(entries: &[ResumeEntry]) -> Vec<&str> {
    entries.iter().map(|e| e.path.as_str()).collect()
  }

  #[test]
  fn the_age_rule_removes_only_older_than_n_days() {
    let rules = PruneRules::new(7, 95);
    let entries = vec![
      entry("/old", 60.0, None, NOW - 8 * DAY_SECS),
      entry("/edge", 60.0, None, NOW - 7 * DAY_SECS),
      entry("/new", 60.0, None, NOW - DAY_SECS),
    ];
    let (kept, removed) = prune(entries, NOW, rules, everything_exists);
    assert_eq!(removed, 1);
    assert_eq!(kept_paths(&kept), ["/edge", "/new"]);
  }

  #[test]
  fn zero_days_means_never() {
    let rules = PruneRules::new(0, 95);
    let (kept, removed) = prune(
      vec![entry("/a", 60.0, None, 1)],
      NOW,
      rules,
      everything_exists,
    );
    assert_eq!((kept.len(), removed), (1, 0));
  }

  #[test]
  fn the_percent_rule_removes_at_and_beyond_the_limit() {
    let rules = PruneRules::new(0, 95);
    let entries = vec![
      entry("/below", 94.9, Some(100.0), NOW),
      entry("/at", 95.0, Some(100.0), NOW),
      entry("/beyond", 99.0, Some(100.0), NOW),
      entry("/end", 100.0, Some(100.0), NOW),
    ];
    let (kept, removed) = prune(entries, NOW, rules, everything_exists);
    assert_eq!(removed, 3);
    assert_eq!(kept_paths(&kept), ["/below"]);
  }

  #[test]
  fn the_percent_limit_is_adjustable() {
    let entries = || vec![entry("/a", 60.0, Some(100.0), NOW)];
    assert_eq!(
      prune(entries(), NOW, PruneRules::new(0, 60), everything_exists).1,
      1
    );
    assert_eq!(
      prune(entries(), NOW, PruneRules::new(0, 61), everything_exists).1,
      0
    );
  }

  #[test]
  fn an_entry_without_a_length_only_expires_by_age() {
    let rules = PruneRules::new(7, 50);
    let entries = vec![
      entry("/fresh", 9999.0, None, NOW),
      entry("/old", 1.0, None, NOW - 30 * DAY_SECS),
    ];
    let (kept, removed) = prune(entries, NOW, rules, everything_exists);
    assert_eq!(removed, 1);
    assert_eq!(kept_paths(&kept), ["/fresh"]);
  }

  #[test]
  fn a_rewound_stop_at_zero_is_never_watched() {
    let rules = PruneRules::new(7, 50);
    let (kept, removed) = prune(
      vec![entry("/a", 0.0, Some(100.0), NOW)],
      NOW,
      rules,
      everything_exists,
    );
    assert_eq!((kept.len(), removed), (1, 0));
  }

  #[test]
  fn a_duration_that_is_not_a_positive_number_never_counts_as_watched() {
    let rules = PruneRules::new(7, 50);
    assert!(rules.is_watched(60.0, Some(100.0)));
    for duration in [0.0, -100.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
      assert!(!rules.is_watched(0.0, Some(duration)), "{duration}");
      assert!(!rules.is_watched(60.0, Some(duration)), "{duration}");
    }
    assert!(!rules.is_watched(0.0, Some(0.0)));
  }

  #[test]
  fn entries_of_missing_files_are_left_alone() {
    let rules = PruneRules::new(7, 95);
    let entries = vec![
      entry("/gone-old", 60.0, None, 1),
      entry("/gone-watched", 99.0, Some(100.0), NOW),
      entry("/there-old", 60.0, None, 1),
    ];
    let (kept, removed) = prune(entries, NOW, rules, |path| path.starts_with("/there"));
    assert_eq!(removed, 1);
    assert_eq!(kept_paths(&kept), ["/gone-old", "/gone-watched"]);
  }

  #[test]
  fn existence_is_only_asked_for_entries_the_rules_remove() {
    let asked = std::cell::RefCell::new(Vec::new());
    let entries = vec![
      entry("/keep", 10.0, Some(100.0), NOW),
      entry("/drop", 99.0, Some(100.0), NOW),
    ];
    prune(entries, NOW, PruneRules::default(), |path| {
      asked.borrow_mut().push(path.to_string());
      true
    });
    assert_eq!(*asked.borrow(), ["/drop"]);
  }

  #[test]
  fn out_of_range_rules_fall_back_to_the_defaults() {
    assert_eq!(PruneRules::new(5000, 10), PruneRules::default());
    assert_eq!(
      PruneRules::new(3, 101),
      PruneRules::new(3, DEFAULT_WATCHED_PERCENT)
    );
    assert_eq!(PruneRules::new(0, 50).days, 0);
  }

  #[test]
  fn the_store_prunes_and_counts() {
    let mut store = ResumeStore::new();
    store.record_position("/a", 99.0, Some(100.0), NOW);
    store.record_position("/b", 10.0, Some(100.0), NOW);
    assert_eq!(
      store.prune(NOW, PruneRules::default(), everything_exists),
      1
    );
    assert!(store.get("/a").is_none());
    assert!(store.get("/b").is_some());
  }

  #[test]
  fn the_length_is_stored_and_survives_a_position_without_one() {
    let mut store = ResumeStore::new();
    store.record_position("/a", 10.0, Some(120.0), 1);
    store.record_position("/a", 20.0, None, 2);
    store.record_position("/a", 30.0, Some(f64::NAN), 3);
    assert_eq!(store.get("/a").unwrap().duration, Some(120.0));
    let loaded = ResumeStore::from_json_str(&store.to_json_string());
    assert_eq!(loaded.get("/a").unwrap().duration, Some(120.0));
  }

  #[test]
  fn files_of_earlier_versions_load_without_a_length_and_stay_valid_for_them() {
    let old =
      r#"{"version":1,"entries":[{"path":"/a","position":50,"aid":null,"sid":null,"saved":5}]}"#;
    let store = ResumeStore::from_json_str(old);
    assert_eq!(store.get("/a").unwrap().duration, None);
    assert!(!store.to_json_string().contains("duration"));
    let bad = r#"{"version":1,"entries":[{"path":"/a","position":50,"saved":5,"duration":-3}]}"#;
    assert_eq!(
      ResumeStore::from_json_str(bad).get("/a").unwrap().duration,
      None
    );
  }
}
