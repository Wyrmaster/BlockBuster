//! The resume file kept in memory and the resume switch of the config, each re-read from disk only when the file's
//! modification time changed (so "Clear saved positions" in the preferences takes effect at once) and written only when
//! something changed. No GTK types.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::config::Config;
use super::resume::{ResumeEntry, ResumeStore};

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
      unsaved: false,
    }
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

  /// Records the position and, when given, the tracks of `key`. Writes the file only when this differs from what is
  /// stored (or an earlier write failed); returns whether it did.
  pub fn record(
    &mut self,
    key: &str,
    position: f64,
    tracks: Option<(Option<i64>, Option<i64>)>,
    now: u64,
  ) -> io::Result<bool> {
    self.refresh();
    if !self.unsaved && unchanged(self.store.get(key), position, tracks) {
      return Ok(false);
    }
    self.store.record_position(key, position, now);
    if let Some((audio, subtitle)) = tracks {
      self.store.record_tracks(key, audio, subtitle, now);
    }
    self.write().map(|()| true)
  }

  /// Empties the store and the file.
  pub fn clear(&mut self) -> io::Result<()> {
    self.store.clear();
    self.write()
  }
}

/// Whether recording `position` and `tracks` would change `entry`.
fn unchanged(
  entry: Option<&ResumeEntry>,
  position: f64,
  tracks: Option<(Option<i64>, Option<i64>)>,
) -> bool {
  let Some(entry) = entry else {
    return false;
  };
  let tracks_same =
    tracks.is_none_or(|(audio, subtitle)| entry.audio == audio && entry.subtitle == subtitle);
  tracks_same && (entry.position - position).abs() < 0.05
}

/// `Config.resume`, re-read when `config.json` changes.
pub struct ResumeSwitch {
  path: PathBuf,
  stamp: Option<Stamp>,
  enabled: bool,
}

impl ResumeSwitch {
  pub fn new() -> Self {
    Self::at(Config::default_path())
  }

  fn at(path: PathBuf) -> Self {
    let stamp = stamp_of(&path);
    let enabled = Config::load_from(&path).resume;
    Self {
      path,
      stamp,
      enabled,
    }
  }

  pub fn enabled(&mut self) -> bool {
    let stamp = stamp_of(&self.path);
    if stamp != self.stamp {
      self.enabled = Config::load_from(&self.path).resume;
      self.stamp = stamp;
    }
    self.enabled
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
    assert!(cache.record("/a", 10.0, Some((Some(1), None)), 1).unwrap());
    assert!(!cache.record("/a", 10.0, Some((Some(1), None)), 2).unwrap());
    assert!(!cache.record("/a", 10.0, None, 3).unwrap());
    assert!(cache.record("/a", 12.0, None, 4).unwrap());
    assert!(cache.record("/a", 12.0, Some((Some(2), None)), 5).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_clear_by_someone_else_is_taken_over_and_sticks() {
    let dir = scratch("clear");
    let path = dir.join("resume.json");
    let mut cache = ResumeCache::new(path.clone());
    cache.record("/a", 10.0, None, 1).unwrap();
    let mut other = ResumeStore::load(&path);
    other.clear();
    std::thread::sleep(std::time::Duration::from_millis(20));
    other.save(&path).unwrap();
    assert!(cache.entry("/a").is_none());
    cache.record("/b", 5.0, None, 2).unwrap();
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
    cache.record("/a", 10.0, None, 1).unwrap();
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
  fn a_failed_write_is_retried_with_the_same_position() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("retry");
    let path = dir.join("resume.json");
    let mut cache = ResumeCache::new(path.clone());
    cache.record("/a", 10.0, None, 1).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let can_fail = std::fs::write(dir.join("probe"), b"").is_err();
    let failed = cache.record("/b", 20.0, None, 2);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    if can_fail {
      assert!(failed.is_err());
      assert!(ResumeStore::load(&path).get("/b").is_none());
      assert!(cache.record("/b", 20.0, None, 3).unwrap());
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
        .record("/a", 10.0 + f64::from(round), None, 1)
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
    assert!(cache.record("/a", 10.0, None, 1).is_err());
    let _ = std::fs::remove_dir_all(&dir);
  }
}
