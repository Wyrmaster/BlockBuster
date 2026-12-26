//! Screenshots of the current frame as PNG (AC-10.2): the file name is built from the video name and the time, and
//! never replaces an existing file. The naming is plain logic; `Engine::save_screenshot` asks mpv for the picture.

use std::path::{Path, PathBuf};

use super::engine::Engine;
use super::error::Result;

/// File names are limited to 255 bytes; the stem leaves room for the time stamp, `-N` and `.png`.
const MAX_STEM_BYTES: usize = 200;

/// `<video name>_<timestamp>.png`, with characters that do not belong in a file name replaced by `_`.
pub fn file_name(stem: &str, stamp: &str) -> String {
  let clean: String = stem
    .chars()
    .map(|c| {
      if c.is_control() || "/\\:*?\"<>|".contains(c) {
        '_'
      } else {
        c
      }
    })
    .collect();
  let clean = cut_to_bytes(&clean, MAX_STEM_BYTES);
  let clean = clean.trim().trim_start_matches('.');
  let clean = if clean.is_empty() {
    "BlockBuster"
  } else {
    clean
  };
  format!("{clean}_{stamp}.png")
}

fn cut_to_bytes(text: &str, limit: usize) -> &str {
  let mut end = text.len().min(limit);
  while !text.is_char_boundary(end) {
    end -= 1;
  }
  &text[..end]
}

/// The Pictures folder when it exists, else the home folder (a missing folder is not created).
pub fn target_dir(
  pictures: Option<PathBuf>,
  home: PathBuf,
  is_dir: impl Fn(&Path) -> bool,
) -> PathBuf {
  pictures.filter(|dir| is_dir(dir)).unwrap_or(home)
}

/// The first free path in `dir`: `name`, then `name` with `-2`, `-3` and so on before the extension.
pub fn unique_path(dir: &Path, name: &str, exists: impl Fn(&Path) -> bool) -> PathBuf {
  let first = dir.join(name);
  if !exists(&first) {
    return first;
  }
  let (stem, extension) = name.rsplit_once('.').unwrap_or((name, "png"));
  (2..)
    .map(|number| dir.join(format!("{stem}-{number}.{extension}")))
    .find(|path| !exists(path))
    .unwrap_or(first)
}

impl Engine {
  /// The name of the loaded file without its extension, if something is loaded.
  pub fn media_stem(&self) -> Option<String> {
    self.handle().get_property::<String>("filename/no-ext").ok()
  }

  /// Writes the decoded frame (without subtitles) to `path`; the format follows the extension. Fails with some
  /// hardware decoders (nvdec), whose frames mpv cannot convert; the UI then saves the rendered picture instead.
  pub fn save_screenshot(&self, path: &Path) -> Result<()> {
    self
      .handle()
      .command("screenshot-to-file", &[&path.to_string_lossy(), "video"])?;
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_name_holds_the_video_and_the_time() {
    assert_eq!(
      file_name("Holiday", "20261226-101500"),
      "Holiday_20261226-101500.png"
    );
  }

  #[test]
  fn path_characters_and_control_characters_are_replaced() {
    assert_eq!(file_name("a/b\\c:d\n", "t"), "a_b_c_d__t.png");
    assert_eq!(file_name("..hidden", "t"), "hidden_t.png");
  }

  #[test]
  fn an_empty_name_falls_back_to_the_app_name() {
    assert_eq!(file_name("", "t"), "BlockBuster_t.png");
    assert_eq!(file_name("  ", "t"), "BlockBuster_t.png");
  }

  #[test]
  fn very_long_names_are_cut_by_bytes_on_a_character_boundary() {
    let name = file_name(&"x".repeat(500), "t");
    assert_eq!(name.len(), MAX_STEM_BYTES + "_t.png".len());
    let wide = file_name(&"日".repeat(100), "20261226-101500");
    assert!(wide.len() <= 255, "{}", wide.len());
    assert!(wide.starts_with('日'));
  }

  #[test]
  fn a_missing_pictures_folder_falls_back_to_home() {
    let home = PathBuf::from("/home/u");
    let pictures = Some(PathBuf::from("/home/u/Pictures"));
    assert_eq!(
      target_dir(pictures.clone(), home.clone(), |_| true),
      PathBuf::from("/home/u/Pictures")
    );
    assert_eq!(target_dir(pictures, home.clone(), |_| false), home);
    assert_eq!(target_dir(None, home.clone(), |_| true), home);
  }

  #[test]
  fn an_existing_file_is_never_replaced() {
    let dir = Path::new("/pics");
    let taken = [PathBuf::from("/pics/a.png"), PathBuf::from("/pics/a-2.png")];
    let path = unique_path(dir, "a.png", |candidate| {
      taken.iter().any(|t| t == candidate)
    });
    assert_eq!(path, PathBuf::from("/pics/a-3.png"));
    assert_eq!(
      unique_path(dir, "b.png", |_| false),
      PathBuf::from("/pics/b.png")
    );
  }
}
