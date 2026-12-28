//! The resume file kept in memory and the resume switch of the config, each re-read from disk only when the file's
//! modification time changed (so "Clear saved positions" in the preferences takes effect at once) and written only when
//! something changed. No GTK types.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::config::Config;
use super::resume::{PruneRules, ResumeEntry, ResumeStore};

/// What identifies a version of a file: every atomic write replaces the inode, and the size and time catch the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
  modified: Option<SystemTime>,
  len: u64,
  inode: u64,
}

fn stamp_of(path: &Path) -> Option<Stamp> {
  let meta = std::fs::metadata(path).ok()?;
  Some(Stamp {
    modified: meta.modified().ok(),
    len: meta.len(),
    inode: meta.ino(),
  })
}

pub struct ResumeCache {
  path: PathBuf,
  store: ResumeStore,
  stamp: Option<Stamp>,
  /// The FR-17 limits applied whenever a position is saved.
  rules: PruneRules,
  /// The store holds a change that is not in the file yet (a write failed); the next record writes again.
  unsaved: bool,
}

impl ResumeCache {
  pub fn new(path: PathBuf) -> Self {
    let stamp = stamp_of(&path);
    let store = ResumeStore::load(&path);
    Self {
      path,
      store,
      stamp,
      rules: PruneRules::default(),
      unsaved: false,
    }
  }

  /// The limits of the preferences, applied from the next save on.
  pub fn set_rules(&mut self, rules: PruneRules) {
    self.rules = rules;
  }

  /// Applies the limits to the saved positions now (start of the player, "Clean up saved positions now"); writes the
  /// file when something went. Returns how many positions were removed. Entries of missing files stay.
  pub fn clean(&mut self, now: u64) -> io::Result<usize> {
    self.refresh();
    let removed = self.store.prune(now, self.rules, file_exists);
    if removed > 0 {
      self.write()?;
    }
    Ok(removed)
  }

  /// Drops the position of `key` (the file played to its end); writes only when there was one.
  pub fn forget(&mut self, key: &str) -> io::Result<()> {
    self.refresh();
    if self.store.get(key).is_none() {
      return Ok(());
    }
    self.store.remove(key);
    self.write()
  }

  /// Takes over what another writer (the preferences) did to the file. The stamp is taken before the file is read, so
  /// a write in between is seen at the next call.
  fn refresh(&mut self) {
    let stamp = stamp_of(&self.path);
    if stamp != self.stamp {
      self.store = ResumeStore::load(&self.path);
      self.stamp = stamp;
      self.unsaved = false;
    }
  }

  /// Writes the store; only a successful write counts as saved and moves the stamp.
  fn write(&mut self) -> io::Result<()> {
    match self.store.save(&self.path) {
      Ok(()) => {
        self.stamp = stamp_of(&self.path);
        self.unsaved = false;
        Ok(())
      }
      Err(error) => {
        self.unsaved = true;
        Err(error)
      }
    }
  }

  pub fn entry(&mut self, key: &str) -> Option<ResumeEntry> {
    self.refresh();
    self.store.get(key).cloned()
  }

  pub fn start_position(&mut self, key: &str, duration: f64) -> Option<f64> {
    self.refresh();
    self.store.start_position(key, duration)
  }

  /// Records the position (with the video's `duration` when known) and, when given, the tracks of `key`. Writes the
  /// file only when this differs from what is stored (or an earlier write failed); returns whether it did. A position
  /// at or beyond the watched limit removes the entry instead; the FR-17 rules also run over the other entries.
  pub fn record(
    &mut self,
    key: &str,
    position: f64,
    duration: Option<f64>,
    tracks: Option<(Option<i64>, Option<i64>)>,
    now: u64,
  ) -> io::Result<bool> {
    self.refresh();
    if self.rules.is_watched(position, duration) {
      let existed = self.store.get(key).is_some();
      return self.forget(key).map(|()| existed);
    }
    if !self.unsaved && unchanged(self.store.get(key), position, duration, tracks) {
      return Ok(false);
    }
    self.store.record_position(key, position, duration, now);
    if let Some((audio, subtitle)) = tracks {
      self.store.record_tracks(key, audio, subtitle, now);
    }
    self.store.prune(now, self.rules, file_exists);
    self.write().map(|()| true)
  }

  /// Empties the store and the file.
  pub fn clear(&mut self) -> io::Result<()> {
    self.store.clear();
    self.write()
  }
}

fn file_exists(path: &str) -> bool {
  Path::new(path).exists()
}

/// Whether recording `position`, `duration` and `tracks` would change `entry`.
fn unchanged(
  entry: Option<&ResumeEntry>,
  position: f64,
  duration: Option<f64>,
  tracks: Option<(Option<i64>, Option<i64>)>,
) -> bool {
  let Some(entry) = entry else {
    return false;
  };
  if duration.is_some() && entry.duration != duration {
    return false;
  }
  let tracks_same =
    tracks.is_none_or(|(audio, subtitle)| entry.audio == audio && entry.subtitle == subtitle);
  tracks_same && (entry.position - position).abs() < 0.05
}

/// `Config.resume` and the FR-17 limits, re-read when `config.json` changes.
pub struct ResumeSwitch {
  path: PathBuf,
  stamp: Option<Stamp>,
  enabled: bool,
  rules: PruneRules,
}

impl ResumeSwitch {
  pub fn new() -> Self {
    Self::at(Config::default_path())
  }

  fn at(path: PathBuf) -> Self {
    let stamp = stamp_of(&path);
    let config = Config::load_from(&path);
    Self {
      path,
      stamp,
      enabled: config.resume,
      rules: config.prune_rules(),
    }
  }

  fn refresh(&mut self) {
    let stamp = stamp_of(&self.path);
    if stamp != self.stamp {
      let config = Config::load_from(&self.path);
      self.enabled = config.resume;
      self.rules = config.prune_rules();
      self.stamp = stamp;
    }
  }

  pub fn enabled(&mut self) -> bool {
    self.refresh();
    self.enabled
  }

  pub fn rules(&mut self) -> PruneRules {
    self.refresh();
    self.rules
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bb-cache-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
  }

  #[test]
  fn an_unchanged_record_does_not_write() {
    let dir = scratch("same");
    let mut cache = ResumeCache::new(dir.join("resume.json"));
    assert!(cache
      .record("/a", 10.0, None, Some((Some(1), None)), 1)
      .unwrap());
    assert!(!cache
      .record("/a", 10.0, None, Some((Some(1), None)), 2)
      .unwrap());
    assert!(!cache.record("/a", 10.0, None, None, 3).unwrap());
    assert!(cache.record("/a", 12.0, None, None, 4).unwrap());
    assert!(cache
      .record("/a", 12.0, None, Some((Some(2), None)), 5)
      .unwrap());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_clear_by_someone_else_is_taken_over_and_sticks() {
    let dir = scratch("clear");
    let path = dir.join("resume.json");
    let mut cache = ResumeCache::new(path.clone());
    cache.record("/a", 10.0, None, None, 1).unwrap();
    let mut other = ResumeStore::load(&path);
    other.clear();
    std::thread::sleep(std::time::Duration::from_millis(20));
    other.save(&path).unwrap();
    assert!(cache.entry("/a").is_none());
    cache.record("/b", 5.0, None, None, 2).unwrap();
    let on_disk = ResumeStore::load(&path);
    assert!(on_disk.get("/a").is_none());
    assert!(on_disk.get("/b").is_some());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn clear_empties_the_file() {
    let dir = scratch("own-clear");
    let path = dir.join("resume.json");
    let mut cache = ResumeCache::new(path.clone());
    cache.record("/a", 10.0, None, None, 1).unwrap();
    cache.clear().unwrap();
    assert!(ResumeStore::load(&path).get("/a").is_none());
    assert!(cache.entry("/a").is_none());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn the_switch_follows_the_config_file() {
    let dir = scratch("switch");
    let path = dir.join("config.json");
    let mut switch = ResumeSwitch::at(path.clone());
    assert!(switch.enabled());
    let mut config = Config::load_from(&path);
    config.resume = false;
    std::thread::sleep(std::time::Duration::from_millis(20));
    config.save_to(&path).unwrap();
    assert!(!switch.enabled());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn the_switch_follows_the_limits_of_the_config_file() {
    let dir = scratch("limits");
    let path = dir.join("config.json");
    let mut switch = ResumeSwitch::at(path.clone());
    assert_eq!(switch.rules(), PruneRules::default());
    let mut config = Config::load_from(&path);
    config.resume_forget_days = 3;
    config.resume_watched_percent = 80;
    std::thread::sleep(std::time::Duration::from_millis(20));
    config.save_to(&path).unwrap();
    assert_eq!(switch.rules(), PruneRules::new(3, 80));
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_failed_write_is_retried_with_the_same_position() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("retry");
    let path = dir.join("resume.json");
    let mut cache = ResumeCache::new(path.clone());
    cache.record("/a", 10.0, None, None, 1).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let can_fail = std::fs::write(dir.join("probe"), b"").is_err();
    let failed = cache.record("/b", 20.0, None, None, 2);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    if can_fail {
      assert!(failed.is_err());
      assert!(ResumeStore::load(&path).get("/b").is_none());
      assert!(cache.record("/b", 20.0, None, None, 3).unwrap());
      assert!(ResumeStore::load(&path).get("/b").is_some());
    }
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_clear_right_after_our_own_write_is_seen_without_waiting() {
    let dir = scratch("race");
    let path = dir.join("resume.json");
    let mut cache = ResumeCache::new(path.clone());
    for round in 0..50 {
      cache
        .record("/a", 10.0 + f64::from(round), None, None, 1)
        .unwrap();
      let mut other = ResumeStore::load(&path);
      other.clear();
      other.save(&path).unwrap();
      assert!(cache.entry("/a").is_none(), "round {round}");
    }
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_directory_in_place_of_the_file_does_not_break_the_cache() {
    let dir = scratch("dirfile");
    let path = dir.join("resume.json");
    std::fs::create_dir(&path).unwrap();
    let mut cache = ResumeCache::new(path);
    assert!(cache.entry("/a").is_none());
    assert!(cache.record("/a", 10.0, None, None, 1).is_err());
    let _ = std::fs::remove_dir_all(&dir);
  }

  fn touch(dir: &Path, name: &str) -> String {
    let file = dir.join(name);
    std::fs::write(&file, b"").unwrap();
    file.to_string_lossy().into_owned()
  }

  #[test]
  fn a_watched_position_removes_the_entry_and_only_writes_when_there_was_one() {
    let dir = scratch("watched");
    let path = dir.join("resume.json");
    let file = touch(&dir, "a.mkv");
    let mut cache = ResumeCache::new(path.clone());
    assert!(cache.record(&file, 50.0, Some(100.0), None, 1).unwrap());
    assert!(cache.record(&file, 96.0, Some(100.0), None, 2).unwrap());
    assert!(ResumeStore::load(&path).get(&file).is_none());
    assert!(!cache.record(&file, 97.0, Some(100.0), None, 3).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_rewind_to_zero_is_kept() {
    let dir = scratch("rewind");
    let path = dir.join("resume.json");
    let file = touch(&dir, "a.mkv");
    let mut cache = ResumeCache::new(path.clone());
    cache.record(&file, 50.0, Some(100.0), None, 1).unwrap();
    assert!(cache.record(&file, 0.0, Some(100.0), None, 2).unwrap());
    assert_eq!(ResumeStore::load(&path).get(&file).unwrap().position, 0.0);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn forget_drops_the_entry() {
    let dir = scratch("forget");
    let path = dir.join("resume.json");
    let mut cache = ResumeCache::new(path.clone());
    cache.record("/a", 10.0, None, None, 1).unwrap();
    cache.forget("/a").unwrap();
    cache.forget("/never").unwrap();
    assert!(ResumeStore::load(&path).get("/a").is_none());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_save_applies_the_rules_to_the_other_entries() {
    let dir = scratch("onsave");
    let path = dir.join("resume.json");
    let old = touch(&dir, "old.mkv");
    let gone = "/no/such/old.mkv";
    let mut cache = ResumeCache::new(path.clone());
    cache.record(&old, 50.0, None, None, 1).unwrap();
    cache.record(gone, 50.0, None, None, 1).unwrap();
    let day = 86_400;
    cache.set_rules(PruneRules::new(7, 95));
    cache.record("/b", 20.0, None, None, 30 * day).unwrap();
    let on_disk = ResumeStore::load(&path);
    assert!(on_disk.get(&old).is_none());
    assert!(on_disk.get(gone).is_some());
    assert!(on_disk.get("/b").is_some());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn clean_reports_the_number_removed_and_writes_once() {
    let dir = scratch("clean");
    let path = dir.join("resume.json");
    let (a, b) = (touch(&dir, "a.mkv"), touch(&dir, "b.mkv"));
    let mut cache = ResumeCache::new(path.clone());
    cache.record(&a, 10.0, Some(1000.0), None, 1).unwrap();
    cache.record(&b, 20.0, Some(1000.0), None, 2).unwrap();
    cache.set_rules(PruneRules::new(7, 95));
    assert_eq!(cache.clean(3).unwrap(), 0);
    assert_eq!(cache.clean(100 * 86_400).unwrap(), 2);
    assert!(ResumeStore::load(&path).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_newly_known_length_is_written_even_when_the_position_is_the_same() {
    let dir = scratch("length");
    let mut cache = ResumeCache::new(dir.join("resume.json"));
    assert!(cache.record("/a", 10.0, None, None, 1).unwrap());
    assert!(cache.record("/a", 10.0, Some(100.0), None, 2).unwrap());
    assert!(!cache.record("/a", 10.0, Some(100.0), None, 3).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
  }
}
