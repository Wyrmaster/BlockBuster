//! Seek bar and wheel arithmetic, free of GTK so it can be tested.

#[cfg(test)]
use crate::player::engine_props::VOLUME_MAX;
use std::time::{Duration, Instant};

use crate::player::levels;

/// Wheel up is positive (forward, louder), wheel down negative; GTK reports up as a negative `dy`.
pub fn wheel_direction(dy: f64) -> f64 {
  if dy < 0.0 {
    1.0
  } else if dy > 0.0 {
    -1.0
  } else {
    0.0
  }
}

/// `step` is the configured small seek step (`keymap::seek_steps`), the same one the arrow keys use.
pub fn wheel_seek_delta(dy: f64, step: f64) -> f64 {
  wheel_direction(dy) * step
}

pub fn volume_after_wheel(current: f64, dy: f64) -> f64 {
  levels::changed_volume(current, wheel_direction(dy))
}

/// A seek is asynchronous, so after the user lets go the thumb stays on the target until playback has arrived there.
pub const HOLD_TIMEOUT: Duration = Duration::from_secs(2);
/// Close enough to the target to follow playback again, in seconds.
pub const ARRIVED: f64 = 0.25;

#[derive(Debug, Default)]
pub struct ThumbHold {
  pending: Option<(f64, Instant)>,
}

impl ThumbHold {
  pub fn request(&mut self, target: f64, now: Instant) {
    self.pending = Some((target, now + HOLD_TIMEOUT));
  }

  /// The last requested target while it is still being waited for.
  pub fn target(&self) -> Option<f64> {
    self.pending.map(|(target, _)| target)
  }

  /// Whether the thumb stays on the target instead of following `position`. Ends the hold on arrival or timeout.
  pub fn holds(&mut self, position: f64, now: Instant) -> bool {
    let Some((target, deadline)) = self.pending else {
      return false;
    };
    if now >= deadline || (position - target).abs() < ARRIVED {
      self.pending = None;
      return false;
    }
    true
  }
}

/// Upper end of the seek bar; stays above zero so the scale is valid before a file is loaded.
pub fn scale_upper(duration: Option<f64>) -> f64 {
  duration
    .filter(|value| value.is_finite() && *value > 0.0)
    .unwrap_or(1.0)
}

/// A dragged value as a seek target: never negative, never past the end.
pub fn clamp_target(seconds: f64, upper: f64) -> f64 {
  if seconds.is_finite() {
    seconds.clamp(0.0, upper)
  } else {
    0.0
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn wheel_up_goes_forward_and_louder() {
    assert_eq!(wheel_seek_delta(-1.0, 5.0), 5.0);
    assert_eq!(wheel_seek_delta(1.0, 7.0), -7.0);
    assert_eq!(wheel_seek_delta(0.0, 5.0), 0.0);
    assert_eq!(volume_after_wheel(50.0, -1.0), 55.0);
    assert_eq!(volume_after_wheel(50.0, 2.0), 45.0);
  }

  #[test]
  fn volume_stays_in_range() {
    assert_eq!(volume_after_wheel(128.0, -1.0), VOLUME_MAX);
    assert_eq!(volume_after_wheel(2.0, 1.0), 0.0);
  }

  #[test]
  fn thumb_stays_on_the_target_until_playback_arrives() {
    let start = Instant::now();
    let mut hold = ThumbHold::default();
    assert!(!hold.holds(10.0, start));
    hold.request(50.0, start);
    assert_eq!(hold.target(), Some(50.0));
    assert!(hold.holds(10.0, start + Duration::from_millis(500)));
    assert!(hold.holds(49.0, start + Duration::from_millis(1500)));
    assert!(!hold.holds(50.1, start + Duration::from_millis(1600)));
    assert_eq!(hold.target(), None);
  }

  #[test]
  fn thumb_hold_gives_up_after_the_timeout() {
    let start = Instant::now();
    let mut hold = ThumbHold::default();
    hold.request(50.0, start);
    assert!(!hold.holds(10.0, start + HOLD_TIMEOUT));
    assert!(!hold.holds(10.0, start + HOLD_TIMEOUT));
  }

  #[test]
  fn scale_upper_is_never_zero() {
    assert_eq!(scale_upper(None), 1.0);
    assert_eq!(scale_upper(Some(0.0)), 1.0);
    assert_eq!(scale_upper(Some(f64::NAN)), 1.0);
    assert_eq!(scale_upper(Some(120.5)), 120.5);
  }

  #[test]
  fn targets_are_clamped() {
    assert_eq!(clamp_target(-4.0, 100.0), 0.0);
    assert_eq!(clamp_target(130.0, 100.0), 100.0);
    assert_eq!(clamp_target(42.0, 100.0), 42.0);
    assert_eq!(clamp_target(f64::NAN, 100.0), 0.0);
  }
}
