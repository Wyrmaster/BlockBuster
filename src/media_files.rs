//! Which files make a playlist: the files and folders given to "open", turned into an ordered list of files. No GTK
//! types. A folder contributes its media files (not its subfolders) in natural order, so `ep2` comes before `ep10`.

use std::cmp::Ordering;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::player::subtitle_files;

/// Containers and audio formats mpv plays; only used to pick files out of a folder, never to refuse a file that was
/// named explicitly.
const MEDIA_EXTENSIONS: &[&str] = &[
  "mkv", "mp4", "m4v", "webm", "avi", "mov", "wmv", "flv", "ts", "m2ts", "mts", "mpg", "mpeg",
  "ogv", "3gp", "mp3", "flac", "ogg", "oga", "opus", "wav", "m4a", "aac", "wma",
];

pub fn is_media(path: &Path) -> bool {
  path
    .extension()
    .and_then(|extension| extension.to_str())
    .is_some_and(|extension| {
      MEDIA_EXTENSIONS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(extension))
    })
}

/// Files stay as given (except subtitle files, which are no media); a folder is replaced by its media files.
/// Unreadable folders contribute nothing.
pub fn expand(paths: &[PathBuf]) -> Vec<PathBuf> {
  let mut items = Vec::new();
  for path in paths {
    if path.is_dir() {
      items.extend(folder_files(path));
    } else if !subtitle_files::is_subtitle_file(path) {
      items.push(path.clone());
    }
  }
  items
}

/// The media files of what a drop on the playlist brought: folders are replaced by their media files, subtitle files
/// and every other file type are left out (FR-19). Unlike `expand`, a file is only kept when it looks like media.
pub fn media_in(paths: &[PathBuf]) -> Vec<PathBuf> {
  expand(paths)
    .into_iter()
    .filter(|item| is_media(item))
    .collect()
}

fn folder_files(folder: &Path) -> Vec<PathBuf> {
  let Ok(entries) = std::fs::read_dir(folder) else {
    return Vec::new();
  };
  let mut files: Vec<PathBuf> = entries
    .filter_map(Result::ok)
    .map(|entry| entry.path())
    .filter(|path| !is_hidden(path) && path.is_file() && is_media(path))
    .collect();
  files.sort_by(|a, b| natural_cmp(&name_of(a), &name_of(b)));
  files
}

/// The playable files next to `path` in natural order, and the index of `path` in them (T-53, FR-16). Like a folder
/// given to `expand`: no subfolders, no hidden files, only media. The opened file is always part of the list, once,
/// even when those rules would drop it. `None` when the folder cannot be read, so the caller plays the single file.
pub fn siblings_of(path: &Path) -> Option<(Vec<PathBuf>, usize)> {
  let opened_name = path.file_name()?;
  let mut entries = listed_siblings(path.parent()?, opened_name)?;
  entries.sort_by(|(a, path_a), (b, path_b)| {
    natural_cmp(a, b).then_with(|| path_a.file_name().cmp(&path_b.file_name()))
  });
  let key = name_of(path);
  let index = entries.partition_point(|(name, _)| natural_cmp(name, &key) == Ordering::Less);
  entries.insert(index, (key, path.to_path_buf()));
  Some((entries.into_iter().map(|(_, path)| path).collect(), index))
}

/// The listed files of `folder` except the one called `skip`, each with its name as the sort key.
fn listed_siblings(folder: &Path, skip: &OsStr) -> Option<Vec<(String, PathBuf)>> {
  let folder = if folder.as_os_str().is_empty() {
    Path::new(".")
  } else {
    folder
  };
  let entries = std::fs::read_dir(folder).ok()?;
  Some(
    entries
      .filter_map(Result::ok)
      .filter(|entry| entry.file_name() != skip)
      .map(|entry| entry.path())
      .filter(|candidate| is_listed(candidate))
      .map(|candidate| (name_of(&candidate), candidate))
      .collect(),
  )
}

/// A sibling the list shows: a visible media file (symlinks count as what they point to).
fn is_listed(path: &Path) -> bool {
  !is_hidden(path) && is_media(path) && path.is_file()
}

/// A name that starts with a dot. Folder expansion and the sibling list never queue such files.
fn is_hidden(path: &Path) -> bool {
  path
    .file_name()
    .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
}

fn name_of(path: &Path) -> String {
  path
    .file_name()
    .map(|name| name.to_string_lossy().into_owned())
    .unwrap_or_default()
}

/// Case-insensitive comparison in which a run of digits counts by its value.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
  let (mut left, mut right) = (a.chars().peekable(), b.chars().peekable());
  loop {
    let order = match (left.peek().copied(), right.peek().copied()) {
      (None, None) => return Ordering::Equal,
      (None, Some(_)) => return Ordering::Less,
      (Some(_), None) => return Ordering::Greater,
      (Some(x), Some(y)) => compare_next(x, y, &mut left, &mut right),
    };
    if order != Ordering::Equal {
      return order;
    }
  }
}

type Chars<'a> = std::iter::Peekable<std::str::Chars<'a>>;

/// Compares the next digit run (or character) of both sides and moves past it.
fn compare_next(x: char, y: char, left: &mut Chars<'_>, right: &mut Chars<'_>) -> Ordering {
  if x.is_ascii_digit() && y.is_ascii_digit() {
    return take_number(left).cmp(&take_number(right));
  }
  left.next();
  right.next();
  x.to_lowercase().cmp(y.to_lowercase())
}

/// The value of the digit run at the front (leading zeros ignored), as digits only so it cannot overflow.
fn take_number(chars: &mut Chars<'_>) -> (usize, String) {
  let mut digits = String::new();
  while let Some(digit) = chars.next_if(char::is_ascii_digit) {
    digits.push(digit);
  }
  let trimmed = digits.trim_start_matches('0').to_string();
  (trimmed.len(), trimmed)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bb-media-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
  }

  fn names(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| name_of(path)).collect()
  }

  #[test]
  fn a_drop_keeps_media_files_and_the_media_of_folders_only() {
    let dir = scratch("drop");
    let folder = dir.join("season");
    std::fs::create_dir_all(&folder).unwrap();
    for name in ["ep2.mkv", "ep10.mkv", "notes.txt"] {
      std::fs::write(folder.join(name), b"x").unwrap();
    }
    for name in ["one.mp4", "one.srt", "readme.txt"] {
      std::fs::write(dir.join(name), b"x").unwrap();
    }
    let dropped = vec![
      dir.join("readme.txt"),
      dir.join("one.srt"),
      dir.join("one.mp4"),
      folder,
    ];
    assert_eq!(
      names(&media_in(&dropped)),
      ["one.mp4", "ep2.mkv", "ep10.mkv"]
    );
    assert!(media_in(&[dir.join("readme.txt")]).is_empty());
    assert!(media_in(&[]).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn numbers_sort_by_value_and_case_is_ignored() {
    let mut list = vec!["ep10.mkv", "Ep2.mkv", "ep1.mkv", "ep02.mkv"];
    list.sort_by(|a, b| natural_cmp(a, b));
    assert_eq!(list, ["ep1.mkv", "Ep2.mkv", "ep02.mkv", "ep10.mkv"]);
    assert_eq!(natural_cmp("a", "a"), Ordering::Equal);
    assert_eq!(natural_cmp("a", "ab"), Ordering::Less);
    assert_eq!(
      natural_cmp("99999999999999999999999", "100000000000000000000000"),
      Ordering::Less
    );
  }

  #[test]
  fn media_is_recognised_by_extension() {
    assert!(is_media(Path::new("a/Film.MKV")));
    assert!(!is_media(Path::new("a/film.srt")));
    assert!(!is_media(Path::new("a/film")));
  }

  #[test]
  fn a_folder_gives_its_media_files_in_natural_order() {
    let dir = scratch("folder");
    for name in ["b10.mkv", "b2.mp4", "notes.txt", "b2.srt"] {
      std::fs::write(dir.join(name), b"").unwrap();
    }
    std::fs::create_dir(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub").join("c.mkv"), b"").unwrap();
    assert_eq!(
      names(&expand(std::slice::from_ref(&dir))),
      ["b2.mp4", "b10.mkv"]
    );
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_folder_skips_hidden_files_but_a_hidden_file_given_by_name_opens() {
    let dir = scratch("folder-hidden");
    for name in [".hidden.mp4", "a.mkv"] {
      std::fs::write(dir.join(name), b"").unwrap();
    }
    assert_eq!(names(&expand(std::slice::from_ref(&dir))), ["a.mkv"]);
    let hidden = dir.join(".hidden.mp4");
    assert_eq!(names(&expand(&[hidden])), [".hidden.mp4"]);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn named_files_stay_in_the_given_order_and_subtitles_drop_out() {
    let files = [
      PathBuf::from("/x/z.mkv"),
      PathBuf::from("/x/a.srt"),
      PathBuf::from("/x/a.webm"),
    ];
    assert_eq!(names(&expand(&files)), ["z.mkv", "a.webm"]);
  }

  #[test]
  fn a_missing_folder_gives_nothing() {
    assert!(folder_files(Path::new("/nonexistent/bb")).is_empty());
  }

  fn touch(dir: &Path, name: impl AsRef<std::ffi::OsStr>) -> PathBuf {
    let path = dir.join(name.as_ref());
    std::fs::write(&path, b"").unwrap();
    path
  }

  #[test]
  fn siblings_are_in_natural_order_with_the_opened_index() {
    let dir = scratch("sib-order");
    for name in ["ep10.mkv", "ep1.mkv", "ep2.mkv"] {
      touch(&dir, name);
    }
    let (list, index) = siblings_of(&dir.join("ep2.mkv")).unwrap();
    assert_eq!(names(&list), ["ep1.mkv", "ep2.mkv", "ep10.mkv"]);
    assert_eq!(index, 1);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn siblings_skip_hidden_files_other_extensions_and_subfolders() {
    let dir = scratch("sib-filter");
    for name in ["a.mkv", ".hidden.mkv", "notes.txt", "a.srt", "b.mp4"] {
      touch(&dir, name);
    }
    std::fs::create_dir(dir.join("c.mkv")).unwrap();
    std::fs::create_dir(dir.join("sub")).unwrap();
    touch(&dir.join("sub"), "d.mkv");
    let (list, index) = siblings_of(&dir.join("a.mkv")).unwrap();
    assert_eq!(names(&list), ["a.mkv", "b.mp4"]);
    assert_eq!(index, 0);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn the_opened_file_stays_even_when_the_filter_would_drop_it() {
    let dir = scratch("sib-kept");
    for name in ["a.mkv", "c.mkv", "b.xyz", ".b2.mkv"] {
      touch(&dir, name);
    }
    for name in ["b.xyz", ".b2.mkv"] {
      let (list, index) = siblings_of(&dir.join(name)).unwrap();
      assert_eq!(list[index], dir.join(name));
      assert_eq!(
        list.iter().filter(|item| **item == dir.join(name)).count(),
        1
      );
      assert_eq!(list.len(), 3);
    }
    let (list, _) = siblings_of(&dir.join("a.mkv")).unwrap();
    assert_eq!(names(&list), ["a.mkv", "c.mkv"]);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_vanished_opened_file_is_still_listed_but_a_vanished_folder_gives_none() {
    let dir = scratch("sib-gone");
    touch(&dir, "a.mkv");
    let (list, index) = siblings_of(&dir.join("gone.mkv")).unwrap();
    assert_eq!(names(&list), ["a.mkv", "gone.mkv"]);
    assert_eq!(index, 1);
    assert!(siblings_of(Path::new("/nonexistent/bb/a.mkv")).is_none());
    assert!(siblings_of(Path::new("/")).is_none());
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_relative_path_without_folder_lists_the_current_directory_once() {
    let (list, index) = siblings_of(Path::new("Cargo.toml")).unwrap();
    assert_eq!(list, [PathBuf::from("Cargo.toml")]);
    assert_eq!(index, 0);
  }

  #[test]
  fn siblings_follow_symlinks_to_files_but_not_to_folders() {
    let dir = scratch("sib-links");
    let target = touch(&dir, "real.mkv");
    std::os::unix::fs::symlink(&target, dir.join("link.mkv")).unwrap();
    std::os::unix::fs::symlink(dir.join("missing.mkv"), dir.join("dead.mkv")).unwrap();
    std::fs::create_dir(dir.join("folder")).unwrap();
    std::os::unix::fs::symlink(dir.join("folder"), dir.join("dirlink.mkv")).unwrap();
    let (list, _) = siblings_of(&target).unwrap();
    assert_eq!(names(&list), ["link.mkv", "real.mkv"]);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn odd_names_are_listed_including_non_utf8() {
    use std::os::unix::ffi::OsStrExt;
    let dir = scratch("sib-odd");
    touch(&dir, "my film (1).mkv");
    touch(&dir, "Übung ö 日本語.mp4");
    touch(&dir, "a\u{1}b.mkv");
    let raw = touch(&dir, std::ffi::OsStr::from_bytes(b"bad\xff\xfe.mkv"));
    touch(&dir, std::ffi::OsStr::from_bytes(b"bad\xfd.mkv"));
    let (list, index) = siblings_of(&raw).unwrap();
    assert_eq!(list.len(), 5);
    assert_eq!(list[index], raw);
    let mut unique = list.clone();
    unique.dedup();
    assert_eq!(unique.len(), 5);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn an_unreadable_folder_gives_none() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("sib-denied");
    let file = touch(&dir, "a.mkv");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
    let readable = std::fs::read_dir(&dir).is_ok(); // root ignores the mode
    let result = siblings_of(&file);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !readable {
      assert!(result.is_none());
    }
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_folder_of_5000_files_is_listed_quickly() {
    let dir = scratch("sib-many");
    for number in 0..5000 {
      touch(&dir, format!("clip{number}.mkv"));
    }
    let started = std::time::Instant::now();
    let (list, index) = siblings_of(&dir.join("clip2500.mkv")).unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    assert_eq!(list.len(), 5000);
    assert_eq!(index, 2500);
    assert_eq!(name_of(&list[4999]), "clip4999.mkv");
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_dropped_folder_of_5000_files_is_read_quickly() {
    let dir = scratch("drop-many");
    for number in 0..5000 {
      touch(&dir, format!("clip{number}.mkv"));
    }
    let started = std::time::Instant::now();
    let items = media_in(std::slice::from_ref(&dir));
    let elapsed = started.elapsed();
    println!("media_in on 5000 files: {elapsed:?}");
    assert_eq!(items.len(), 5000);
    assert!(elapsed < std::time::Duration::from_millis(200));
    let _ = std::fs::remove_dir_all(&dir);
  }
}
