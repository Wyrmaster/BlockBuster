//! The transport row of the control bar (FR-12): Previous, Back 10 s, Play/Pause, Forward 10 s, Next and Stop. Every
//! button runs the same `Action` as its key (`run`), so keys and buttons cannot drift apart. The `win.*` actions at
//! the end are the phone-width versions of Back, Forward and Stop, which the header menu offers when the bar hides
//! them (`adaptive`).

use std::cell::Cell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::{gio, glib};

use super::adaptive;
use super::session;
use super::shortcut_label::with_shortcut;
use crate::keymap::{self, Action, Direction, SeekStep};
use crate::player::engine::Engine;

const ICON_PLAY: &str = "media-playback-start-symbolic";
const ICON_PAUSE: &str = "media-playback-pause-symbolic";
const ICON_PREVIOUS: &str = "media-skip-backward-symbolic";
const ICON_BACK: &str = "media-seek-backward-symbolic";
const ICON_FORWARD: &str = "media-seek-forward-symbolic";
const ICON_NEXT: &str = "media-skip-forward-symbolic";
const ICON_STOP: &str = "media-playback-stop-symbolic";

const BACK: Action = Action::Seek(Direction::Back, SeekStep::Button);
const FORWARD: Action = Action::Seek(Direction::Forward, SeekStep::Button);

/// The `win.*` actions of the menu entries that stand in for the hidden buttons, with their menu labels.
pub const MENU_ENTRIES: [(&str, &str, Action); 3] = [
  ("transport-back", "Back 10 s", BACK),
  ("transport-forward", "Forward 10 s", FORWARD),
  ("transport-stop", "Stop", Action::Stop),
];

/// Runs a transport action like the key does: playlist and stop go to the session, the rest to the engine.
pub fn run(engine: &Engine, action: Action) {
  match action {
    Action::Stop => session::stop(),
    Action::PlaylistNext => session::next(),
    Action::PlaylistPrevious => session::previous(),
    other => {
      engine.perform(other, &keymap::seek_steps());
    }
  }
}

/// One button of the row that runs a fixed action.
struct Item {
  button: gtk::Button,
  name: &'static str,
  action: Action,
}

impl Item {
  fn new(engine: &Weak<Engine>, icon: &str, name: &'static str, action: Action) -> Self {
    let button = gtk::Button::from_icon_name(icon);
    style(&button, name);
    let engine = engine.clone();
    button.connect_clicked(move |_| {
      if let Some(engine) = engine.upgrade() {
        run(&engine, action);
      }
    });
    Self {
      button,
      name,
      action,
    }
  }

  fn refresh(&self, enabled: bool, retip_now: bool) {
    self.button.set_sensitive(enabled);
    if retip_now {
      retip(&self.button, self.name, self.action);
    }
  }
}

fn style(button: &gtk::Button, name: &str) {
  button.add_css_class("flat");
  button.add_css_class("circular");
  button.set_focus_on_click(false);
  button.update_property(&[gtk::accessible::Property::Label(name)]);
}

/// Sets the tooltip with the current key (the keys can be changed in the preferences at any time).
/// Callers retip only when the keys or the button's meaning changed.
fn retip(button: &gtk::Button, name: &str, action: Action) {
  button.set_tooltip_text(Some(&with_shortcut(name, action)));
}

pub struct Transport {
  root: gtk::Box,
  previous: Item,
  back: Item,
  play: gtk::Button,
  forward: Item,
  next: Item,
  stop: Item,
  /// The `keymap::generation` the tooltips show; the tooltips are set again when it changes.
  keys_generation: Cell<u64>,
  /// The pause state the Play/Pause button shows.
  shown_paused: Cell<Option<bool>>,
}

impl Transport {
  pub fn new(engine: &Rc<Engine>) -> Self {
    let weak = Rc::downgrade(engine);
    let previous = Item::new(&weak, ICON_PREVIOUS, "Previous", Action::PlaylistPrevious);
    let back = Item::new(&weak, ICON_BACK, "Back 10 s", BACK);
    let play = play_button(weak.clone());
    let forward = Item::new(&weak, ICON_FORWARD, "Forward 10 s", FORWARD);
    let next = Item::new(&weak, ICON_NEXT, "Next", Action::PlaylistNext);
    let stop = Item::new(&weak, ICON_STOP, "Stop", Action::Stop);
    for hidden in [&back, &forward, &stop] {
      hidden.button.add_css_class(adaptive::HIDE_NARROW);
    }
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    keep_focus_off_buttons(&root);
    for button in [
      &previous.button,
      &back.button,
      &play,
      &forward.button,
      &next.button,
      &stop.button,
    ] {
      root.append(button);
    }
    let transport = Self {
      root,
      previous,
      back,
      play,
      forward,
      next,
      stop,
      keys_generation: Cell::new(u64::MAX),
      shown_paused: Cell::new(None),
    };
    transport.refresh(engine);
    transport
  }

  pub fn widget(&self) -> &gtk::Box {
    &self.root
  }

  /// Play or pause icon, enabled states and the key names of the tooltips, from the engine and the playlist.
  pub fn refresh(&self, engine: &Engine) {
    let rekey = self.keys_generation.replace(keymap::generation()) != keymap::generation();
    let has_file = engine.has_file();
    // Nothing loaded (not opened yet, or the last item removed) shows Play, which does nothing then, so it is disabled.
    let paused = engine.is_paused() || !has_file;
    self.play.set_sensitive(has_file);
    if self.shown_paused.replace(Some(paused)) != Some(paused) {
      self.show_paused(paused);
    } else if rekey {
      retip(&self.play, play_label(paused), Action::TogglePause);
    }
    let (has_previous, has_next) = session::neighbours();
    self.previous.refresh(has_previous, rekey);
    self.back.refresh(has_file, rekey);
    self.forward.refresh(has_file, rekey);
    self.next.refresh(has_next, rekey);
    // Stop stays enabled: during a load mpv holds no file yet, and a click on a disabled button would fall through
    // to the picture and toggle pause. Without anything to stop it does nothing.
    self.stop.refresh(true, rekey);
    self.update_menu_entries();
  }

  /// Icon, accessible name and tooltip of the Play/Pause button; only called when the state changes.
  fn show_paused(&self, paused: bool) {
    self
      .play
      .set_icon_name(if paused { ICON_PLAY } else { ICON_PAUSE });
    let label = play_label(paused);
    self
      .play
      .update_property(&[gtk::accessible::Property::Label(label)]);
    retip(&self.play, label, Action::TogglePause);
  }

  /// The phone-width menu entries (Back, Forward, Stop) show while a breakpoint hides the buttons.
  fn update_menu_entries(&self) {
    if let Some(window) = self.root.root().and_downcast::<adw::ApplicationWindow>() {
      set_menu_entries_enabled(&window, window.current_breakpoint().is_some());
    }
  }
}

/// A button of the row must not hold the focus unless the keyboard put it there: at the start GTK focuses the first
/// focusable widget (Stop!), and Space would then press it instead of pausing. Focus that comes without keyboard
/// navigation (`focus-visible` is off) is dropped, so the window's own key handling gets Space; Tab still reaches the
/// buttons and keeps the focus there. A pointer press anywhere in the window drops it too (GTK turns `focus-visible`
/// off then without changing the focus widget, so the focus notification alone would miss it).
fn keep_focus_off_buttons(root: &gtk::Box) {
  let connected = Cell::new(false);
  root.connect_realize(move |root| {
    let Some(window) = root.root().and_downcast::<gtk::Window>() else {
      return;
    };
    if connected.replace(true) {
      return;
    }
    let row = root.downgrade();
    let on_focus = row.clone();
    window.connect_focus_widget_notify(move |window| schedule_focus_drop(window, &on_focus));
    let press = gtk::GestureClick::new();
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let on_press = row.clone();
    press.connect_pressed(move |gesture, _, _, _| {
      if let Some(window) = gesture.widget().and_downcast::<gtk::Window>() {
        schedule_focus_drop(&window, &on_press);
      }
    });
    window.add_controller(press);
    // The focus may have been set before this handler existed.
    schedule_focus_drop(&window, &row);
  });
}

/// Drops the focus from an idle callback if, by then, it still sits in the row without the keyboard having put it there.
fn schedule_focus_drop(window: &gtk::Window, row: &glib::WeakRef<gtk::Box>) {
  let (window, row) = (window.clone(), row.clone());
  glib::idle_add_local_once(move || {
    if row
      .upgrade()
      .is_some_and(|row| unwanted_focus(&window, &row))
    {
      GtkWindowExt::set_focus(&window, None::<&gtk::Widget>);
    }
  });
}

/// A button of `row` has the focus although no keyboard navigation put it there.
fn unwanted_focus(window: &gtk::Window, row: &gtk::Box) -> bool {
  let in_row = GtkWindowExt::focus(window).is_some_and(|focus| focus.is_ancestor(row));
  focus_should_drop(in_row, window.gets_focus_visible())
}

/// The focus is in the row and the keyboard did not put it there.
fn focus_should_drop(in_row: bool, keyboard_focus: bool) -> bool {
  in_row && !keyboard_focus
}

fn play_label(paused: bool) -> &'static str {
  if paused {
    "Play"
  } else {
    "Pause"
  }
}

fn play_button(engine: Weak<Engine>) -> gtk::Button {
  let button = gtk::Button::from_icon_name(ICON_PAUSE);
  style(&button, "Pause");
  button.connect_clicked(move |button| {
    let Some(engine) = engine.upgrade() else {
      return;
    };
    match engine.toggle_pause() {
      Ok(paused) => button.set_icon_name(if paused { ICON_PLAY } else { ICON_PAUSE }),
      Err(error) => glib::g_warning!("blockbuster", "cannot change pause: {error}"),
    }
  });
  button
}

/// Adds the `win.*` actions of `MENU_ENTRIES`. They start disabled: the header menu hides disabled entries, and
/// `adaptive` enables them while the bar has no room for the buttons.
pub fn install_actions(window: &adw::ApplicationWindow, engine: &Rc<Engine>) {
  for (name, _, action) in MENU_ENTRIES {
    let simple = gio::SimpleAction::new(name, None);
    simple.set_enabled(false);
    let engine = Rc::downgrade(engine);
    simple.connect_activate(move |_, _| {
      if let Some(engine) = engine.upgrade() {
        run(&engine, action);
      }
    });
    window.add_action(&simple);
  }
}

/// Shows or hides the menu entries of `MENU_ENTRIES` (by enabling their actions).
pub fn set_menu_entries_enabled(window: &impl IsA<gio::ActionMap>, enabled: bool) {
  for (name, _, _) in MENU_ENTRIES {
    if let Some(action) = window
      .lookup_action(name)
      .and_downcast::<gio::SimpleAction>()
    {
      action.set_enabled(enabled);
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn focus_drops_only_in_the_row_and_without_the_keyboard() {
    assert!(focus_should_drop(true, false));
    assert!(!focus_should_drop(true, true));
    assert!(!focus_should_drop(false, false));
    assert!(!focus_should_drop(false, true));
  }

  #[test]
  fn every_menu_entry_has_a_distinct_action_name_and_a_keymap_row() {
    let names: Vec<&str> = MENU_ENTRIES.iter().map(|entry| entry.0).collect();
    for (index, name) in names.iter().enumerate() {
      assert!(!names[..index].contains(name), "{name}");
    }
    for (_, _, action) in MENU_ENTRIES {
      assert!(!keymap::KeyMap::default().keys(action).is_empty());
    }
  }
}
