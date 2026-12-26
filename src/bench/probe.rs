//! Hooks between the player and the benchmark. Everything is a no-op until `arm` is called.
//!
//! One measurement ends with the first render callback that completes after the `PlaybackRestart` event of
//! the armed seek; the restart handler forces that render so a frame already drawn earlier cannot hide it.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gtk::glib;
use gtk::prelude::*;
use libmpv2::Mpv;

pub struct Rendered {
  pub at: Instant,
  /// `time-pos` read right after the render finished.
  pub position: Option<f64>,
}

enum State {
  Idle,
  Armed(async_channel::Sender<Rendered>),
  Restarted(async_channel::Sender<Rendered>),
}

struct Probe {
  state: State,
  area: Option<glib::WeakRef<gtk::GLArea>>,
  mpv: Option<std::rc::Weak<Mpv>>,
}

thread_local! {
  static PROBE: RefCell<Probe> = const {
    RefCell::new(Probe { state: State::Idle, area: None, mpv: None })
  };
}

pub fn attach(area: &gtk::GLArea, mpv: &Rc<Mpv>) {
  PROBE.with_borrow_mut(|probe| {
    probe.area = Some(area.downgrade());
    probe.mpv = Some(Rc::downgrade(mpv));
  });
}

/// Call right before issuing the seek.
pub fn arm() -> async_channel::Receiver<Rendered> {
  let (sender, receiver) = async_channel::bounded(1);
  PROBE.with_borrow_mut(|probe| probe.state = State::Armed(sender));
  receiver
}

pub fn disarm() {
  PROBE.with_borrow_mut(|probe| probe.state = State::Idle);
}

pub fn on_restart() {
  let area = PROBE.with_borrow_mut(|probe| {
    let State::Armed(sender) = std::mem::replace(&mut probe.state, State::Idle) else {
      return None;
    };
    probe.state = State::Restarted(sender);
    probe.area.as_ref().and_then(glib::WeakRef::upgrade)
  });
  if let Some(area) = area {
    area.queue_render();
  }
}

/// Call at the end of the render handler, after `render()` returned.
pub fn on_render_done() {
  let at = Instant::now();
  let sender =
    PROBE.with_borrow_mut(
      |probe| match std::mem::replace(&mut probe.state, State::Idle) {
        State::Restarted(sender) => Some(sender),
        other => {
          probe.state = other;
          None
        }
      },
    );
  if let Some(sender) = sender {
    let position = time_pos();
    let _ = sender.try_send(Rendered { at, position });
  }
}

fn time_pos() -> Option<f64> {
  let mpv = PROBE.with_borrow(|probe| probe.mpv.as_ref().and_then(std::rc::Weak::upgrade))?;
  mpv.get_property::<f64>("time-pos").ok()
}
