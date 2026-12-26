#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SeekTarget {
  Absolute(f64),
  Relative(f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeekCommand {
  pub seconds: f64,
  pub exact: bool,
}

#[derive(Debug, Default)]
pub struct SeekCoalescer {
  duration: Option<f64>,
  position: f64,
  in_flight: Option<f64>,
  pending: Option<f64>,
}

impl SeekCoalescer {
  pub fn new() -> Self {
    Self::default()
  }

  pub fn set_duration(&mut self, duration: Option<f64>) {
    self.duration = duration.filter(|d| d.is_finite() && *d >= 0.0);
    self.pending = self.pending.map(|t| self.clamp(t));
  }

  pub fn on_position(&mut self, seconds: f64) {
    if seconds.is_finite() {
      self.position = seconds;
    }
  }

  pub fn request(&mut self, target: SeekTarget) -> Option<SeekCommand> {
    let seconds = self.resolve(target)?;
    if self.in_flight.is_some() {
      self.pending = Some(seconds);
      return None;
    }
    Some(self.start(seconds))
  }

  pub fn on_restart(&mut self) -> Option<SeekCommand> {
    self.in_flight = None;
    let seconds = self.pending.take()?;
    Some(self.start(seconds))
  }

  /// Resolves `target` and keeps it as the pending target without starting a seek (no file is playing yet).
  pub fn hold(&mut self, target: SeekTarget) {
    if let Some(seconds) = self.resolve(target) {
      self.pending = Some(seconds);
    }
  }

  /// Drops the pending target; a seek already in flight still has to finish (`on_restart`).
  pub fn cancel(&mut self) {
    self.pending = None;
  }

  #[cfg_attr(
    not(test),
    expect(dead_code, reason = "only the controller tests read it")
  )]
  pub fn in_flight(&self) -> bool {
    self.in_flight.is_some()
  }

  pub fn effective_target(&self) -> Option<f64> {
    self.pending.or(self.in_flight)
  }

  fn start(&mut self, seconds: f64) -> SeekCommand {
    self.in_flight = Some(seconds);
    SeekCommand {
      seconds,
      exact: true,
    }
  }

  fn resolve(&self, target: SeekTarget) -> Option<f64> {
    let seconds = match target {
      SeekTarget::Absolute(s) => s,
      SeekTarget::Relative(delta) => self.effective_target().unwrap_or(self.position) + delta,
    };
    seconds.is_finite().then(|| self.clamp(seconds))
  }

  fn clamp(&self, seconds: f64) -> f64 {
    seconds.clamp(0.0, self.duration.unwrap_or(f64::INFINITY))
  }
}

#[cfg(test)]
mod tests {
  use super::SeekTarget::{Absolute, Relative};
  use super::*;

  fn cmd(seconds: f64) -> Option<SeekCommand> {
    Some(SeekCommand {
      seconds,
      exact: true,
    })
  }

  #[test]
  fn single_seek_goes_out_at_once() {
    let mut c = SeekCoalescer::new();
    assert_eq!(c.request(Absolute(30.0)), cmd(30.0));
    assert!(c.in_flight());
    assert_eq!(c.effective_target(), Some(30.0));
  }

  #[test]
  fn second_request_while_in_flight_is_held() {
    let mut c = SeekCoalescer::new();
    c.request(Absolute(30.0));
    assert_eq!(c.request(Absolute(40.0)), None);
    assert_eq!(c.effective_target(), Some(40.0));
    assert_eq!(c.on_restart(), cmd(40.0));
    assert!(c.in_flight());
  }

  #[test]
  fn ten_relative_requests_collapse_into_one_command() {
    let mut c = SeekCoalescer::new();
    c.on_position(100.0);
    assert_eq!(c.request(Relative(5.0)), cmd(105.0));
    for _ in 0..9 {
      assert_eq!(c.request(Relative(5.0)), None);
    }
    assert_eq!(c.on_restart(), cmd(150.0));
    assert_eq!(c.on_restart(), None);
  }

  #[test]
  fn absolute_replaces_pending_relative() {
    let mut c = SeekCoalescer::new();
    c.on_position(10.0);
    c.request(Relative(5.0));
    c.request(Relative(5.0));
    c.request(Absolute(60.0));
    assert_eq!(c.on_restart(), cmd(60.0));
  }

  #[test]
  fn relative_applies_on_top_of_pending_absolute() {
    let mut c = SeekCoalescer::new();
    c.request(Absolute(10.0));
    c.request(Absolute(60.0));
    c.request(Relative(-5.0));
    assert_eq!(c.on_restart(), cmd(55.0));
  }

  #[test]
  fn relative_applies_on_top_of_in_flight_target() {
    let mut c = SeekCoalescer::new();
    c.on_position(0.0);
    c.request(Absolute(100.0));
    c.request(Relative(30.0));
    assert_eq!(c.on_restart(), cmd(130.0));
  }

  #[test]
  fn clamps_at_zero() {
    let mut c = SeekCoalescer::new();
    c.on_position(3.0);
    assert_eq!(c.request(Relative(-60.0)), cmd(0.0));
    assert_eq!(c.request(Absolute(-5.0)), None);
    assert_eq!(c.effective_target(), Some(0.0));
  }

  #[test]
  fn clamps_at_duration() {
    let mut c = SeekCoalescer::new();
    c.set_duration(Some(120.0));
    c.on_position(100.0);
    assert_eq!(c.request(Relative(60.0)), cmd(120.0));
    c.request(Relative(60.0));
    c.request(Relative(-5.0));
    assert_eq!(c.on_restart(), cmd(115.0));
  }

  #[test]
  fn unknown_duration_has_no_upper_clamp() {
    let mut c = SeekCoalescer::new();
    assert_eq!(c.request(Absolute(1.0e6)), cmd(1.0e6));
  }

  #[test]
  fn shrinking_duration_clamps_pending_target() {
    let mut c = SeekCoalescer::new();
    c.request(Absolute(10.0));
    c.request(Absolute(500.0));
    c.set_duration(Some(200.0));
    assert_eq!(c.on_restart(), cmd(200.0));
  }

  #[test]
  fn restart_without_pending_clears_in_flight() {
    let mut c = SeekCoalescer::new();
    c.request(Absolute(5.0));
    assert_eq!(c.on_restart(), None);
    assert!(!c.in_flight());
    assert_eq!(c.effective_target(), None);
  }

  #[test]
  fn cancel_clears_pending_but_not_in_flight() {
    let mut c = SeekCoalescer::new();
    c.request(Absolute(5.0));
    c.request(Absolute(9.0));
    c.cancel();
    assert!(c.in_flight());
    assert_eq!(c.effective_target(), Some(5.0));
    assert_eq!(c.on_restart(), None);
  }

  #[test]
  fn relative_while_idle_resolves_from_last_position() {
    let mut c = SeekCoalescer::new();
    c.on_position(42.0);
    c.on_position(50.0);
    assert_eq!(c.request(Relative(-5.0)), cmd(45.0));
  }

  #[test]
  fn negative_accumulation() {
    let mut c = SeekCoalescer::new();
    c.on_position(100.0);
    c.request(Relative(-5.0));
    for _ in 0..4 {
      c.request(Relative(-5.0));
    }
    assert_eq!(c.on_restart(), cmd(75.0));
  }

  #[test]
  fn non_finite_input_is_ignored() {
    let mut c = SeekCoalescer::new();
    c.on_position(f64::NAN);
    c.on_position(f64::INFINITY);
    assert_eq!(c.request(Absolute(f64::NAN)), None);
    assert_eq!(c.request(Relative(f64::INFINITY)), None);
    assert!(!c.in_flight());
    assert_eq!(c.request(Relative(5.0)), cmd(5.0));
    c.request(Absolute(f64::NEG_INFINITY));
    assert_eq!(c.effective_target(), Some(5.0));
    c.set_duration(Some(f64::NAN));
    assert_eq!(c.request(Absolute(1.0e9)), None);
    assert_eq!(c.on_restart(), cmd(1.0e9));
  }
}
