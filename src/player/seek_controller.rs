//! Connects the pure `SeekCoalescer` to mpv. No GTK types, so it runs headless in tests; time is passed in.
//!
//! A seek is `Sent` when the async command went out, `Acked` once mpv confirmed it with a `CommandReply`, and
//! done when `PlaybackRestart` arrives while it is acked. Replies and restarts that do not belong to the current
//! seek (older sequence numbers, restarts before the ack, events of a previous file) are ignored.

use std::rc::Weak;
use std::time::{Duration, Instant};

use libmpv2::events::{Event, PropertyData};
use libmpv2::{Format, Mpv};

use super::error::{PlayerError, Result};
use super::ffi;
use super::seek::{SeekCoalescer, SeekCommand, SeekTarget};

/// Last resort for a seek that never completes: after this long it is treated as finished.
pub const STALL_TIMEOUT: Duration = Duration::from_secs(2);

const TIME_POS: &str = "time-pos";
const DURATION: &str = "duration";
const TIME_POS_ID: u64 = 1;
const DURATION_ID: u64 = 2;
/// Sequence numbers of seek commands start here, apart from the observation ids.
const FIRST_SEQ: u64 = 1000;

pub trait SeekSink {
  /// Queues the seek; `seq` comes back as the id of the `CommandReply` event.
  fn send(&self, seq: u64, command: SeekCommand) -> Result<()>;
}

/// Sends seeks as async mpv commands. Holds the handle weakly so it never keeps mpv alive.
pub struct MpvSink {
  mpv: Weak<Mpv>,
}

impl MpvSink {
  pub fn new(mpv: Weak<Mpv>) -> Self {
    Self { mpv }
  }
}

impl SeekSink for MpvSink {
  fn send(&self, seq: u64, command: SeekCommand) -> Result<()> {
    let Some(mpv) = self.mpv.upgrade() else {
      return Err(PlayerError::Mpv(libmpv2::Error::Raw(
        libmpv2::mpv_error::Uninitialized,
      )));
    };
    let mode = if command.exact {
      "absolute+exact"
    } else {
      "absolute"
    };
    let seconds = command.seconds.to_string();
    ffi::command_async(&mpv, seq, "seek", &[&seconds, mode])
  }
}

/// Starts the observation the controller needs; call once after creating the handle.
pub fn observe(mpv: &Mpv) -> Result<()> {
  mpv.observe_property(TIME_POS, Format::Double, TIME_POS_ID)?;
  mpv.observe_property(DURATION, Format::Double, DURATION_ID)?;
  Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
  Idle,
  Sent(u64),
  Acked(u64),
}

pub struct SeekController<S: SeekSink> {
  coalescer: SeekCoalescer,
  sink: S,
  phase: Phase,
  next_seq: u64,
  target: Option<f64>,
  started: Option<Instant>,
  /// Between `reset` and the file being loaded: seeks are only held, stale positions are ignored.
  loading: bool,
  stall_timeout: Duration,
  stalls: usize,
}

impl<S: SeekSink> SeekController<S> {
  pub fn new(sink: S) -> Self {
    Self {
      coalescer: SeekCoalescer::new(),
      sink,
      phase: Phase::Idle,
      next_seq: FIRST_SEQ,
      target: None,
      started: None,
      loading: false,
      stall_timeout: STALL_TIMEOUT,
      stalls: 0,
    }
  }

  /// How long a seek may be in flight before it is treated as finished (default `STALL_TIMEOUT`).
  #[cfg(test)]
  pub fn with_stall_timeout(mut self, timeout: Duration) -> Self {
    self.stall_timeout = timeout;
    self
  }

  pub fn stall_timeout(&self) -> Duration {
    self.stall_timeout
  }

  /// How many seeks were ended by the stall guard instead of by mpv.
  #[cfg(test)]
  pub fn stalls(&self) -> usize {
    self.stalls
  }

  /// All request methods return whether a command went out (the caller then arms the stall timer).
  pub fn seek_absolute(&mut self, seconds: f64, now: Instant) -> Result<bool> {
    self.request(SeekTarget::Absolute(seconds), now)
  }

  pub fn seek_relative(&mut self, delta: f64, now: Instant) -> Result<bool> {
    self.request(SeekTarget::Relative(delta), now)
  }

  /// Finishes a seek that has been in flight for the stall timeout without completing.
  pub fn check_stall(&mut self, now: Instant) -> Result<bool> {
    match self.started {
      Some(started) if now.duration_since(started) >= self.stall_timeout => {
        self.stalls += 1;
        self.finish(true, now)
      }
      _ => Ok(false),
    }
  }

  /// A new file is about to load: forget target, position, duration and any seek in flight.
  /// Seeks requested until the file is loaded are held and sent then (resume position).
  pub fn reset(&mut self) {
    self.coalescer = SeekCoalescer::new();
    self.phase = Phase::Idle;
    self.target = None;
    self.started = None;
    self.loading = true;
  }

  /// Whether a seek is running, held or still waiting for the file to load.
  #[cfg(test)]
  pub fn busy(&self) -> bool {
    self.loading || self.coalescer.effective_target().is_some()
  }

  /// Feeds one result of `wait_event`; production and tests use the same path.
  /// Known limitation: events are polled raw (`wait_event`), so a failed reply carries no id and is attributed to
  /// the seek in flight, see `on_event_error`.
  pub fn handle_polled(&mut self, polled: &libmpv2::Result<Event>, now: Instant) -> Result<bool> {
    match polled {
      Ok(event) => self.handle_event(event, now),
      Err(_) => self.on_event_error(now),
    }
  }

  fn handle_event(&mut self, event: &Event, now: Instant) -> Result<bool> {
    match event {
      Event::FileLoaded => self.on_file_loaded(now),
      Event::CommandReply(seq) => {
        self.on_reply(*seq);
        Ok(false)
      }
      Event::PlaybackRestart => self.on_restart(now),
      Event::PropertyChange { name, change, .. } => {
        self.on_property(name, change);
        Ok(false)
      }
      _ => Ok(false),
    }
  }

  /// libmpv2 reports a failed reply (or end-of-file error) without its id: while a seek is unconfirmed the failure
  /// is taken to be that seek's, while a file is loading it aborts the load.
  fn on_event_error(&mut self, now: Instant) -> Result<bool> {
    if matches!(self.phase, Phase::Sent(_)) {
      return self.finish(false, now);
    }
    if self.loading {
      self.loading = false;
      self.coalescer.cancel();
    }
    Ok(false)
  }

  /// Known limitation: a `FileLoaded` left over from a file that was replaced right away (two quick loads) can
  /// release held seeks early; the stall guard and the next `PlaybackRestart` correct the state.
  fn on_file_loaded(&mut self, now: Instant) -> Result<bool> {
    if !self.loading {
      return Ok(false);
    }
    self.loading = false;
    let held = self.coalescer.on_restart();
    self.dispatch(held, now)
  }

  fn on_reply(&mut self, seq: u64) {
    if self.phase == Phase::Sent(seq) {
      self.phase = Phase::Acked(seq);
    }
  }

  fn on_restart(&mut self, now: Instant) -> Result<bool> {
    match self.phase {
      Phase::Acked(_) => self.finish(true, now),
      _ => Ok(false),
    }
  }

  fn on_property(&mut self, name: &str, change: &PropertyData) {
    let value = match change {
      PropertyData::Double(value) => Some(*value),
      _ => None,
    };
    match (name, value) {
      (TIME_POS, Some(seconds)) if !self.loading => self.coalescer.on_position(seconds),
      (DURATION, value) => self.coalescer.set_duration(value),
      _ => {}
    }
  }

  fn request(&mut self, target: SeekTarget, now: Instant) -> Result<bool> {
    if self.loading {
      self.coalescer.hold(target);
      return Ok(false);
    }
    let command = self.coalescer.request(target);
    self.dispatch(command, now)
  }

  /// Ends the current seek; `reached` says it landed on its target, which then becomes the position that
  /// relative requests build on. A pending target goes out next.
  fn finish(&mut self, reached: bool, now: Instant) -> Result<bool> {
    if let Some(target) = self.target.take().filter(|_| reached) {
      self.coalescer.on_position(target);
    }
    self.phase = Phase::Idle;
    self.started = None;
    let next = self.coalescer.on_restart();
    self.dispatch(next, now)
  }

  fn dispatch(&mut self, command: Option<SeekCommand>, now: Instant) -> Result<bool> {
    let Some(command) = command else {
      return Ok(false);
    };
    debug_assert_eq!(
      self.phase,
      Phase::Idle,
      "never more than one seek outstanding"
    );
    let seq = self.next_seq;
    self.next_seq += 1;
    if let Err(error) = self.sink.send(seq, command) {
      self.coalescer.cancel();
      self.coalescer.on_restart();
      return Err(error);
    }
    self.phase = Phase::Sent(seq);
    self.target = Some(command.seconds);
    self.started = Some(now);
    Ok(true)
  }
}

#[cfg(test)]
mod tests {
  use std::cell::RefCell;
  use std::rc::Rc;

  use super::*;

  #[derive(Clone, Default)]
  struct FakeSink {
    sent: Rc<RefCell<Vec<(u64, SeekCommand)>>>,
  }

  impl FakeSink {
    fn count(&self) -> usize {
      self.sent.borrow().len()
    }

    fn last_seq(&self) -> u64 {
      self.sent.borrow().last().expect("a command was sent").0
    }

    fn last_seconds(&self) -> f64 {
      self
        .sent
        .borrow()
        .last()
        .expect("a command was sent")
        .1
        .seconds
    }
  }

  impl SeekSink for FakeSink {
    fn send(&self, seq: u64, command: SeekCommand) -> Result<()> {
      self.sent.borrow_mut().push((seq, command));
      Ok(())
    }
  }

  fn at(millis: u64, base: Instant) -> Instant {
    base + Duration::from_millis(millis)
  }

  fn feed(controller: &mut SeekController<FakeSink>, event: Event, base: Instant) -> bool {
    controller.handle_polled(&Ok(event), base).unwrap()
  }

  fn loaded() -> (SeekController<FakeSink>, FakeSink, Instant) {
    let sink = FakeSink::default();
    let mut controller = SeekController::new(sink.clone());
    let base = Instant::now();
    controller.reset();
    feed(&mut controller, Event::FileLoaded, base);
    (controller, sink, base)
  }

  fn change(name: &str, value: f64) -> Event<'_> {
    Event::PropertyChange {
      name,
      change: PropertyData::Double(value),
      reply_userdata: 0,
    }
  }

  fn complete(controller: &mut SeekController<FakeSink>, sink: &FakeSink, base: Instant) -> bool {
    feed(controller, Event::CommandReply(sink.last_seq()), base);
    feed(controller, Event::PlaybackRestart, base)
  }

  #[test]
  fn stall_guard_finishes_a_seek_without_restart() {
    let (mut controller, sink, base) = loaded();
    assert!(controller.seek_absolute(5.0, base).unwrap());
    assert!(!controller.seek_absolute(9.0, at(100, base)).unwrap());
    assert!(!controller.check_stall(at(1999, base)).unwrap());
    assert!(controller.busy());
    assert!(controller.check_stall(at(2000, base)).unwrap());
    assert_eq!(sink.count(), 2);
    assert_eq!(sink.last_seconds(), 9.0);
  }

  #[test]
  fn an_error_while_loading_drops_the_held_seek() {
    let sink = FakeSink::default();
    let mut controller = SeekController::new(sink.clone());
    let base = Instant::now();
    controller.reset();
    assert!(!controller.seek_absolute(30.0, base).unwrap());
    assert!(controller.busy());
    let polled = Err(libmpv2::Error::Raw(libmpv2::mpv_error::LoadingFailed));
    assert!(!controller.handle_polled(&polled, base).unwrap());
    assert!(!controller.busy());
    feed(&mut controller, Event::FileLoaded, base);
    assert_eq!(sink.count(), 0);
  }

  #[test]
  fn an_error_after_the_ack_is_ignored() {
    let (mut controller, sink, base) = loaded();
    assert!(controller.seek_absolute(5.0, base).unwrap());
    feed(&mut controller, Event::CommandReply(sink.last_seq()), base);
    let polled = Err(libmpv2::Error::Raw(libmpv2::mpv_error::Generic));
    assert!(!controller.handle_polled(&polled, base).unwrap());
    assert!(controller.busy());
    assert!(!controller.seek_absolute(9.0, at(10, base)).unwrap());
    assert_eq!(sink.count(), 1);
    assert!(feed(&mut controller, Event::PlaybackRestart, base));
    assert_eq!(sink.last_seconds(), 9.0);
  }

  #[test]
  fn stall_guard_is_idle_without_a_seek() {
    let (mut controller, sink, base) = loaded();
    assert!(!controller.check_stall(at(10_000, base)).unwrap());
    assert!(controller.seek_absolute(1.0, base).unwrap());
    complete(&mut controller, &sink, at(10, base));
    assert!(!controller.check_stall(at(10_000, base)).unwrap());
    assert!(!controller.busy());
  }

  #[test]
  fn a_restart_before_the_ack_is_ignored() {
    let (mut controller, sink, base) = loaded();
    controller.seek_absolute(5.0, base).unwrap();
    controller.seek_absolute(9.0, base).unwrap();
    assert!(!feed(&mut controller, Event::PlaybackRestart, base));
    assert_eq!(sink.count(), 1);
    assert!(complete(&mut controller, &sink, base));
    assert_eq!(sink.last_seconds(), 9.0);
  }

  #[test]
  fn a_stale_ack_after_reset_is_ignored() {
    let (mut controller, sink, base) = loaded();
    controller.seek_absolute(5.0, base).unwrap();
    let stale = sink.last_seq();
    controller.reset();
    feed(&mut controller, Event::FileLoaded, base);
    controller.seek_absolute(6.0, base).unwrap();
    feed(&mut controller, Event::CommandReply(stale), base);
    controller.seek_absolute(8.0, base).unwrap();
    assert!(!feed(&mut controller, Event::PlaybackRestart, base));
    assert_eq!(sink.count(), 2);
    assert!(complete(&mut controller, &sink, base));
    assert_eq!(sink.last_seconds(), 8.0);
  }

  #[test]
  fn a_failed_command_finishes_the_seek_and_sends_the_pending_one() {
    let (mut controller, sink, base) = loaded();
    controller.seek_absolute(5.0, base).unwrap();
    controller.seek_absolute(9.0, base).unwrap();
    let failed = controller
      .handle_polled(&Err(libmpv2::Error::Raw(-12)), base)
      .unwrap();
    assert!(failed);
    assert_eq!(sink.last_seconds(), 9.0);
  }

  #[test]
  fn seeks_while_loading_are_held_until_the_file_is_loaded() {
    let sink = FakeSink::default();
    let mut controller = SeekController::new(sink.clone());
    let base = Instant::now();
    controller.reset();
    assert!(!controller.seek_absolute(30.0, base).unwrap());
    assert!(!controller.seek_relative(5.0, base).unwrap());
    assert!(controller.busy());
    assert_eq!(sink.count(), 0);
    assert!(feed(&mut controller, Event::FileLoaded, base));
    assert_eq!(sink.last_seconds(), 35.0);
  }

  #[test]
  fn time_pos_of_the_old_file_is_ignored_while_loading() {
    let (mut controller, sink, base) = loaded();
    feed(&mut controller, change("duration", 100.0), base);
    controller.reset();
    feed(&mut controller, change("time-pos", 50.0), base);
    feed(&mut controller, Event::FileLoaded, base);
    controller.seek_relative(1.0, base).unwrap();
    assert_eq!(sink.last_seconds(), 1.0);
  }

  #[test]
  fn relative_after_a_finished_seek_builds_on_its_target() {
    let (mut controller, sink, base) = loaded();
    feed(&mut controller, change("duration", 100.0), base);
    controller.seek_absolute(40.0, base).unwrap();
    complete(&mut controller, &sink, base);
    controller.seek_relative(2.0, base).unwrap();
    assert_eq!(sink.last_seconds(), 42.0);
  }

  #[test]
  fn reset_forgets_pending_and_in_flight() {
    let (mut controller, sink, base) = loaded();
    controller.seek_absolute(5.0, base).unwrap();
    controller.seek_absolute(9.0, base).unwrap();
    controller.reset();
    feed(&mut controller, Event::FileLoaded, base);
    assert!(!controller.busy());
    assert!(!feed(&mut controller, Event::PlaybackRestart, base));
    assert_eq!(sink.count(), 1);
  }
}
