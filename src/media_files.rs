//! Which files make a playlist: the files and folders given to "open", turned into an ordered list of files. No GTK
//! types. A folder contributes its media files (not its subfolders) in natural order, so `ep2` comes before `ep10`.

use std::cmp::Ordering;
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

fn folder_files(folder: &Path) -> Vec<PathBuf> {
  let Ok(entries) = std::fs::read_dir(folder) else {
    return Vec::new();
  };
  let mut files: Vec<PathBuf> = entries
    .filter_map(Result::ok)
    .map(|entry| entry.path())
    .filter(|path| path.is_file() && is_media(path))
    .collect();
  files.sort_by(|a, b| natural_cmp(&name_of(a), &name_of(b)));
  files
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
}
