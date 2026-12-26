//! The subtitle options the user can change, and how they map to mpv. The preferences window (T-22) edits a value of
//! this type; nothing here knows about it.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubtitleSettings {
  /// Size in percent of mpv's default size.
  pub size_percent: u32,
}

impl SubtitleSettings {
  pub const MIN_PERCENT: u32 = 30;
  pub const MAX_PERCENT: u32 = 300;
  pub const DEFAULT_PERCENT: u32 = 100;

  pub fn new(size_percent: u32) -> Self {
    Self {
      size_percent: size_percent.clamp(Self::MIN_PERCENT, Self::MAX_PERCENT),
    }
  }

  /// The value of mpv's `sub-scale` (1 is the default size).
  pub fn scale(&self) -> f64 {
    f64::from(self.size_percent) / 100.0
  }
}

impl Default for SubtitleSettings {
  fn default() -> Self {
    Self::new(Self::DEFAULT_PERCENT)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_default_is_the_normal_size() {
    assert_eq!(SubtitleSettings::default().scale(), 1.0);
  }

  #[test]
  fn percent_maps_to_the_scale() {
    assert_eq!(SubtitleSettings::new(150).scale(), 1.5);
    assert_eq!(SubtitleSettings::new(50).scale(), 0.5);
  }

  #[test]
  fn the_size_stays_in_range() {
    assert_eq!(SubtitleSettings::new(0).size_percent, 30);
    assert_eq!(SubtitleSettings::new(5000).size_percent, 300);
  }
}
