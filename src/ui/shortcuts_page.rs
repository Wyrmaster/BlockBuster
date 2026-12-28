//! The "Keyboard shortcuts" page of the preferences (FR-13): one row per action with its keys. A key chip changes
//! that key, (+) adds one, (x) removes one, activating the row changes the first key (or adds one when there is
//! none). The next key press is captured in a small dialog: Escape cancels, Backspace clears every key of the action,
//! reserved keys are refused with a message, a key of another action asks Swap or Cancel. Every change applies to the
//! active map at once and is saved to the config. The decisions live in plain functions (`attempt`, `classify`).

use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::glib;

use super::shortcut_label::combo_label;
use super::{keys, preferences};
use crate::keymap::{self, Action, ActionDef, Group, Key, KeyCombo, KeyMap, Modifiers};

/// What one key press means in the capture dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pressed {
  Cancel,
  Clear,
  Key(KeyCombo),
}

fn classify(key: Key, modifiers: Modifiers) -> Pressed {
  match (key, modifiers == Modifiers::NONE) {
    (Key::Escape, true) => Pressed::Cancel,
    (Key::Backspace, true) => Pressed::Clear,
    _ => Pressed::Key((key, modifiers)),
  }
}

/// The result of giving a key to an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Attempt {
  Done,
  Reserved,
  /// The key does not read back from the config file.
  Unusable,
  /// A key a text field types with, for an action that is a GTK accelerator.
  NeedsModifier,
  Taken(Action),
}

/// Why `combo` can never be the key of `action`, whatever the map holds.
fn refusal(action: Action, combo: KeyCombo) -> Option<Attempt> {
  if KeyMap::reserved(combo) {
    Some(Attempt::Reserved)
  } else if !keymap::storable(combo) {
    Some(Attempt::Unusable)
  } else if matches!(action, Action::App(_)) && keymap::types_text(combo) {
    Some(Attempt::NeedsModifier)
  } else {
    None
  }
}

/// Gives `combo` to `action`; `replacing` is the key it gives up (changing a key instead of adding one). The map is
/// left alone unless the result is `Done`.
fn attempt(
  map: &mut KeyMap,
  action: Action,
  combo: KeyCombo,
  replacing: Option<KeyCombo>,
) -> Attempt {
  if let Some(refused) = refusal(action, combo) {
    return refused;
  }
  if let Some(other) = map.conflict(combo).filter(|&other| other != action) {
    // The swap hands `replacing` to `other`; an app action cannot take a key that types text.
    let handed = replacing.and_then(|old| refusal(other, old));
    return handed.unwrap_or(Attempt::Taken(other));
  }
  if let Some(old) = replacing.filter(|&old| old != combo) {
    map.remove(action, old);
  }
  match map.assign(action, combo) {
    Ok(()) => Attempt::Done,
    Err(keymap::AssignError::Reserved) => Attempt::Reserved,
    Err(keymap::AssignError::Conflict(other)) => Attempt::Taken(other),
  }
}

const NEEDS_MODIFIER_MESSAGE: &str =
  "Use Ctrl or a function key: a plain letter would break typing in text fields";

fn label_of(action: Action) -> &'static str {
  keymap::ACTIONS
    .iter()
    .find(|def| def.action == action)
    .map_or("another action", |def| def.label)
}

fn reserved_message(combo: KeyCombo) -> String {
  format!(
    "{} is reserved for the system. Press another key.",
    keymap::display_combo(combo)
  )
}

/// Names for the toast after a reset took default keys from other actions.
fn affected_message(affected: &[Action]) -> Option<String> {
  let names: Vec<&str> = affected.iter().map(|&action| label_of(action)).collect();
  (!names.is_empty()).then(|| format!("Default key taken back from: {}", names.join(", ")))
}

struct RowParts {
  action: Action,
  row: adw::ActionRow,
  keys: gtk::Box,
  reset: gtk::Button,
}

struct Ui {
  rows: Vec<RowParts>,
}

fn with_ui(weak: &Weak<Ui>, run: impl FnOnce(&Rc<Ui>)) {
  if let Some(ui) = weak.upgrade() {
    run(&ui);
  }
}

/// The page for the preferences dialog.
pub fn page() -> adw::PreferencesPage {
  let page = adw::PreferencesPage::builder()
    .title("Keyboard shortcuts")
    .icon_name("input-keyboard-symbolic")
    .build();
  let ui = Rc::new_cyclic(|weak| {
    let mut rows = Vec::new();
    for group in Group::ALL {
      page.add(&group_of(group, weak, &mut rows));
    }
    Ui { rows }
  });
  page.add(&reset_all_group(&ui));
  ui.refresh();
  // The page owns the state: the rows only hold weak references to it.
  page.connect_destroy(move |_| drop(ui.clone()));
  page
}

fn group_of(group: Group, weak: &Weak<Ui>, rows: &mut Vec<RowParts>) -> adw::PreferencesGroup {
  let widget = adw::PreferencesGroup::builder()
    .title(group.label())
    .build();
  for def in keymap::ACTIONS.iter().filter(|def| def.group == group) {
    let parts = build_row(def, weak);
    widget.add(&parts.row);
    rows.push(parts);
  }
  widget
}

fn build_row(def: &'static ActionDef, weak: &Weak<Ui>) -> RowParts {
  let keys = gtk::Box::builder()
    .spacing(6)
    .valign(gtk::Align::Center)
    .build();
  let reset = gtk::Button::builder()
    .icon_name("edit-undo-symbolic")
    .tooltip_text("Reset to default")
    .valign(gtk::Align::Center)
    .css_classes(["flat"])
    .build();
  let row = adw::ActionRow::builder()
    .title(def.label)
    .activatable(true)
    .build();
  row.add_suffix(&keys);
  row.add_suffix(&reset);
  let action = def.action;
  let target = weak.clone();
  row.connect_activated(move |_| {
    with_ui(&target, |ui| {
      let first = keymap::active().keys(action).first().copied();
      ui.capture(action, first);
    });
  });
  let target = weak.clone();
  reset.connect_clicked(move |_| with_ui(&target, |ui| ui.reset(action)));
  RowParts {
    action,
    row,
    keys,
    reset,
  }
}

fn reset_all_group(ui: &Rc<Ui>) -> adw::PreferencesGroup {
  let group = adw::PreferencesGroup::new();
  let button = gtk::Button::builder()
    .label("Reset all")
    .valign(gtk::Align::Center)
    .css_classes(["destructive-action"])
    .build();
  let row = adw::ActionRow::builder()
    .title("Reset all shortcuts")
    .subtitle("Every action gets its default keys again")
    .build();
  row.add_suffix(&button);
  group.add(&row);
  let weak = Rc::downgrade(ui);
  button.connect_clicked(move |button| {
    let anchor = button.clone().upcast::<gtk::Widget>();
    with_ui(&weak, |ui| ui.confirm_reset_all(&anchor));
  });
  group
}

fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
  gtk::Button::builder()
    .icon_name(icon)
    .tooltip_text(tooltip)
    .valign(gtk::Align::Center)
    .css_classes(["flat"])
    .build()
}

impl Ui {
  fn parts(&self, action: Action) -> Option<&RowParts> {
    self.rows.iter().find(|parts| parts.action == action)
  }

  fn refresh(self: &Rc<Self>) {
    let map = keymap::active();
    for parts in &self.rows {
      while let Some(child) = parts.keys.first_child() {
        parts.keys.remove(&child);
      }
      for &combo in map.keys(parts.action) {
        parts.keys.append(&self.chip(parts.action, combo));
      }
      let add = icon_button("list-add-symbolic", "Add a key");
      let (weak, action) = (Rc::downgrade(self), parts.action);
      add.update_property(&[gtk::accessible::Property::Label(&format!(
        "Add a key to {}",
        label_of(action)
      ))]);
      add.connect_clicked(move |_| with_ui(&weak, |ui| ui.capture(action, None)));
      parts.keys.append(&add);
      parts.reset.set_sensitive(!map.is_default(parts.action));
    }
  }

  /// A key as a button (click to change it) next to a button that removes it.
  fn chip(self: &Rc<Self>, action: Action, combo: KeyCombo) -> gtk::Box {
    let chip = gtk::Box::builder()
      .valign(gtk::Align::Center)
      .css_classes(["linked"])
      .build();
    let key = combo_label(combo);
    let change = gtk::Button::with_label(&key);
    let remove = icon_button("window-close-symbolic", "Remove this key");
    let name = label_of(action);
    change.update_property(&[gtk::accessible::Property::Label(&format!(
      "Change {key} of {name}"
    ))]);
    remove.update_property(&[gtk::accessible::Property::Label(&format!(
      "Remove {key} from {name}"
    ))]);
    let weak = Rc::downgrade(self);
    change.connect_clicked(move |_| with_ui(&weak, |ui| ui.capture(action, Some(combo))));
    let weak = Rc::downgrade(self);
    remove.connect_clicked(move |_| {
      with_ui(&weak, |ui| {
        let mut map = keymap::active();
        map.remove(action, combo);
        ui.commit(Some(action), map);
      });
    });
    chip.append(&change);
    chip.append(&remove);
    chip
  }

  /// Applies the map at once, saves it and shows it.
  fn commit(self: &Rc<Self>, focus: Option<Action>, map: KeyMap) {
    keys::apply_shortcuts(map.clone());
    preferences::update(|config| config.shortcuts = map);
    self.refresh();
    // The chips were rebuilt, so the focused one is gone: the row takes the focus.
    if let Some(anchor) = focus.and_then(|action| self.anchor(action)) {
      anchor.grab_focus();
    }
  }

  fn anchor(&self, action: Action) -> Option<gtk::Widget> {
    self
      .parts(action)
      .map(|parts| parts.row.clone().upcast::<gtk::Widget>())
  }

  /// Waits for the next key press for `action`; `replacing` is the key it changes.
  fn capture(self: &Rc<Self>, action: Action, replacing: Option<KeyCombo>) {
    let Some(anchor) = self.anchor(action) else {
      return;
    };
    let weak = Rc::downgrade(self);
    show_capture(&anchor, label_of(action), move |pressed| {
      let mut feedback = None;
      with_ui(&weak, |ui| {
        feedback = ui.pressed(action, replacing, pressed);
      });
      feedback
    });
  }

  /// Handles a key press of the capture dialog; `Some(text)` keeps the dialog open with that message.
  fn pressed(
    self: &Rc<Self>,
    action: Action,
    replacing: Option<KeyCombo>,
    pressed: Pressed,
  ) -> Option<String> {
    match pressed {
      Pressed::Cancel => None,
      Pressed::Clear => {
        let mut map = keymap::active();
        map.clear(action);
        self.commit(Some(action), map);
        None
      }
      Pressed::Key(combo) => self.assign(action, replacing, combo),
    }
  }

  fn assign(
    self: &Rc<Self>,
    action: Action,
    replacing: Option<KeyCombo>,
    combo: KeyCombo,
  ) -> Option<String> {
    let mut map = keymap::active();
    match attempt(&mut map, action, combo, replacing) {
      Attempt::Done => {
        self.commit(Some(action), map);
        None
      }
      Attempt::Reserved => Some(reserved_message(combo)),
      Attempt::Unusable => Some("This key cannot be used. Press another key.".to_string()),
      Attempt::NeedsModifier => Some(NEEDS_MODIFIER_MESSAGE.to_string()),
      Attempt::Taken(other) => {
        self.confirm_swap(action, other, combo, replacing);
        None
      }
    }
  }

  fn confirm_swap(
    self: &Rc<Self>,
    action: Action,
    other: Action,
    combo: KeyCombo,
    replacing: Option<KeyCombo>,
  ) {
    let Some(anchor) = self.anchor(action) else {
      return;
    };
    let body = format!("{} is used by “{}”.", combo_label(combo), label_of(other));
    let weak = Rc::downgrade(self);
    ask(
      &anchor,
      "Key already in use",
      &body,
      "Swap",
      false,
      move || {
        with_ui(&weak, |ui| {
          let mut map = keymap::active();
          if map.swap(action, combo, replacing).is_ok() {
            ui.commit(Some(action), map);
          }
        });
      },
    );
  }

  fn reset(self: &Rc<Self>, action: Action) {
    let mut map = keymap::active();
    let affected = map.reset(action);
    self.commit(Some(action), map);
    if let (Some(text), Some(anchor)) = (affected_message(&affected), self.anchor(action)) {
      toast(&anchor, &text);
    }
  }

  fn confirm_reset_all(self: &Rc<Self>, anchor: &gtk::Widget) {
    let weak = Rc::downgrade(self);
    let body = "Every action gets its default keys again.";
    ask(
      anchor,
      "Reset all shortcuts?",
      body,
      "Reset all",
      true,
      move || {
        with_ui(&weak, |ui| {
          let mut map = keymap::active();
          map.reset_all();
          ui.commit(None, map);
        });
      },
    );
  }
}

fn toast(anchor: &gtk::Widget, text: &str) {
  if let Some(dialog) = anchor
    .ancestor(adw::PreferencesDialog::static_type())
    .and_downcast::<adw::PreferencesDialog>()
  {
    dialog.add_toast(adw::Toast::new(text));
  }
}

/// A Cancel / `confirm` question; `confirmed` runs only for the second answer.
fn ask(
  anchor: &gtk::Widget,
  heading: &str,
  body: &str,
  confirm: &str,
  destructive: bool,
  confirmed: impl Fn() + 'static,
) {
  let alert = adw::AlertDialog::new(Some(heading), Some(body));
  alert.add_responses(&[("cancel", "Cancel"), ("confirm", confirm)]);
  let appearance = if destructive {
    adw::ResponseAppearance::Destructive
  } else {
    adw::ResponseAppearance::Suggested
  };
  alert.set_response_appearance("confirm", appearance);
  alert.set_default_response(Some("cancel"));
  alert.set_close_response("cancel");
  alert.connect_response(None, move |_, response| {
    if response == "confirm" {
      confirmed();
    }
  });
  alert.present(Some(anchor));
}

/// Shows the capture dialog. `on_press` returns a message to keep the dialog open, or `None` to close it. While it is
/// open the player's own keys and accelerators are off (`keys::begin_capture`), so a pressed key is only captured.
fn show_capture(
  anchor: &gtk::Widget,
  action_label: &str,
  on_press: impl Fn(Pressed) -> Option<String> + 'static,
) {
  let content = gtk::Box::builder()
    .orientation(gtk::Orientation::Vertical)
    .spacing(12)
    .margin_top(24)
    .margin_bottom(24)
    .margin_start(24)
    .margin_end(24)
    .focusable(true)
    .build();
  content.append(
    &gtk::Label::builder()
      .label(format!("Press a key for “{action_label}”"))
      .css_classes(["title-3"])
      .wrap(true)
      .build(),
  );
  content.append(
    &gtk::Label::builder()
      .label("Escape cancels, Backspace removes the keys of this action.")
      .css_classes(["dim-label"])
      .wrap(true)
      .build(),
  );
  let message = gtk::Label::builder()
    .css_classes(["error"])
    .wrap(true)
    .visible(false)
    .build();
  content.append(&message);
  let dialog = adw::Dialog::builder()
    .title("Set shortcut")
    .content_width(360)
    .child(&content)
    .build();
  // The guard goes when the dialog closes, or with the closure if the dialog is destroyed without closing.
  let guard = std::cell::RefCell::new(Some(keys::begin_capture()));
  dialog.connect_closed(move |_| drop(guard.borrow_mut().take()));
  dialog.add_controller(capture_controller(&dialog, message, on_press));
  dialog.present(Some(anchor));
  dialog.set_focus(Some(&content));
}

fn capture_controller(
  dialog: &adw::Dialog,
  message: gtk::Label,
  on_press: impl Fn(Pressed) -> Option<String> + 'static,
) -> gtk::EventControllerKey {
  let controller = gtk::EventControllerKey::new();
  controller.set_propagation_phase(gtk::PropagationPhase::Capture);
  let dialog = dialog.downgrade();
  controller.connect_key_pressed(move |_, key, _, state| {
    // A lone modifier is not a key: keep waiting.
    if let Some((key, modifiers)) = keys::to_keymap(key, state) {
      match on_press(classify(key, modifiers)) {
        Some(text) => {
          message.set_label(&text);
          message.set_visible(true);
        }
        None => {
          if let Some(dialog) = dialog.upgrade() {
            dialog.close();
          }
        }
      }
    }
    glib::Propagation::Stop
  });
  controller
}

#[cfg(test)]
mod tests {
  use super::*;

  fn combo(text: &str) -> KeyCombo {
    keymap::parse_combo(text).expect("valid combo")
  }

  const MUTE: Action = Action::ToggleMute;
  const PAUSE: Action = Action::TogglePause;

  #[test]
  fn escape_cancels_and_backspace_clears() {
    assert_eq!(classify(Key::Escape, Modifiers::NONE), Pressed::Cancel);
    assert_eq!(classify(Key::Backspace, Modifiers::NONE), Pressed::Clear);
    assert_eq!(
      classify(Key::Backspace, Modifiers::SHIFT),
      Pressed::Key((Key::Backspace, Modifiers::SHIFT))
    );
    assert_eq!(
      classify(Key::Char('q'), Modifiers::NONE),
      Pressed::Key(combo("q"))
    );
  }

  #[test]
  fn a_free_key_is_added_and_a_changed_key_is_replaced() {
    let mut map = KeyMap::default();
    assert_eq!(attempt(&mut map, MUTE, combo("q"), None), Attempt::Done);
    assert_eq!(map.keys(MUTE), [combo("m"), combo("q")]);
    assert_eq!(
      attempt(&mut map, MUTE, combo("w"), Some(combo("m"))),
      Attempt::Done
    );
    assert_eq!(map.keys(MUTE), [combo("q"), combo("w")]);
  }

  #[test]
  fn pressing_a_key_the_action_has_changes_nothing() {
    let mut map = KeyMap::default();
    assert_eq!(attempt(&mut map, MUTE, combo("m"), None), Attempt::Done);
    assert_eq!(
      attempt(&mut map, MUTE, combo("m"), Some(combo("m"))),
      Attempt::Done
    );
    assert!(map.is_default(MUTE));
  }

  #[test]
  fn the_modifier_message_says_what_to_do() {
    assert!(NEEDS_MODIFIER_MESSAGE.starts_with("Use Ctrl or a function key"));
    assert!(NEEDS_MODIFIER_MESSAGE.contains("typing in text fields"));
  }

  #[test]
  fn keys_that_do_not_survive_the_config_file_are_refused() {
    let mut map = KeyMap::default();
    for key in ['\u{a0}', '\u{7}', ' '] {
      assert_eq!(
        attempt(&mut map, MUTE, (Key::Char(key), Modifiers::NONE), None),
        Attempt::Unusable
      );
    }
    assert!(map.is_default(MUTE));
  }

  #[test]
  fn an_accelerator_action_refuses_keys_a_text_field_types() {
    let open = Action::App(keymap::AppAction::OpenFiles);
    let mut map = KeyMap::default();
    assert_eq!(
      attempt(&mut map, open, combo("o"), None),
      Attempt::NeedsModifier
    );
    assert_eq!(
      attempt(&mut map, open, combo("shift+left"), None),
      Attempt::NeedsModifier
    );
    assert_eq!(
      attempt(&mut map, open, combo("ctrl+k"), None),
      Attempt::Done
    );
    assert_eq!(attempt(&mut map, open, combo("f6"), None), Attempt::Done);
    assert_eq!(attempt(&mut map, MUTE, combo("o"), None), Attempt::Done);
  }

  #[test]
  fn focus_keys_are_reserved_for_every_action() {
    let mut map = KeyMap::default();
    for text in ["tab", "shift+tab"] {
      assert_eq!(
        attempt(&mut map, MUTE, combo(text), None),
        Attempt::Reserved
      );
    }
  }

  #[test]
  fn a_taken_key_names_its_owner_and_changes_nothing() {
    let mut map = KeyMap::default();
    let before = map.clone();
    assert_eq!(
      attempt(&mut map, MUTE, combo("space"), Some(combo("m"))),
      Attempt::Taken(PAUSE)
    );
    assert_eq!(map, before);
    assert_eq!(label_of(PAUSE), "Play or pause");
  }

  #[test]
  fn reserved_keys_are_refused_with_a_message_mentioning_the_key() {
    let mut map = KeyMap::default();
    let before = map.clone();
    for text in ["alt+f4", "ctrl+q", "f1", "super+a"] {
      assert_eq!(
        attempt(&mut map, MUTE, combo(text), None),
        Attempt::Reserved,
        "{text}"
      );
    }
    assert_eq!(map, before);
    assert!(reserved_message(combo("f1")).contains("reserved"));
  }

  #[test]
  fn a_swap_after_a_taken_key_trades_the_keys() {
    let mut map = KeyMap::default();
    assert_eq!(
      attempt(&mut map, MUTE, combo("space"), Some(combo("m"))),
      Attempt::Taken(PAUSE)
    );
    map.swap(MUTE, combo("space"), Some(combo("m"))).unwrap();
    assert_eq!(map.keys(MUTE), [combo("space")]);
    assert_eq!(map.keys(PAUSE), [combo("m")]);
  }

  #[test]
  fn a_swap_never_hands_a_text_key_to_an_app_action() {
    let open = Action::App(keymap::AppAction::OpenFiles);
    let mut map = KeyMap::default();
    let held = map.keys(open)[0];
    assert_eq!(
      attempt(&mut map, MUTE, held, Some(combo("m"))),
      Attempt::NeedsModifier
    );
    assert_eq!(map.keys(MUTE), [combo("m")]);
  }

  #[test]
  fn the_reset_message_names_the_actions_that_lost_a_key() {
    assert_eq!(affected_message(&[]), None);
    assert_eq!(
      affected_message(&[PAUSE, MUTE]).as_deref(),
      Some("Default key taken back from: Play or pause, Mute or unmute")
    );
  }

  #[test]
  fn every_action_is_on_the_page_in_a_group() {
    for def in &keymap::ACTIONS {
      assert!(Group::ALL.contains(&def.group), "{}", def.id);
      assert!(!def.label.is_empty());
    }
  }
}
