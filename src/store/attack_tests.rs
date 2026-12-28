//! Tester: hostile input and failure cases for the store files (no production code is changed by these).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::config::Config;
use super::resume::{ResumeStore, MAX_ENTRIES};
use super::resume_cache::ResumeCache;
use super::window_state::WindowState;
use crate::keymap::SeekStep;

fn scratch_dir(name: &str) -> PathBuf {
  let folder = std::env::temp_dir().join(format!("bb-attack-{name}-{}", std::process::id()));
  let _ = fs::remove_dir_all(&folder);
  fs::create_dir_all(&folder).unwrap();
  folder
}

/// Whether a folder with mode 0500 really refuses writes (it does not for root).
fn read_only_works(folder: &std::path::Path) -> bool {
  fs::set_permissions(folder, fs::Permissions::from_mode(0o500)).unwrap();
  let refused = fs::write(folder.join("probe"), b"").is_err();
  fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
  refused
}

fn hostile_resume_cases() -> Vec<Vec<u8>> {
  vec![
    vec![],
    b"\xff\xfe\x00bad".to_vec(),
    b"{\"entries\":[{\"path\":\"/a\",\"position\":1e308,\"aid\":1e300,\"sid\":-1e300,\"saved\":1e300}]}".to_vec(),
    b"{\"entries\":[{\"path\":\"/a\",\"position\":NaN}]}".to_vec(),
    b"{\"entries\":[{\"path\":\"/a\",\"position\":-5}]}".to_vec(),
    b"{\"entries\":[1,null,[],{\"path\":1}]}".to_vec(),
    b"{\"entries\":{}}".to_vec(),
    b"[".repeat(100000),
    b"{\"entries\":[".to_vec(),
    format!("{{\"entries\":[{{\"path\":\"{}\",\"position\":40}}]}}", "a".repeat(5_000_000)).into_bytes(),
  ]
}

#[test]
fn hostile_resume_files_never_panic_and_never_yield_nonsense() {
  let folder = scratch_dir("hostile-resume");
  let file = folder.join("resume.json");
  for (index, case) in hostile_resume_cases().iter().enumerate() {
    fs::write(&file, case).unwrap();
    let _ = fs::remove_file(folder.join("resume.json.corrupt"));
    let store = ResumeStore::load(&file);
    assert!(store.len() <= MAX_ENTRIES, "case {index}");
    let _ = store.to_json_string();
    if let Some(entry) = store.get("/a") {
      assert!(
        entry.position.is_finite() && entry.position >= 0.0,
        "case {index}: {entry:?}"
      );
    }
    let start = store.start_position("/a", f64::INFINITY);
    assert!(start.is_none_or(f64::is_finite), "case {index}: {start:?}");
  }
}

#[test]
fn hostile_config_and_window_values_stay_in_range() {
  let folder = scratch_dir("hostile-config");
  let config_file = folder.join("config.json");
  for text in [
    "{\"seek_small_s\":\"x\",\"seek_medium_s\":1e999,\"seek_large_s\":-0,\"subtitle_size_percent\":1e30,\"hwdec\":5,\"resume\":\"no\"}",
    "{\"seek_small_s\":NaN}",
    "[]",
    "null",
    "{\"subtitle_size_percent\":-1e30}",
    "{\"seek_small_s\":0.0000001,\"seek_large_s\":99999999}",
  ] {
    fs::write(&config_file, text).unwrap();
    let config = Config::load_from(&config_file);
    for step in [SeekStep::Small, SeekStep::Medium, SeekStep::Large] {
      let seconds = config.seek_steps.seconds(step);
      assert!((1.0..=600.0).contains(&seconds), "{text}: {seconds}");
    }
  }
  let window_file = folder.join("window.json");
  for text in [
    "{\"width\":1e300,\"height\":-4}",
    "{\"width\":\"a\"}",
    "{\"width\":1000.5,\"height\":700.4,\"maximized\":1}",
    "{\"width\":200,\"height\":16384}",
  ] {
    fs::write(&window_file, text).unwrap();
    if let Some((width, height)) = WindowState::load_from(&window_file).and_then(|state| state.size)
    {
      assert!(
        (200..=16384).contains(&width) && (200..=16384).contains(&height),
        "{text}"
      );
    }
  }
}

#[test]
fn filesystem_failures() {
  let folder = scratch_dir("fs");
  let file = folder.join("resume.json");
  // a directory in place of the file: nothing to load, saving fails
  fs::create_dir(&file).unwrap();
  let store = ResumeStore::load(&file);
  assert_eq!(store.len(), 0);
  assert!(store.save(&file).is_err());
  fs::remove_dir(&file).unwrap();
  // a symlink is replaced by a regular file, its target stays untouched
  let target = folder.join("target.json");
  fs::write(&target, "{\"entries\":[]}").unwrap();
  std::os::unix::fs::symlink(&target, &file).unwrap();
  let mut store = ResumeStore::load(&file);
  store.record_position("/a", 100.0, None, 1);
  store.save(&file).unwrap();
  assert!(!fs::symlink_metadata(&file)
    .unwrap()
    .file_type()
    .is_symlink());
  assert_eq!(fs::read_to_string(&target).unwrap(), "{\"entries\":[]}");
  // a symlink loop loads as empty
  let looped = folder.join("loop.json");
  std::os::unix::fs::symlink(&looped, &looped).unwrap();
  assert_eq!(ResumeStore::load(&looped).len(), 0);
}

#[test]
fn a_read_only_folder_fails_the_write_and_the_next_one_retries() {
  let folder = scratch_dir("ro");
  if !read_only_works(&folder) {
    return;
  }
  let file = folder.join("resume.json");
  let mut cache = ResumeCache::new(file.clone());
  cache.record("/a", 100.0, None, None, 1).unwrap();
  fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
  assert!(cache.record("/b", 100.0, None, None, 2).is_err());
  assert!(
    cache.record("/b", 100.0, None, None, 3).is_err(),
    "an identical position is tried again"
  );
  fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
  assert!(cache.record("/b", 100.0, None, None, 4).unwrap());
  assert!(ResumeStore::load(&file).get("/b").is_some());
}

#[test]
fn a_clear_right_after_our_own_write_is_never_lost() {
  let mut lost = 0;
  for round in 0..200 {
    let folder = scratch_dir(&format!("race{}", round % 3));
    let file = folder.join("resume.json");
    let mut cache = ResumeCache::new(file.clone());
    cache.record("/a", 100.0, None, None, 1).unwrap();
    let mut other = ResumeStore::load(&file);
    other.clear();
    other.save(&file).unwrap();
    if cache.entry("/a").is_some() {
      lost += 1;
    }
  }
  assert_eq!(lost, 0);
}

type Op = fn(&mut crate::playlist::Playlist, usize, usize);

fn items(prefix: &str, count: usize) -> Vec<PathBuf> {
  (0..count)
    .map(|i| PathBuf::from(format!("/{prefix}{i}")))
    .collect()
}

const PLAYLIST_OPS: [Op; 10] = [
  |p, a, _| p.set_items(items("f", a % 6)),
  |p, a, _| p.append(items("g", a % 4)),
  |p, a, _| {
    let _ = p.select(a);
  },
  |p, a, _| {
    let _ = p.remove(a);
  },
  |p, a, b| {
    let _ = p.move_item(a, b);
  },
  |p, a, _| p.set_shuffle(a % 2 == 0),
  |p, _, _| {
    let repeat = p.repeat().cycle();
    p.set_repeat(repeat);
  },
  |p, _, _| {
    let _ = p.next_on_end();
  },
  |p, _, _| {
    let _ = p.next();
  },
  |p, _, _| {
    let _ = p.previous();
  },
];

#[test]
fn playlist_random_operations_keep_invariants() {
  let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
  let mut rnd = |n: usize| {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    (seed % n as u64) as usize
  };
  let mut p = crate::playlist::Playlist::new(7);
  for round in 0..20000 {
    let len = p.len();
    PLAYLIST_OPS[rnd(PLAYLIST_OPS.len())](&mut p, rnd(len + 3), rnd(len + 3));
    let current = p.current_index().unwrap_or(0);
    assert!(p.is_empty() || current < p.len(), "round {round}");
    assert!(!p.is_empty() || p.current().is_none(), "round {round}");
  }
}
