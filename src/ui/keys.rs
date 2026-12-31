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
use super::shortcut_label::accelerator;
use crate::keymap::{self, Action, Key, KeyMap, Modifiers, RepeatGuard};
use crate::player::engine::Engine;
use crate::player::outcome::Outcome;

thread_local! {
  /// How many key captures are open: while there is one, the player's keys and accelerators stand aside.
  static CAPTURES: Cell<usize> = const { Cell::new(0) };
  /// The application that owns the accelerators (`gio::Application::default()` is not set by this app).
  static APPLICATION: RefCell<Option<glib::WeakRef<gtk::Application>>> = const { RefCell::new(None) };
}

/// Tells the key code which application to register the accelerators with, and registers them. Call once the window
/// exists (`window.application()`).
pub fn bind_application(app: &gtk::Application) {
  APPLICATION.with_borrow_mut(|slot| *slot = Some(app.downgrade()));
  register_accelerators();
}

fn application() -> Option<gtk::Application> {
  APPLICATION.with_borrow(|slot| slot.as_ref().and_then(glib::WeakRef::upgrade))
}

/// Keeps the player's own key handling off while it lives; dropping it (the capture dialog closed, or destroyed
/// without a close) turns the keys back on.
#[derive(Debug)]
pub struct CaptureGuard(());

/// Starts a key capture, see `CaptureGuard`.
pub fn begin_capture() -> CaptureGuard {
  CAPTURES.with(|count| count.set(count.get() + 1));
  register_accelerators();
  CaptureGuard(())
}

impl Drop for CaptureGuard {
  fn drop(&mut self) {
    CAPTURES.with(|count| count.set(count.get().saturating_sub(1)));
    register_accelerators();
  }
}

fn capturing() -> bool {
  CAPTURES.with(Cell::get) > 0
}

/// Makes `map` the active key map and re-registers the accelerators, so a change applies at once (AC-13.6).
pub fn apply_shortcuts(map: KeyMap) {
  keymap::set_active(map);
  register_accelerators();
}

/// Registers the keys of the `App` actions (Open, Preferences) as GTK accelerators from the active map; an action
/// without keys loses its accelerator.
fn register_accelerators() {
  let Some(app) = application() else {
    glib::g_debug!(
      "blockbuster",
      "no application yet: accelerators not registered"
    );
    return;
  };
  for (name, combos) in planned_accelerators(&keymap::active(), capturing()) {
    let accels = accelerators(&combos);
    let refs: Vec<&str> = accels.iter().map(String::as_str).collect();
    app.set_accels_for_action(name, &refs);
  }
}

/// What `register_accelerators` sets: every `App` action with its GTK action name and the keys that become
/// accelerators. No keys while capturing, and none for keys a text field types with.
fn planned_accelerators(map: &KeyMap, off: bool) -> Vec<(&'static str, Vec<keymap::KeyCombo>)> {
  keymap::ACTIONS
    .iter()
    .filter_map(|def| match def.action {
      Action::App(target) => Some((target.gtk_name(), def.action)),
      _ => None,
    })
    .map(|(name, action)| {
      let keys = map.keys(action).iter().copied();
      let kept = keys
        .filter(|&combo| !off && !keymap::types_text(combo))
        .collect();
      (name, kept)
    })
    .collect()
}

/// The accelerator strings of keys; keys GTK has no name for are left out.
fn accelerators(combos: &[keymap::KeyCombo]) -> Vec<String> {
  combos
    .iter()
    .map(|&combo| accelerator(combo))
    .filter(|text| !text.is_empty())
    .collect()
}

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
    if capturing() {
      return glib::Propagation::Proceed;
    }
    let (Some(engine), Some(window)) = (engine.upgrade(), target.upgrade()) else {
      return glib::Propagation::Proceed;
    };
    let Some((key, modifiers)) = to_keymap(key, state) else {
      return glib::Propagation::Proceed;
    };
    // `App` actions are GTK accelerators registered from the same map (`register_accelerators`).
    let Some(action) =
      keymap::lookup(key, modifiers).filter(|action| !matches!(action, Action::App(_)))
    else {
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
  /// No focus, or a control that has no use for the player's keys: buttons, the seek bar and playlist rows. The
  /// player takes every key from them (FR-18).
  Other,
  TextField,
  /// Inside a popover, such as the track menu: it navigates with the arrows, Enter, Space and Esc.
  Popup,
  /// Inside a dialog (preferences, key capture, about): the dialog keeps every key.
  Dialog,
}

/// Whether the focused control keeps this key. A text field keeps everything it types or edits with (letters, Space,
/// Backspace, Delete, Home, End, Tab, PageUp/Down, arrows, also with Shift). An open popover keeps the unmodified
/// arrows, Space, Enter and Esc, and a dialog keeps all keys. Nothing else does: with the focus on the seek bar, a button
/// or a playlist row the player still gets Space, Enter and the arrows.
fn focus_keeps(focused: Focused, key: Key, modifiers: Modifiers) -> bool {
  match focused {
    Focused::Other => false,
    Focused::Dialog => true,
    Focused::TextField => {
      keymap::types_text((key, modifiers)) || plain_key_kept(focused, key, modifiers)
    }
    Focused::Popup => plain_key_kept(focused, key, modifiers),
  }
}

fn plain_key_kept(focused: Focused, key: Key, modifiers: Modifiers) -> bool {
  if modifiers != Modifiers::NONE {
    return false;
  }
  let arrow = matches!(key, Key::Left | Key::Right | Key::Up | Key::Down);
  let activate = matches!(key, Key::Space | Key::Enter);
  match focused {
    Focused::TextField => arrow || activate,
    Focused::Popup => arrow || activate || key == Key::Escape,
    Focused::Other | Focused::Dialog => false,
  }
}

/// Whether the player takes this key; Esc only matters in fullscreen.
fn claims(window: &gtk::Window, key: Key, modifiers: Modifiers, action: Action) -> bool {
  if action == Action::LeaveFullscreen && !window.is_fullscreen() {
    return false;
  }
  let focused =
    gtk::prelude::RootExt::focus(window).map_or(Focused::Other, |widget| classify(&widget));
  !focus_keeps(focused, key, modifiers)
}

fn classify(widget: &gtk::Widget) -> Focused {
  if widget.ancestor(adw::Dialog::static_type()).is_some() {
    Focused::Dialog
  } else if widget.ancestor(gtk::Popover::static_type()).is_some() {
    Focused::Popup
  } else if widget.is::<gtk::Editable>() || widget.ancestor(gtk::Editable::static_type()).is_some()
  {
    Focused::TextField
  } else {
    Focused::Other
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
    Action::TogglePlaylist => session::toggle_playlist(),
    Action::Stop => session::stop(),
    _ => return false,
  }
  true
}

/// Only shift, ctrl, alt and super count; caps lock, num lock and mouse buttons do not.
pub fn to_keymap(key: gdk::Key, state: gdk::ModifierType) -> Option<(Key, Modifiers)> {
  let modifiers = Modifiers {
    shift: state.contains(gdk::ModifierType::SHIFT_MASK),
    ctrl: state.contains(gdk::ModifierType::CONTROL_MASK),
    alt: state.contains(gdk::ModifierType::ALT_MASK),
    logo: state.contains(gdk::ModifierType::SUPER_MASK),
  };
  Some((to_key(key)?, modifiers))
}

/// The keys with a name, each with every `gdk` key that means it (the keypad twin, the shifted Tab).
const NAMED_KEYS: [(Key, &[gdk::Key]); 14] = [
  (Key::Left, &[gdk::Key::Left, gdk::Key::KP_Left]),
  (Key::Right, &[gdk::Key::Right, gdk::Key::KP_Right]),
  (Key::Up, &[gdk::Key::Up, gdk::Key::KP_Up]),
  (Key::Down, &[gdk::Key::Down, gdk::Key::KP_Down]),
  (Key::Space, &[gdk::Key::space]),
  (Key::Enter, &[gdk::Key::Return, gdk::Key::KP_Enter]),
  (Key::Escape, &[gdk::Key::Escape]),
  (Key::Tab, &[gdk::Key::Tab, gdk::Key::ISO_Left_Tab]),
  (Key::Backspace, &[gdk::Key::BackSpace]),
  (Key::Delete, &[gdk::Key::Delete, gdk::Key::KP_Delete]),
  (Key::Home, &[gdk::Key::Home, gdk::Key::KP_Home]),
  (Key::End, &[gdk::Key::End, gdk::Key::KP_End]),
  (Key::PageUp, &[gdk::Key::Page_Up, gdk::Key::KP_Page_Up]),
  (
    Key::PageDown,
    &[gdk::Key::Page_Down, gdk::Key::KP_Page_Down],
  ),
];

fn to_key(key: gdk::Key) -> Option<Key> {
  NAMED_KEYS
    .iter()
    .find(|(_, twins)| twins.contains(&key))
    .map(|(named, _)| *named)
    .or_else(|| function_key(key))
    .or_else(|| key.to_unicode().map(lower).map(Key::Char))
}

/// `F1` to `F24`.
fn function_key(key: gdk::Key) -> Option<Key> {
  let number = key.name()?.strip_prefix('F')?.parse::<u8>().ok()?;
  (1..=24).contains(&number).then_some(Key::F(number))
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
  fn editing_and_function_keys_convert() {
    assert_eq!(to_key(gdk::Key::BackSpace), Some(Key::Backspace));
    assert_eq!(to_key(gdk::Key::Page_Up), Some(Key::PageUp));
    assert_eq!(to_key(gdk::Key::Tab), Some(Key::Tab));
    assert_eq!(to_key(gdk::Key::F5), Some(Key::F(5)));
    assert_eq!(to_key(gdk::Key::F24), Some(Key::F(24)));
    assert_eq!(to_key(gdk::Key::F), Some(Key::Char('f')));
  }

  #[test]
  fn buttons_the_seek_bar_and_rows_keep_no_key() {
    let none = Modifiers::NONE;
    for key in [
      Key::Space,
      Key::Enter,
      Key::Left,
      Key::Right,
      Key::Up,
      Key::Down,
      Key::Char('c'),
    ] {
      assert!(!focus_keeps(Focused::Other, key, none), "{key:?}");
      assert!(
        !focus_keeps(Focused::Other, key, Modifiers::SHIFT),
        "{key:?}"
      );
    }
  }

  #[test]
  fn a_dialog_keeps_every_key() {
    for key in [
      Key::Space,
      Key::Left,
      Key::Char('m'),
      Key::F(6),
      Key::Escape,
    ] {
      assert!(
        focus_keeps(Focused::Dialog, key, Modifiers::NONE),
        "{key:?}"
      );
      assert!(
        focus_keeps(Focused::Dialog, key, Modifiers::CTRL),
        "{key:?}"
      );
    }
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
  fn modified_keys_go_to_the_player_unless_a_dialog_has_the_focus() {
    for focused in [Focused::Other, Focused::Popup] {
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

  #[test]
  fn a_text_field_keeps_every_key_it_edits_with() {
    let keys = [
      Key::Backspace,
      Key::Delete,
      Key::Home,
      Key::End,
      Key::Tab,
      Key::PageUp,
      Key::PageDown,
      Key::Space,
      Key::Left,
      Key::Char('x'),
      Key::Char('.'),
    ];
    for key in keys {
      assert!(
        focus_keeps(Focused::TextField, key, Modifiers::NONE),
        "{key:?}"
      );
      assert!(
        focus_keeps(Focused::TextField, key, Modifiers::SHIFT),
        "{key:?}"
      );
      assert!(
        !focus_keeps(Focused::Other, key, Modifiers::NONE),
        "{key:?}"
      );
    }
  }

  #[test]
  fn a_text_field_leaves_ctrl_keys_function_keys_and_escape_to_the_player() {
    let none = Modifiers::NONE;
    assert!(!focus_keeps(Focused::TextField, Key::Left, Modifiers::CTRL));
    assert!(!focus_keeps(
      Focused::TextField,
      Key::Char('o'),
      Modifiers::CTRL
    ));
    assert!(!focus_keeps(Focused::TextField, Key::F(5), none));
    assert!(!focus_keeps(Focused::TextField, Key::Escape, none));
  }

  #[test]
  fn the_default_map_plans_the_three_accelerators() {
    let plan = planned_accelerators(&KeyMap::default(), false);
    let names: Vec<&str> = plan.iter().map(|(name, _)| *name).collect();
    assert_eq!(
      names,
      ["win.open-files", "win.open-folder", "win.preferences"]
    );
    let combo = |text: &str| keymap::parse_combo(text).unwrap();
    assert_eq!(plan[0].1, [combo("ctrl+o")]);
    assert_eq!(plan[1].1, [combo("ctrl+shift+o")]);
    assert_eq!(plan[2].1, [combo("ctrl+,")]);
  }

  #[test]
  fn a_cleared_action_plans_an_explicit_empty_list() {
    let map = KeyMap::with_overrides(&[("open-files", Vec::new())]);
    let plan = planned_accelerators(&map, false);
    assert_eq!(plan.len(), 3);
    assert_eq!(plan[0], ("win.open-files", Vec::new()));
  }

  #[test]
  fn capturing_and_text_keys_plan_no_accelerator() {
    assert!(planned_accelerators(&KeyMap::default(), true)
      .iter()
      .all(|(_, keys)| keys.is_empty()));
    let map = KeyMap::with_overrides(&[(
      "open-files",
      vec![
        keymap::parse_combo("o").unwrap(),
        keymap::parse_combo("f6").unwrap(),
      ],
    )]);
    let plan = planned_accelerators(&map, false);
    assert_eq!(plan[0].1, [keymap::parse_combo("f6").unwrap()]);
  }

  #[test]
  fn a_capture_guard_counts_and_lets_go() {
    assert!(!capturing());
    let first = begin_capture();
    let second = begin_capture();
    drop(first);
    assert!(capturing());
    drop(second);
    assert!(!capturing());
  }
}
