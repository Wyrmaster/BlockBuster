//! The window size and maximized state in `window.json` next to `config.json`, restored at the next start (AC-8.3).
//! A missing or unreadable file means "no stored size", so the window opens at the size of the first video. GTK 4 can
//! neither read nor set a window position, so the position is left to the compositor. No GTK types.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::atomic;
use super::config::Config;
use super::json::{self, Json};

const FILE_NAME: &str = "window.json";
const WIDTH: &str = "width";
const HEIGHT: &str = "height";
const MAXIMIZED: &str = "maximized";

/// Sizes outside this range are ignored when loading, so a damaged file cannot make the window unusable.
const MIN_SIDE: i32 = 200;
const MAX_SIDE: i32 = 16384;

/// What is stored: the window size (`None` when the file holds none that is usable) and the maximized flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowState {
  pub size: Option<(i32, i32)>,
  pub maximized: bool,
}

impl WindowState {
  pub fn default_path() -> PathBuf {
    Config::default_path().with_file_name(FILE_NAME)
  }

  pub fn load() -> Option<Self> {
    Self::load_from(&Self::default_path())
  }

  pub fn save(&self) -> io::Result<()> {
    self.save_to(&Self::default_path())
  }

  /// A file that is not JSON (or not an object) is moved aside; a valid one with unusable sizes only loses the size.
  pub fn load_from(path: &Path) -> Option<Self> {
    let text = match fs::read_to_string(path) {
      Ok(text) => text,
      Err(error) => {
        if error.kind() == io::ErrorKind::InvalidData {
          atomic::quarantine(path);
        }
        return None;
      }
    };
    let state = Self::from_text(&text);
    if state.is_none() {
      atomic::quarantine(path);
    }
    state
  }

  pub fn save_to(&self, path: &Path) -> io::Result<()> {
    let mut members = Vec::new();
    if let Some((width, height)) = self.size {
      members.push((WIDTH.to_string(), Json::Num(f64::from(width))));
      members.push((HEIGHT.to_string(), Json::Num(f64::from(height))));
    }
    members.push((MAXIMIZED.to_string(), Json::Bool(self.maximized)));
    atomic::write_atomic(path, &Json::Obj(members).to_json_string())
  }

  fn from_text(text: &str) -> Option<Self> {
    let root = json::parse(text)?;
    if !matches!(root, Json::Obj(_)) {
      return None;
    }
    let size = side(&root, WIDTH).zip(side(&root, HEIGHT));
    Some(Self {
      size,
      maximized: matches!(root.get(MAXIMIZED), Some(Json::Bool(true))),
    })
  }
}

fn side(root: &Json, key: &str) -> Option<i32> {
  let value = root.get(key)?.as_f64()?;
  let in_range = value.is_finite() && (f64::from(MIN_SIDE)..=f64::from(MAX_SIDE)).contains(&value);
  in_range.then(|| value.round() as i32)
}

pub fn usable(size: (i32, i32)) -> bool {
  (MIN_SIDE..=MAX_SIDE).contains(&size.0) && (MIN_SIDE..=MAX_SIDE).contains(&size.1)
}

/// What to write when the window closes. A maximized window reports the maximized size, so its normal size is the
/// last one seen while it was not maximized (`tracked`). Sizes below the minimum (a window that was never laid out)
/// are never written: the next candidate, finally the stored size, is kept instead.
pub fn state_to_save(
  maximized: bool,
  current: (i32, i32),
  tracked: Option<(i32, i32)>,
  previous: Option<WindowState>,
) -> WindowState {
  let live = (!maximized).then_some(current);
  let size = [live, tracked, previous.and_then(|state| state.size)]
    .into_iter()
    .flatten()
    .find(|size| usable(*size));
  WindowState { size, maximized }
}

/// The stored size limited to the screen, so a window saved on a large monitor still fits on a small one.
pub fn clamp_to_screen(size: (i32, i32), screen: Option<(i32, i32)>) -> (i32, i32) {
  match screen {
    Some((width, height)) if width > 0 && height > 0 => (
      size.0.min(width).max(MIN_SIDE),
      size.1.min(height).max(MIN_SIDE),
    ),
    _ => size,
  }
}

/// The window size for a first start: the video's own size, scaled down (never up) to fit inside `fraction` of the
/// screen, keeping the video's proportions. `None` when a size is unknown or zero.
pub fn fit_to_screen(video: (i64, i64), screen: (i32, i32), fraction: f64) -> Option<(i32, i32)> {
  if video.0 <= 0 || video.1 <= 0 || screen.0 <= 0 || screen.1 <= 0 {
    return None;
  }
  let (vw, vh) = (video.0 as f64, video.1 as f64);
  let scale = (f64::from(screen.0) * fraction / vw)
    .min(f64::from(screen.1) * fraction / vh)
    .min(1.0);
  Some((
    ((vw * scale).round() as i32).max(MIN_SIDE),
    ((vh * scale).round() as i32).max(MIN_SIDE),
  ))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn tempdir(name: &str) -> PathBuf {
    let dir =
      std::env::temp_dir().join(format!("blockbuster-window-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
  }

  const SAMPLE: WindowState = WindowState {
    size: Some((1280, 720)),
    maximized: true,
  };

  #[test]
  fn a_missing_file_means_no_state() {
    assert_eq!(
      WindowState::load_from(&tempdir("missing").join(FILE_NAME)),
      None
    );
  }

  #[test]
  fn saved_state_loads_back() {
    let path = tempdir("roundtrip").join("sub").join(FILE_NAME);
    SAMPLE.save_to(&path).unwrap();
    assert_eq!(WindowState::load_from(&path), Some(SAMPLE));
  }

  #[test]
  fn a_corrupt_file_is_moved_aside() {
    for (index, bad) in ["not json", "[1]", "42"].into_iter().enumerate() {
      let dir = tempdir(&format!("corrupt{index}"));
      let path = dir.join(FILE_NAME);
      fs::write(&path, bad).unwrap();
      assert_eq!(WindowState::load_from(&path), None);
      assert!(!path.exists());
      assert!(dir.join("window.json.corrupt").exists());
    }
  }

  #[test]
  fn unusable_sizes_are_ignored_but_the_file_and_the_flag_stay() {
    for text in [
      r#"{"width":0,"height":720,"maximized":true}"#,
      r#"{"width":1280,"height":-5,"maximized":true}"#,
      r#"{"width":99999,"height":720,"maximized":true}"#,
      r#"{"width":"wide","height":720,"maximized":true}"#,
      r#"{"height":720,"maximized":true}"#,
    ] {
      let path = tempdir("range").join(FILE_NAME);
      fs::write(&path, text).unwrap();
      let state = WindowState::load_from(&path).expect(text);
      assert_eq!(
        state,
        WindowState {
          size: None,
          maximized: true
        },
        "{text}"
      );
      assert!(path.exists(), "{text}");
    }
  }

  #[test]
  fn maximized_defaults_to_false() {
    let state = WindowState::from_text(r#"{"width":800,"height":600}"#).unwrap();
    assert!(!state.maximized);
  }

  #[test]
  fn a_normal_window_saves_its_current_size() {
    let state = state_to_save(false, (900, 500), Some((800, 400)), None);
    assert_eq!(
      state,
      WindowState {
        size: Some((900, 500)),
        maximized: false
      }
    );
  }

  #[test]
  fn a_maximized_window_saves_the_last_normal_size() {
    let state = state_to_save(true, (1920, 1080), Some((800, 400)), None);
    assert_eq!(
      state,
      WindowState {
        size: Some((800, 400)),
        maximized: true
      }
    );
  }

  #[test]
  fn too_small_sizes_are_never_written() {
    let previous = Some(SAMPLE);
    let state = state_to_save(false, (1, 1), None, previous);
    assert_eq!(state.size, Some((1280, 720)));
    assert_eq!(state_to_save(false, (0, 0), None, None).size, None);
    assert_eq!(
      state_to_save(true, (1920, 1080), Some((10, 10)), previous).size,
      Some((1280, 720))
    );
  }

  #[test]
  fn a_stored_size_is_limited_to_the_screen() {
    assert_eq!(
      clamp_to_screen((3000, 2000), Some((1920, 1080))),
      (1920, 1080)
    );
    assert_eq!(clamp_to_screen((800, 600), Some((1920, 1080))), (800, 600));
    assert_eq!(clamp_to_screen((3000, 2000), None), (3000, 2000));
    assert_eq!(clamp_to_screen((3000, 2000), Some((0, 0))), (3000, 2000));
  }

  #[test]
  fn a_small_video_keeps_its_size() {
    assert_eq!(
      fit_to_screen((640, 360), (1920, 1080), 0.9),
      Some((640, 360))
    );
  }

  #[test]
  fn a_large_video_is_scaled_to_the_screen_with_its_proportions() {
    assert_eq!(
      fit_to_screen((3840, 2160), (1920, 1080), 0.9),
      Some((1728, 972))
    );
    assert_eq!(
      fit_to_screen((2000, 4000), (1920, 1080), 0.9),
      Some((486, 972))
    );
  }

  #[test]
  fn unknown_sizes_give_nothing() {
    assert_eq!(fit_to_screen((0, 100), (1920, 1080), 0.9), None);
    assert_eq!(fit_to_screen((100, 100), (0, 0), 0.9), None);
  }
}
