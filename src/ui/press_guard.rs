//! Tells a slider whether the user holds it, so the playback poll does not move the thumb under the pointer.
//! The hold lasts a moment after the release, until mpv has caught up with the last seek.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use gtk::{gdk, glib};

const RELEASE_HOLD: Duration = Duration::from_millis(400);

/// A pointer button or a touch sequence (by the address of its `GdkEventSequence`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
  Button(u32),
  Touch(usize),
}

/// What is held and until when the thumb stays on the target after the last release. Time is passed in.
#[derive(Debug, Default)]
pub struct PressState {
  held: HashSet<Source>,
  hold_until: Option<Instant>,
}

impl PressState {
  pub fn press(&mut self, source: Source) {
    self.held.insert(source);
  }

  /// True when this release ended the last hold (nothing is held any more).
  pub fn release(&mut self, source: Source, now: Instant) -> bool {
    self.held.remove(&source) && self.finish(now)
  }

  /// The sequence was cancelled or the grab broke: nothing is held any more. True when something was held.
  pub fn cancel(&mut self, now: Instant) -> bool {
    let was_held = !self.held.is_empty();
    self.held.clear();
    was_held && self.finish(now)
  }

  /// Failsafe for a lost release: a pointer event says no button is down, so buttons that are still marked held are
  /// dropped (touch sequences are kept). True when that ended the last hold.
  // Side buttons (8/9) carry no modifier mask, so if one is the only button held the first motion clears it; harmless,
  // they do not drag the scale.
  pub fn buttons_lost(&mut self, now: Instant) -> bool {
    let before = self.held.len();
    self
      .held
      .retain(|source| matches!(source, Source::Touch(_)));
    self.held.len() != before && self.finish(now)
  }

  fn finish(&mut self, now: Instant) -> bool {
    if !self.held.is_empty() {
      return false;
    }
    self.hold_until = Some(now + RELEASE_HOLD);
    true
  }

  pub fn pressed(&self) -> bool {
    !self.held.is_empty()
  }

  pub fn active(&self, now: Instant) -> bool {
    self.pressed() || self.hold_until.is_some_and(|until| now < until)
  }
}

type ReleaseHook = Rc<dyn Fn()>;

#[derive(Default)]
pub struct PressGuard {
  state: RefCell<PressState>,
  on_release: RefCell<Option<ReleaseHook>>,
}

impl PressGuard {
  /// Watches the widget's button events in the capture phase without claiming anything, so the widget behaves as
  /// before. A gesture would not do: a `GtkRange` claims the press with its own gesture, which denies ours, and a
  /// denied gesture never reports the release.
  pub fn attach(self: &Rc<Self>, widget: &impl IsA<gtk::Widget>) {
    let watcher = gtk::EventControllerLegacy::new();
    watcher.set_propagation_phase(gtk::PropagationPhase::Capture);
    let guard = self.clone();
    watcher.connect_event(move |_, event| {
      guard.handle(event);
      glib::Propagation::Proceed
    });
    widget.add_controller(watcher);
  }

  /// Runs after the last button or touch is let go (also when the release was lost and noticed later).
  pub fn set_on_release(&self, hook: impl Fn() + 'static) {
    *self.on_release.borrow_mut() = Some(Rc::new(hook));
  }

  fn handle(&self, event: &gdk::Event) {
    let now = Instant::now();
    let released = match event.event_type() {
      gdk::EventType::ButtonPress | gdk::EventType::TouchBegin => {
        if let Some(source) = source_of(event) {
          self.state.borrow_mut().press(source);
        }
        false
      }
      gdk::EventType::ButtonRelease | gdk::EventType::TouchEnd => {
        source_of(event).is_some_and(|source| self.state.borrow_mut().release(source, now))
      }
      gdk::EventType::TouchCancel | gdk::EventType::GrabBroken => {
        self.state.borrow_mut().cancel(now)
      }
      gdk::EventType::MotionNotify if !any_button(event.modifier_state()) => {
        self.state.borrow_mut().buttons_lost(now)
      }
      _ => false,
    };
    if released {
      let hook = self.on_release.borrow().clone();
      if let Some(hook) = hook {
        hook();
      }
    }
  }

  pub fn pressed(&self) -> bool {
    self.state.borrow().pressed()
  }

  pub fn active(&self) -> bool {
    self.state.borrow().active(Instant::now())
  }
}

fn any_button(state: gdk::ModifierType) -> bool {
  state.intersects(
    gdk::ModifierType::BUTTON1_MASK
      | gdk::ModifierType::BUTTON2_MASK
      | gdk::ModifierType::BUTTON3_MASK,
  )
}

fn source_of(event: &gdk::Event) -> Option<Source> {
  if let Some(button) = event.downcast_ref::<gdk::ButtonEvent>() {
    return Some(Source::Button(button.button()));
  }
  let sequence = event.event_sequence();
  let pointer: *mut gdk::ffi::GdkEventSequence = sequence.to_glib_none().0;
  (!pointer.is_null()).then_some(Source::Touch(pointer as usize))
}

#[cfg(test)]
mod tests {
  use super::*;

  const A: Source = Source::Button(1);
  const B: Source = Source::Button(3);

  fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
  }

  #[test]
  fn press_and_release() {
    let start = Instant::now();
    let mut state = PressState::default();
    assert!(!state.active(start));
    state.press(A);
    assert!(state.pressed() && state.active(after(start, 60_000)));
    assert!(state.release(A, start));
    assert!(!state.pressed());
  }

  #[test]
  fn release_sets_a_hold_that_expires() {
    let start = Instant::now();
    let mut state = PressState::default();
    state.press(A);
    state.release(A, start);
    assert!(state.active(after(start, 399)));
    assert!(!state.active(after(start, 400)));
  }

  #[test]
  fn two_buttons_release_only_at_the_last() {
    let start = Instant::now();
    let mut state = PressState::default();
    state.press(A);
    state.press(B);
    assert!(!state.release(A, start));
    assert!(state.pressed());
    assert!(state.release(B, start));
    assert!(!state.pressed());
  }

  #[test]
  fn two_touch_sequences_release_only_at_the_last() {
    let start = Instant::now();
    let mut state = PressState::default();
    state.press(Source::Touch(1));
    state.press(Source::Touch(2));
    assert!(!state.release(Source::Touch(1), start));
    assert!(state.release(Source::Touch(2), start));
  }

  #[test]
  fn a_release_without_a_press_is_ignored() {
    let start = Instant::now();
    let mut state = PressState::default();
    assert!(!state.release(A, start));
    assert!(!state.active(start), "no hold from a stray release");
  }

  #[test]
  fn cancel_clears_everything() {
    let start = Instant::now();
    let mut state = PressState::default();
    state.press(A);
    state.press(Source::Touch(7));
    assert!(state.cancel(start));
    assert!(!state.pressed());
    assert!(state.active(after(start, 100)));
    assert!(!state.cancel(start), "nothing left to cancel");
  }

  #[test]
  fn failsafe_drops_lost_buttons_but_keeps_touches() {
    let start = Instant::now();
    let mut state = PressState::default();
    state.press(A);
    state.press(Source::Touch(7));
    assert!(!state.buttons_lost(start), "a touch is still held");
    assert!(state.pressed());
    assert!(state.release(Source::Touch(7), start));
    state.press(B);
    assert!(state.buttons_lost(start));
    assert!(!state.pressed());
    assert!(!state.buttons_lost(start));
  }
}
