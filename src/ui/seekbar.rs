//! The seek bar: a `GtkScale` over the duration. Clicking and dragging seek through the engine's coalescer,
//! so the latest target wins and the GTK thread never waits; the wheel seeks by the small step.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Instant;

use gtk::glib;
use gtk::prelude::*;

use super::press_guard::PressGuard;
use super::preview::Preview;
use super::seek_math::{self, ThumbHold};
use crate::keymap::{self, SeekStep};
use crate::player::engine::Engine;

pub struct SeekBar {
  scale: gtk::Scale,
  guard: Rc<PressGuard>,
  hold: Rc<RefCell<ThumbHold>>,
}

impl SeekBar {
  pub fn new(engine: &Rc<Engine>, preview: &Rc<Preview>) -> Self {
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 1.0);
    scale.set_hexpand(true);
    scale.set_draw_value(false);
    scale.set_focus_on_click(false);
    let guard = Rc::new(PressGuard::default());
    guard.attach(&scale);
    let hold = Rc::new(RefCell::new(ThumbHold::default()));
    connect_user_seek(&scale, Rc::downgrade(engine), &hold);
    connect_wheel(&scale, Rc::downgrade(engine), &hold);
    connect_preview(&scale, preview, &guard);
    Self { scale, guard, hold }
  }

  pub fn widget(&self) -> &gtk::Scale {
    &self.scale
  }

  pub fn held(&self) -> bool {
    self.guard.pressed()
  }

  /// Follows playback. The range always follows the duration; the thumb does not while the user holds the bar, and
  /// after a seek it stays on the target until playback has arrived there (or 2 s have passed).
  pub fn update(&self, position: f64, duration: Option<f64>) {
    let upper = seek_math::scale_upper(duration);
    if (self.scale.adjustment().upper() - upper).abs() > f64::EPSILON {
      self.scale.set_range(0.0, upper);
    }
    let holds = self.hold.borrow_mut().holds(position, Instant::now());
    if !self.guard.pressed() && !holds {
      self.scale.set_value(position);
    }
  }
}

/// The preview card follows the pointer over the bar, also while the bar is dragged (the drag keeps the pointer
/// events coming). The card goes when the pointer leaves, or, if it left during a drag, when the button is let go.
fn connect_preview(scale: &gtk::Scale, preview: &Rc<Preview>, guard: &Rc<PressGuard>) {
  let motion = gtk::EventControllerMotion::new();
  let on_enter = preview.clone();
  motion.connect_enter(move |controller, x, _| hover(&on_enter, controller, x));
  let on_motion = preview.clone();
  motion.connect_motion(move |controller, x, _| hover(&on_motion, controller, x));
  let (on_leave, held) = (preview.clone(), guard.clone());
  motion.connect_leave(move |_| {
    if !held.pressed() {
      on_leave.leave();
    }
  });
  let (on_release, motion_ref) = (preview.clone(), motion.clone());
  guard.set_on_release(move || {
    if !motion_ref.contains_pointer() {
      on_release.leave();
    }
  });
  scale.add_controller(motion);
}

fn hover(preview: &Preview, controller: &gtk::EventControllerMotion, x: f64) {
  if let Some(scale) = controller.widget().and_downcast::<gtk::Scale>() {
    preview.hover(&scale, x);
  }
}

/// `change-value` is only emitted for user input (click, drag), never for `set_value`.
fn connect_user_seek(scale: &gtk::Scale, engine: Weak<Engine>, hold: &Rc<RefCell<ThumbHold>>) {
  let hold = hold.clone();
  scale.connect_change_value(move |scale, _, value| {
    let upper = scale.adjustment().upper();
    if let Some(engine) = engine.upgrade() {
      let target = seek_math::clamp_target(value, upper);
      hold.borrow_mut().request(target, Instant::now());
      engine.seek_absolute(target);
    }
    glib::Propagation::Proceed
  });
}

fn connect_wheel(scale: &gtk::Scale, engine: Weak<Engine>, hold: &Rc<RefCell<ThumbHold>>) {
  let hold = hold.clone();
  let wheel = gtk::EventControllerScroll::new(
    gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
  );
  wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
  wheel.connect_scroll(move |controller, _, dy| {
    let (Some(engine), Some(widget)) = (engine.upgrade(), controller.widget()) else {
      return glib::Propagation::Stop;
    };
    let Some(scale) = widget.downcast_ref::<gtk::Scale>() else {
      return glib::Propagation::Stop;
    };
    let step = keymap::seek_steps().seconds(SeekStep::Small);
    let delta = seek_math::wheel_seek_delta(dy, step);
    let base = hold.borrow().target().unwrap_or_else(|| scale.value());
    let target = seek_math::clamp_target(base + delta, scale.adjustment().upper());
    hold.borrow_mut().request(target, Instant::now());
    scale.set_value(target);
    engine.seek_relative(delta);
    glib::Propagation::Stop
  });
  scale.add_controller(wheel);
}
