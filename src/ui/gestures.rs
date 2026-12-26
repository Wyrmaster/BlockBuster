//! Decision logic of the mouse gestures, free of GTK so it can be tested.

/// Pointer travel (in pixels) after which a press on the picture is a window drag and not a click.
pub const DRAG_THRESHOLD: f64 = 8.0;

pub fn is_window_drag(dx: f64, dy: f64) -> bool {
  dx.hypot(dy) >= DRAG_THRESHOLD
}

#[derive(Debug, PartialEq, Eq)]
pub enum ClickAction {
  Nothing,
  /// Pause once the double-click time has passed, unless `fire` rejects the token by then.
  PauseAfterDelay(u64),
  ToggleFullscreen,
}

/// Turns released clicks into actions. A single click is only a candidate until the double-click time is over:
/// a second click in that time cancels it, so a double click toggles fullscreen without pausing first.
#[derive(Default)]
pub struct ClickTracker {
  generation: u64,
  pending: Option<u64>,
}

impl ClickTracker {
  pub fn released(&mut self, n_press: i32) -> ClickAction {
    match n_press {
      1 => {
        self.generation += 1;
        self.pending = Some(self.generation);
        ClickAction::PauseAfterDelay(self.generation)
      }
      2 => {
        self.pending = None;
        ClickAction::ToggleFullscreen
      }
      _ => ClickAction::Nothing,
    }
  }

  /// True when the delayed single click with this token is still wanted; it can fire only once.
  pub fn fire(&mut self, token: u64) -> bool {
    if self.pending == Some(token) {
      self.pending = None;
      true
    } else {
      false
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn single_click_fires_after_the_delay() {
    let mut tracker = ClickTracker::default();
    let ClickAction::PauseAfterDelay(token) = tracker.released(1) else {
      panic!("expected a delayed pause");
    };
    assert!(tracker.fire(token));
    assert!(!tracker.fire(token), "fires once");
  }

  #[test]
  fn double_click_cancels_the_pause() {
    let mut tracker = ClickTracker::default();
    let ClickAction::PauseAfterDelay(token) = tracker.released(1) else {
      panic!("expected a delayed pause");
    };
    assert_eq!(tracker.released(2), ClickAction::ToggleFullscreen);
    assert!(!tracker.fire(token));
  }

  #[test]
  fn a_later_click_replaces_an_earlier_one() {
    let mut tracker = ClickTracker::default();
    let ClickAction::PauseAfterDelay(first) = tracker.released(1) else {
      panic!("expected a delayed pause");
    };
    let ClickAction::PauseAfterDelay(second) = tracker.released(1) else {
      panic!("expected a delayed pause");
    };
    assert!(!tracker.fire(first));
    assert!(tracker.fire(second));
  }

  #[test]
  fn more_clicks_do_nothing() {
    assert_eq!(ClickTracker::default().released(3), ClickAction::Nothing);
  }

  #[test]
  fn drag_needs_the_threshold() {
    assert!(!is_window_drag(3.0, 3.0));
    assert!(is_window_drag(8.0, 0.0));
    assert!(is_window_drag(-6.0, 6.0));
  }
}
