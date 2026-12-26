//! Aspect ratio, rotation and flips of the picture (AC-8.5), as mpv properties. The mapping is plain data; the
//! `Engine` methods at the bottom only send it to mpv. Settings are written synchronously: they are rare, and a
//! cycle key has to read the value the previous press wrote.

use super::engine::Engine;
use super::error::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AspectMode {
  Auto,
  Wide16x9,
  Standard4x3,
  Ultrawide21x9,
  /// Zooms until the window is full, cropping the overflow.
  Fill,
  /// Stretches to the window and ignores the proportions.
  Stretch,
}

impl AspectMode {
  pub const ALL: [Self; 6] = [
    Self::Auto,
    Self::Wide16x9,
    Self::Standard4x3,
    Self::Ultrawide21x9,
    Self::Fill,
    Self::Stretch,
  ];

  /// The identifier of the menu action and the text of the on-screen message.
  pub fn id(self) -> &'static str {
    match self {
      Self::Auto => "auto",
      Self::Wide16x9 => "16:9",
      Self::Standard4x3 => "4:3",
      Self::Ultrawide21x9 => "21:9",
      Self::Fill => "fill",
      Self::Stretch => "stretch",
    }
  }

  pub fn label(self) -> &'static str {
    match self {
      Self::Auto => "Auto",
      Self::Wide16x9 => "16:9",
      Self::Standard4x3 => "4:3",
      Self::Ultrawide21x9 => "21:9",
      Self::Fill => "Fill",
      Self::Stretch => "Stretch",
    }
  }

  pub fn from_id(id: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|mode| mode.id() == id)
  }

  /// The next mode in the list, wrapping around.
  pub fn next(self) -> Self {
    let index = Self::ALL.iter().position(|mode| *mode == self).unwrap_or(0);
    Self::ALL[(index + 1) % Self::ALL.len()]
  }

  /// The mpv properties (`video-aspect-override`, `panscan`, `keepaspect`) that make this mode.
  pub fn properties(self) -> [(&'static str, &'static str); 3] {
    let ratio = match self {
      Self::Wide16x9 => "16:9",
      Self::Standard4x3 => "4:3",
      Self::Ultrawide21x9 => "21:9",
      _ => "no",
    };
    [
      ("video-aspect-override", ratio),
      ("panscan", if self == Self::Fill { "1" } else { "0" }),
      (
        "keepaspect",
        if self == Self::Stretch { "no" } else { "yes" },
      ),
    ]
  }
}

/// The next rotation clockwise in degrees: 0, 90, 180, 270, 0. Any other value (mpv allows 0 to 359) snaps to the
/// next quarter turn.
pub fn next_rotation(degrees: i64) -> i64 {
  (degrees.rem_euclid(360) / 90 + 1) * 90 % 360
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flip {
  Horizontal,
  Vertical,
}

impl Flip {
  /// The mpv video filter.
  pub fn filter(self) -> &'static str {
    match self {
      Self::Horizontal => "hflip",
      Self::Vertical => "vflip",
    }
  }
}

impl Engine {
  pub fn set_aspect_mode(&self, mode: AspectMode) -> Result<()> {
    for (name, value) in mode.properties() {
      self.handle().set_property(name, value)?;
    }
    Ok(())
  }

  /// The size the picture is shown at (after aspect correction), once mpv has set up the video.
  pub fn display_size(&self) -> Option<(i64, i64)> {
    let width = self.handle().get_property::<i64>("dwidth").ok()?;
    let height = self.handle().get_property::<i64>("dheight").ok()?;
    (width > 0 && height > 0).then_some((width, height))
  }

  /// Turns the picture a quarter turn clockwise and returns the new angle.
  pub fn rotate_video(&self) -> Result<i64> {
    let current = self
      .handle()
      .get_property::<i64>("video-rotate")
      .unwrap_or(0);
    let next = next_rotation(current);
    self.handle().set_property("video-rotate", next)?;
    Ok(next)
  }

  /// Adds or removes the flip filter; `on` is the wanted state.
  pub fn set_flip(&self, flip: Flip, on: bool) -> Result<()> {
    let command = if on { "add" } else { "remove" };
    self.handle().command("vf", &[command, flip.filter()])?;
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_modes_cycle_through_all_six_and_wrap() {
    let mut mode = AspectMode::Auto;
    let mut seen = Vec::new();
    for _ in 0..6 {
      seen.push(mode);
      mode = mode.next();
    }
    assert_eq!(seen, AspectMode::ALL);
    assert_eq!(mode, AspectMode::Auto);
  }

  #[test]
  fn ids_round_trip() {
    for mode in AspectMode::ALL {
      assert_eq!(AspectMode::from_id(mode.id()), Some(mode));
    }
    assert_eq!(AspectMode::from_id("5:4"), None);
  }

  #[test]
  fn ratios_override_the_aspect_and_keep_the_proportions() {
    let props = AspectMode::Standard4x3.properties();
    assert_eq!(props[0], ("video-aspect-override", "4:3"));
    assert_eq!(props[1], ("panscan", "0"));
    assert_eq!(props[2], ("keepaspect", "yes"));
  }

  #[test]
  fn fill_zooms_and_stretch_drops_the_proportions() {
    assert_eq!(AspectMode::Fill.properties()[1], ("panscan", "1"));
    assert_eq!(AspectMode::Fill.properties()[2], ("keepaspect", "yes"));
    assert_eq!(AspectMode::Stretch.properties()[2], ("keepaspect", "no"));
    assert_eq!(AspectMode::Stretch.properties()[1], ("panscan", "0"));
  }

  #[test]
  fn auto_undoes_every_other_mode() {
    let auto = AspectMode::Auto.properties();
    assert_eq!(auto[0], ("video-aspect-override", "no"));
    assert_eq!(auto[1], ("panscan", "0"));
    assert_eq!(auto[2], ("keepaspect", "yes"));
  }

  #[test]
  fn rotation_goes_in_quarter_turns_and_wraps() {
    assert_eq!(next_rotation(0), 90);
    assert_eq!(next_rotation(90), 180);
    assert_eq!(next_rotation(180), 270);
    assert_eq!(next_rotation(270), 0);
    assert_eq!(next_rotation(45), 90);
    assert_eq!(next_rotation(-90), 0);
  }

  #[test]
  fn flips_name_their_filters() {
    assert_eq!(Flip::Horizontal.filter(), "hflip");
    assert_eq!(Flip::Vertical.filter(), "vflip");
  }
}
