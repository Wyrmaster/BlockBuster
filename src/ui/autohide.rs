//! When the controls hide. Time is passed in, so this runs headless in tests.

use std::time::{Duration, Instant};

pub const IDLE: Duration = Duration::from_secs(3);

/// Controls stay while paused (unless fullscreen) and while the user holds a slider.
pub fn may_hide(paused: bool, fullscreen: bool, interacting: bool) -> bool {
  !interacting && (fullscreen || !paused)
}

pub struct AutohideState {
  last_activity: Instant,
  visible: bool,
}

impl AutohideState {
  pub fn new(now: Instant) -> Self {
    Self {
      last_activity: now,
      visible: true,
    }
  }

  pub fn visible(&self) -> bool {
    self.visible
  }

  /// Pointer movement or a key press. True when the controls were hidden and have to be shown again.
  pub fn poke(&mut self, now: Instant) -> bool {
    self.last_activity = now;
    !std::mem::replace(&mut self.visible, true)
  }

  /// True when the controls have to hide now.
  pub fn tick(&mut self, now: Instant, may_hide: bool) -> bool {
    let idle = now.saturating_duration_since(self.last_activity) >= IDLE;
    let hide = self.visible && idle && may_hide;
    if hide {
      self.visible = false;
    }
    hide
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
  }

  #[test]
  fn hides_after_three_idle_seconds() {
    let start = Instant::now();
    let mut state = AutohideState::new(start);
    assert!(!state.tick(after(start, 2999), true));
    assert!(state.tick(after(start, 3000), true));
    assert!(!state.visible());
    assert!(
      !state.tick(after(start, 4000), true),
      "reports the change once"
    );
  }

  #[test]
  fn activity_restarts_the_timer_and_shows_again() {
    let start = Instant::now();
    let mut state = AutohideState::new(start);
    assert!(!state.poke(after(start, 2000)), "already visible");
    assert!(!state.tick(after(start, 4000), true));
    assert!(state.tick(after(start, 5000), true));
    assert!(state.poke(after(start, 6000)), "was hidden");
    assert!(state.visible());
  }

  #[test]
  fn stays_while_it_may_not_hide() {
    let start = Instant::now();
    let mut state = AutohideState::new(start);
    assert!(!state.tick(after(start, 10_000), false));
    assert!(state.visible());
  }

  #[test]
  fn policy_follows_state() {
    assert!(may_hide(false, false, false), "playing");
    assert!(!may_hide(true, false, false), "paused in a window");
    assert!(may_hide(true, true, false), "paused in fullscreen");
    assert!(!may_hide(false, true, true), "slider held");
  }
}
