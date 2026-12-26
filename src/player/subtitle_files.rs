//! Which files count as subtitles, for the files dropped on the window and the file dialog of the track menu.

use std::path::{Path, PathBuf};

/// The sidecar formats of AC-4.2; mpv's `sub-auto-exts` is set to the same list.
pub const SUBTITLE_EXTENSIONS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub"];

#[cfg(test)]
pub fn is_subtitle(path: &str) -> bool {
  has_subtitle_extension(Path::new(path))
}

fn has_subtitle_extension(path: &Path) -> bool {
  path
    .extension()
    .and_then(|extension| extension.to_str())
    .is_some_and(|extension| {
      SUBTITLE_EXTENSIONS
        .iter()
        .any(|known| known.eq_ignore_ascii_case(extension))
    })
}

/// A file with a subtitle extension; a folder that happens to be named `x.srt` is not one.
pub fn is_subtitle_file(path: &Path) -> bool {
  has_subtitle_extension(path) && !path.is_dir()
}

/// The paths of a drop sorted by what they are: `other` (media files and folders) becomes the playlist.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct DropPlan {
  pub subtitles: Vec<PathBuf>,
  pub other: Vec<PathBuf>,
}

pub fn plan_drop(paths: &[PathBuf]) -> DropPlan {
  let mut plan = DropPlan::default();
  for path in paths {
    if is_subtitle_file(path) {
      plan.subtitles.push(path.clone());
    } else {
      plan.other.push(path.clone());
    }
  }
  plan
}

/// The file name of a path, for the on-screen message.
pub fn file_name(path: &str) -> String {
  Path::new(path)
    .file_name()
    .and_then(|name| name.to_str())
    .unwrap_or(path)
    .to_string()
}

#[cfg(test)]
mod tests {
  use super::*;

  fn texts(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).collect()
  }

  #[test]
  fn the_five_formats_are_subtitles_in_any_case() {
    for name in [
      "a.srt",
      "a.ass",
      "a.ssa",
      "a.vtt",
      "a.sub",
      "/x/y/Film.SRT",
      "b.Ass",
    ] {
      assert!(is_subtitle(name), "{name}");
    }
  }

  #[test]
  fn other_files_are_not() {
    for name in ["a.mkv", "a.txt", "srt", "a.srt.bak", "", "/x/.srt", "dir/"] {
      assert!(!is_subtitle(name), "{name}");
    }
  }

  #[test]
  fn a_drop_is_split_and_keeps_its_order() {
    let plan = plan_drop(&texts(&[
      "/a/one.srt",
      "/a/movie.mkv",
      "/a/two.vtt",
      "/a/readme",
    ]));
    assert_eq!(plan.subtitles, texts(&["/a/one.srt", "/a/two.vtt"]));
    assert_eq!(plan.other, texts(&["/a/movie.mkv", "/a/readme"]));
    assert_eq!(plan_drop(&[]), DropPlan::default());
  }

  #[test]
  fn a_folder_named_like_a_subtitle_is_not_one() {
    let dir = std::env::temp_dir().join(format!("bb-subdir-{}", std::process::id()));
    let folder = dir.join("x.srt");
    std::fs::create_dir_all(&folder).unwrap();
    let file = dir.join("y.srt");
    std::fs::write(&file, b"").unwrap();
    assert!(!is_subtitle_file(&folder));
    assert!(is_subtitle_file(&file));
    let plan = plan_drop(&[folder.clone(), file.clone()]);
    assert_eq!(plan.subtitles, vec![file]);
    assert_eq!(plan.other, vec![folder]);
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn the_message_shows_only_the_file_name() {
    assert_eq!(file_name("/a/b/Film.en.srt"), "Film.en.srt");
    assert_eq!(file_name("plain.srt"), "plain.srt");
  }
}
