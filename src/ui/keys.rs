//! The keyboard of the player window: turns GTK key events into `keymap` keys, runs the action and shows the
//! result on screen. Window actions (fullscreen) are done here, playback actions by the engine.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;

use super::mouse::Activity;
use super::osd::Osd;
use super::session;
use crate::keymap::{self, Action, Key, Modifiers, RepeatGuard};
use crate::player::engine::Engine;
use crate::player::outcome::Outcome;

/// Adds the key controller to the window once the overlay has one. The message label is added by the caller.
/// `activity` is called on every key press, so the controls show up.
pub fn install(overlay: &gtk::Overlay, engine: &Rc<Engine>, osd: Rc<Osd>, activity: Activity) {
  let engine = Rc::downgrade(engine);
  let attached = Cell::new(false);
  overlay.connect_realize(move |overlay| {
    if attached.replace(true) {
      return;
    }
    if let Some(window) = overlay.root().and_downcast::<gtk::Window>() {
      attach(&window, &engine, &osd, activity.clone());
    }
  });
}

fn attach(window: &gtk::Window, engine: &Weak<Engine>, osd: &Rc<Osd>, activity: Activity) {
  let guard = Rc::new(RefCell::new(RepeatGuard::default()));
  let controller = gtk::EventControllerKey::new();
  // Capture, so the picture's keys work wherever the focus is; `handle` leaves the keys a focused control needs.
  controller.set_propagation_phase(gtk::PropagationPhase::Capture);
  let (engine, osd, pressed) = (engine.clone(), osd.clone(), guard.clone());
  let target = window.downgrade();
  controller.connect_key_pressed(move |_, key, code, state| {
    activity();
    let (Some(engine), Some(window)) = (engine.upgrade(), target.upgrade()) else {
      return glib::Propagation::Proceed;
    };
    let Some((key, modifiers)) = to_keymap(key, state) else {
      return glib::Propagation::Proceed;
    };
    let Some(action) = keymap::lookup(key, modifiers) else {
      return glib::Propagation::Proceed;
    };
    if !claims(&window, key, modifiers, action) {
      return glib::Propagation::Proceed;
    }
    if pressed.borrow_mut().accepts(code, action) && !run_window_action(&window, action) {
      show_outcome(&osd, engine.perform(action, &keymap::seek_steps()));
    }
    glib::Propagation::Stop
  });
  let released = guard.clone();
  controller.connect_key_released(move |_, _, code, _| released.borrow_mut().release(code));
  window.add_controller(controller);
  window.connect_is_active_notify(move |_| guard.borrow_mut().clear());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focused {
  Nothing,
  Button,
  Slider,
  TextField,
  /// Inside a popover, such as the track menu: it navigates with the arrows, Enter, Space and Esc.
  Popup,
}

/// Whether the focused control keeps this key. Only unmodified keys are left to it, so Shift and Ctrl with the
/// arrows still seek. A slider keeps just the arrows (Space and Enter stay with the player), a button just Space and
/// Enter, a text field all of them, an open popover the arrows, Space, Enter and Esc.
fn focus_keeps(focused: Focused, key: Key, modifiers: Modifiers) -> bool {
  if modifiers != Modifiers::NONE {
    return false;
  }
  let arrow = matches!(key, Key::Left | Key::Right | Key::Up | Key::Down);
  let activate = matches!(key, Key::Space | Key::Enter);
  let popup = arrow || activate || key == Key::Escape;
  match focused {
    Focused::Nothing => false,
    Focused::Button => activate,
    Focused::Slider => arrow,
    Focused::TextField => arrow || activate,
    Focused::Popup => popup,
  }
}

/// Whether the player takes this key; Esc only matters in fullscreen.
fn claims(window: &gtk::Window, key: Key, modifiers: Modifiers, action: Action) -> bool {
  if action == Action::LeaveFullscreen && !window.is_fullscreen() {
    return false;
  }
  let focused =
    gtk::prelude::RootExt::focus(window).map_or(Focused::Nothing, |widget| classify(&widget));
  !focus_keeps(focused, key, modifiers)
}

fn classify(widget: &gtk::Widget) -> Focused {
  if widget.ancestor(gtk::Popover::static_type()).is_some() {
    Focused::Popup
  } else if widget.is::<gtk::Button>() || widget.is::<gtk::MenuButton>() {
    Focused::Button
  } else if widget.is::<gtk::Range>() {
    Focused::Slider
  } else if widget.is::<gtk::Editable>() || widget.ancestor(gtk::Editable::static_type()).is_some()
  {
    Focused::TextField
  } else {
    Focused::Nothing
  }
}

fn show_outcome(osd: &Osd, outcome: Option<Outcome>) {
  if let Some(outcome) = outcome {
    osd.show(&outcome.message());
  }
}

/// Fullscreen belongs to the window, not the engine. True when `action` was one of those.
pub fn toggle_fullscreen(window: &gtk::Window) {
  window.set_fullscreened(!window.is_fullscreen());
}

fn run_window_action(window: &gtk::Window, action: Action) -> bool {
  match action {
    Action::ToggleFullscreen => toggle_fullscreen(window),
    Action::LeaveFullscreen => window.set_fullscreened(false),
    Action::PlaylistNext => session::next(),
    Action::PlaylistPrevious => session::previous(),
    _ => return false,
  }
  true
}

/// Only shift, ctrl, alt and super count; caps lock, num lock and mouse buttons do not.
fn to_keymap(key: gdk::Key, state: gdk::ModifierType) -> Option<(Key, Modifiers)> {
  let modifiers = Modifiers {
    shift: state.contains(gdk::ModifierType::SHIFT_MASK),
    ctrl: state.contains(gdk::ModifierType::CONTROL_MASK),
    alt: state.contains(gdk::ModifierType::ALT_MASK),
    logo: state.contains(gdk::ModifierType::SUPER_MASK),
  };
  Some((to_key(key)?, modifiers))
}

fn to_key(key: gdk::Key) -> Option<Key> {
  match key {
    gdk::Key::Left | gdk::Key::KP_Left => Some(Key::Left),
    gdk::Key::Right | gdk::Key::KP_Right => Some(Key::Right),
    gdk::Key::Up | gdk::Key::KP_Up => Some(Key::Up),
    gdk::Key::Down | gdk::Key::KP_Down => Some(Key::Down),
    gdk::Key::space => Some(Key::Space),
    gdk::Key::Return | gdk::Key::KP_Enter => Some(Key::Enter),
    gdk::Key::Escape => Some(Key::Escape),
    other => other.to_unicode().map(lower).map(Key::Char),
  }
}

fn lower(character: char) -> char {
  character.to_lowercase().next().unwrap_or(character)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn arrows_and_letters_convert() {
    assert_eq!(to_key(gdk::Key::Left), Some(Key::Left));
    assert_eq!(to_key(gdk::Key::KP_Enter), Some(Key::Enter));
    assert_eq!(to_key(gdk::Key::C), Some(Key::Char('c')));
    assert_eq!(to_key(gdk::Key::comma), Some(Key::Char(',')));
    assert_eq!(to_key(gdk::Key::period), Some(Key::Char('.')));
    assert_eq!(to_key(gdk::Key::Shift_L), None);
  }

  #[test]
  fn focused_controls_keep_only_their_own_unmodified_keys() {
    let none = Modifiers::NONE;
    assert!(focus_keeps(Focused::Button, Key::Space, none));
    assert!(focus_keeps(Focused::Button, Key::Enter, none));
    assert!(!focus_keeps(Focused::Button, Key::Left, none));
    assert!(focus_keeps(Focused::Slider, Key::Left, none));
    assert!(focus_keeps(Focused::Slider, Key::Down, none));
    assert!(!focus_keeps(Focused::Slider, Key::Space, none));
    assert!(!focus_keeps(Focused::Slider, Key::Enter, none));
    assert!(focus_keeps(Focused::TextField, Key::Space, none));
    assert!(focus_keeps(Focused::TextField, Key::Right, none));
    assert!(!focus_keeps(Focused::Nothing, Key::Space, none));
    assert!(!focus_keeps(Focused::Slider, Key::Char('c'), none));
  }

  #[test]
  fn an_open_popover_keeps_its_navigation_keys() {
    let none = Modifiers::NONE;
    for key in [
      Key::Left,
      Key::Up,
      Key::Down,
      Key::Space,
      Key::Enter,
      Key::Escape,
    ] {
      assert!(focus_keeps(Focused::Popup, key, none), "{key:?}");
    }
    assert!(!focus_keeps(Focused::Popup, Key::Char('m'), none));
    assert!(!focus_keeps(Focused::Popup, Key::Left, Modifiers::SHIFT));
  }

  #[test]
  fn modified_keys_always_go_to_the_player() {
    for focused in [
      Focused::Button,
      Focused::Slider,
      Focused::TextField,
      Focused::Popup,
    ] {
      assert!(!focus_keeps(focused, Key::Left, Modifiers::SHIFT));
      assert!(!focus_keeps(focused, Key::Right, Modifiers::CTRL));
      assert!(!focus_keeps(focused, Key::Space, Modifiers::SHIFT));
    }
  }

  #[test]
  fn lock_keys_are_not_modifiers() {
    let state = gdk::ModifierType::SHIFT_MASK
      | gdk::ModifierType::LOCK_MASK
      | gdk::ModifierType::BUTTON1_MASK;
    let (_, modifiers) = to_keymap(gdk::Key::Left, state).expect("convertible");
    assert_eq!(modifiers, Modifiers::SHIFT);
  }
}
