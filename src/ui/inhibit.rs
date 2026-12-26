//! Keeps the screen from locking or blanking while a video plays (AC-9.4). The inhibit goes through
//! `gtk::Application::inhibit`, which uses the session manager or, in a Flatpak, the desktop portal. It is taken when
//! playback runs and released on pause, at the end of the file, when nothing is loaded and when the window goes.
//! Audio-only files inhibit too: a music player that lets the screen lock is fine, but one that is playing is not
//! idle, and the spec asks for the screen to stay on while "playing".

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;

use crate::player::engine::Engine;

const CHECK_INTERVAL: Duration = Duration::from_secs(1);
const REASON: &str = "Playing a video";

/// What to do with the inhibit after looking at the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
  Take,
  Release,
  Keep,
}

/// Playback runs when a file is loaded and not paused (mpv pauses on the last frame, `keep-open`).
fn is_playing(has_file: bool, paused: bool) -> bool {
  has_file && !paused
}

fn step(inhibited: bool, playing: bool) -> Step {
  match (inhibited, playing) {
    (false, true) => Step::Take,
    (true, false) => Step::Release,
    _ => Step::Keep,
  }
}

/// Follows the player once a second for as long as the window and the engine live.
pub fn install(window: &adw::ApplicationWindow, engine: &Rc<Engine>) {
  let window = window.downgrade();
  let engine = Rc::downgrade(engine);
  let cookie = Rc::new(Cell::new(0_u32));
  let closing = cookie.clone();
  window_upgrade_release(&window, closing);
  glib::timeout_add_local(CHECK_INTERVAL, move || {
    let (Some(window), Some(engine)) = (window.upgrade(), engine.upgrade()) else {
      return glib::ControlFlow::Break;
    };
    let playing = is_playing(engine.has_file(), engine.is_paused());
    update(&window, &cookie, playing);
    glib::ControlFlow::Continue
  });
}

/// A closing window gives the inhibit back at once, not at the next check.
fn window_upgrade_release(window: &glib::WeakRef<adw::ApplicationWindow>, cookie: Rc<Cell<u32>>) {
  let Some(strong) = window.upgrade() else {
    return;
  };
  strong.connect_destroy(move |window| {
    if let (Some(app), cookie) = (window.application(), cookie.replace(0)) {
      if cookie != 0 {
        app.uninhibit(cookie);
      }
    }
  });
}

fn update(window: &adw::ApplicationWindow, cookie: &Cell<u32>, playing: bool) {
  let Some(app) = window.application() else {
    return;
  };
  match step(cookie.get() != 0, playing) {
    Step::Take => cookie.set(app.inhibit(
      Some(window),
      gtk::ApplicationInhibitFlags::IDLE,
      Some(REASON),
    )),
    Step::Release => {
      app.uninhibit(cookie.replace(0));
    }
    Step::Keep => {}
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn only_a_loaded_unpaused_file_is_playing() {
    assert!(is_playing(true, false));
    assert!(!is_playing(true, true));
    assert!(!is_playing(false, false));
  }

  #[test]
  fn the_inhibit_follows_playback() {
    assert_eq!(step(false, true), Step::Take);
    assert_eq!(step(true, false), Step::Release);
    assert_eq!(step(true, true), Step::Keep);
    assert_eq!(step(false, false), Step::Keep);
  }
}
