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

const FORMAT_VERSION: f64 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub struct ResumeEntry {
  /// Canonical path of the file.
  pub path: String,
  pub position: f64,
  pub audio: Option<i64>,
  pub subtitle: Option<i64>,
  /// Unix seconds of the last save.
  pub saved: u64,
}

impl ResumeEntry {
  fn to_json(&self) -> Json {
    Json::Obj(vec![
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
    ])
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
    })
  }
}

fn valid_position(position: f64) -> bool {
  position.is_finite() && position >= 0.0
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
  /// Invalid positions (NaN, negative) are ignored.
  pub fn record_position(&mut self, file: &str, position: f64, now: u64) {
    if !valid_position(position) {
      return;
    }
    let mut entry = self.take(file).unwrap_or_else(|| blank(file));
    entry.position = position;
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
    store.record_position("/a.mkv", 500.0, 1);
    assert_eq!(store.start_position("/a.mkv", 3600.0), Some(497.0));
    assert_eq!(store.start_position("/b.mkv", 3600.0), None);
  }

  #[test]
  fn record_ignores_invalid_positions() {
    let mut store = ResumeStore::new();
    store.record_position("/a", f64::NAN, 1);
    store.record_position("/a", -1.0, 1);
    assert!(store.is_empty());
  }

  #[test]
  fn tracks_survive_position_updates() {
    let mut store = ResumeStore::new();
    store.record_tracks("/a", Some(2), None, 1);
    store.record_position("/a", 100.0, 2);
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
      store.record_position(&format!("/f{i}"), 60.0, i as u64);
    }
    store.record_position("/f0", 70.0, 9999);
    store.record_position("/new", 60.0, 10_000);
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
    store.record_position("/music/ä \"quoted\" 😀.mkv", 123.456, 1_700_000_000);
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
    store.record_position("/a", 90.0, 7);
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
    store.record_position("/a", 90.0, 1);
    store.save(&path).unwrap();
    // Simulate a kill in the middle of the next save: a truncated temp file exists, the rename never happened.
    let mut newer = store.clone();
    newer.record_position("/a", 200.0, 2);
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
    store.record_position("/a", 90.0, 1);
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
}
