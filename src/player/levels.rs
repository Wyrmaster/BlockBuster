//! Stepping rules for speed and volume as plain functions, so they run without a player.

use super::engine_props::VOLUME_MAX;
use crate::keymap::{DelayChange, SpeedChange};

pub const SPEED_STEP: f64 = 0.25;
pub const SPEED_MIN: f64 = 0.25;
pub const SPEED_MAX: f64 = 4.0;
pub const VOLUME_STEP: f64 = 5.0;
/// One key press moves a delay by 100 ms; delays are kept in whole milliseconds, so repeated steps add up exactly.
pub const DELAY_STEP_MS: i32 = 100;
pub const DELAY_MAX_MS: i32 = 600_000;

/// The speed after a change, on the 0.25x grid between 0.25x and 4x.
pub fn changed_speed(current: f64, change: SpeedChange) -> f64 {
  let steps = (current / SPEED_STEP).round();
  let target = match change {
    SpeedChange::Faster => steps + 1.0,
    SpeedChange::Slower => steps - 1.0,
    SpeedChange::Reset => return 1.0,
  };
  (target * SPEED_STEP).clamp(SPEED_MIN, SPEED_MAX)
}

/// The volume after one step up (`sign` 1) or down (`sign` -1), between 0 and `VOLUME_MAX` (130 %).
pub fn changed_volume(current: f64, sign: f64) -> f64 {
  (current + sign * VOLUME_STEP).clamp(0.0, VOLUME_MAX)
}

/// The delay in milliseconds after a change, within plus or minus 10 minutes.
pub fn changed_delay(current_ms: i32, change: DelayChange) -> i32 {
  match change {
    DelayChange::Decrease => (current_ms - DELAY_STEP_MS).max(-DELAY_MAX_MS),
    DelayChange::Increase => (current_ms + DELAY_STEP_MS).min(DELAY_MAX_MS),
    DelayChange::Reset => 0,
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn speed_moves_in_quarter_steps() {
    assert_eq!(changed_speed(1.0, SpeedChange::Faster), 1.25);
    assert_eq!(changed_speed(1.0, SpeedChange::Slower), 0.75);
    assert_eq!(changed_speed(2.75, SpeedChange::Faster), 3.0);
  }

  #[test]
  fn speed_stops_at_the_ends() {
    assert_eq!(changed_speed(4.0, SpeedChange::Faster), 4.0);
    assert_eq!(changed_speed(0.25, SpeedChange::Slower), 0.25);
  }

  #[test]
  fn speed_snaps_to_the_grid_and_resets() {
    assert_eq!(changed_speed(1.1, SpeedChange::Faster), 1.25);
    assert_eq!(changed_speed(3.0, SpeedChange::Reset), 1.0);
  }

  #[test]
  fn volume_moves_by_five_and_stays_in_range() {
    assert_eq!(changed_volume(70.0, 1.0), 75.0);
    assert_eq!(changed_volume(70.0, -1.0), 65.0);
    assert_eq!(changed_volume(100.0, 1.0), 105.0);
    assert_eq!(changed_volume(130.0, 1.0), 130.0);
    assert_eq!(changed_volume(128.0, 1.0), 130.0);
    assert_eq!(changed_volume(2.0, -1.0), 0.0);
  }

  #[test]
  fn delays_move_by_100_ms_and_reset() {
    assert_eq!(changed_delay(0, DelayChange::Increase), 100);
    assert_eq!(changed_delay(100, DelayChange::Decrease), 0);
    assert_eq!(changed_delay(0, DelayChange::Decrease), -100);
    assert_eq!(changed_delay(-300, DelayChange::Reset), 0);
  }

  #[test]
  fn delays_stop_at_ten_minutes() {
    assert_eq!(
      changed_delay(DELAY_MAX_MS, DelayChange::Increase),
      DELAY_MAX_MS
    );
    assert_eq!(
      changed_delay(-DELAY_MAX_MS, DelayChange::Decrease),
      -DELAY_MAX_MS
    );
  }
}
