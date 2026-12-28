//! Keys as GTK shows them: the accelerator text for `set_accels_for_action` and the label for tooltips, menus and the
//! preferences. One place converts a `keymap` key into a `gdk::Key`, so the labels always follow the active map.

use gtk::gdk;

use crate::keymap::{self, Action, Key, KeyCombo, Modifiers};

/// The `gdk` names of the keys that are not a character or a function key.
const NAMES: [(Key, &str); 14] = [
  (Key::Left, "Left"),
  (Key::Right, "Right"),
  (Key::Up, "Up"),
  (Key::Down, "Down"),
  (Key::Space, "space"),
  (Key::Enter, "Return"),
  (Key::Escape, "Escape"),
  (Key::Tab, "Tab"),
  (Key::Backspace, "BackSpace"),
  (Key::Delete, "Delete"),
  (Key::Home, "Home"),
  (Key::End, "End"),
  (Key::PageUp, "Page_Up"),
  (Key::PageDown, "Page_Down"),
];

/// The X names of the ASCII punctuation keys. `gdk` gives these keys their Latin-1 keyval (the character's code), which
/// is what a key press reports; the `U002C` form would be another keyval and never match.
const PUNCTUATION: [(char, &str); 32] = [
  ('!', "exclam"),
  ('"', "quotedbl"),
  ('#', "numbersign"),
  ('$', "dollar"),
  ('%', "percent"),
  ('&', "ampersand"),
  ('\'', "apostrophe"),
  ('(', "parenleft"),
  (')', "parenright"),
  ('*', "asterisk"),
  ('+', "plus"),
  (',', "comma"),
  ('-', "minus"),
  ('.', "period"),
  ('/', "slash"),
  (':', "colon"),
  (';', "semicolon"),
  ('<', "less"),
  ('=', "equal"),
  ('>', "greater"),
  ('?', "question"),
  ('@', "at"),
  ('[', "bracketleft"),
  ('\\', "backslash"),
  (']', "bracketright"),
  ('^', "asciicircum"),
  ('_', "underscore"),
  ('`', "grave"),
  ('{', "braceleft"),
  ('|', "bar"),
  ('}', "braceright"),
  ('~', "asciitilde"),
];

/// The `gdk` name of a character key: the letter or digit itself, an X name for punctuation, `Uxxxx` otherwise.
fn char_name(character: char) -> String {
  if character.is_ascii_alphanumeric() {
    return character.to_string();
  }
  PUNCTUATION
    .iter()
    .find(|(candidate, _)| *candidate == character)
    .map_or_else(
      || format!("U{:04X}", u32::from(character)),
      |(_, name)| (*name).to_string(),
    )
}

/// The `gdk` name of a key (`Page_Up`, `F5`, `U006F` for a character).
fn gdk_name(key: Key) -> String {
  match key {
    Key::F(number) => format!("F{number}"),
    Key::Char(character) => char_name(character),
    named => NAMES
      .iter()
      .find(|(candidate, _)| *candidate == named)
      .map_or_else(String::new, |(_, name)| (*name).to_string()),
  }
}

fn to_gdk(key: Key) -> Option<gdk::Key> {
  gdk::Key::from_name(gdk_name(key))
}

fn to_state(modifiers: Modifiers) -> gdk::ModifierType {
  [
    (modifiers.shift, gdk::ModifierType::SHIFT_MASK),
    (modifiers.ctrl, gdk::ModifierType::CONTROL_MASK),
    (modifiers.alt, gdk::ModifierType::ALT_MASK),
    (modifiers.logo, gdk::ModifierType::SUPER_MASK),
  ]
  .into_iter()
  .filter(|(held, _)| *held)
  .fold(gdk::ModifierType::empty(), |all, (_, mask)| all | mask)
}

/// The GTK accelerator string (`<Control><Shift>o`) for `set_accels_for_action`; empty if the key has no `gdk` name.
pub fn accelerator(combo: KeyCombo) -> String {
  let (key, modifiers) = combo;
  to_gdk(key)
    .map(|gdk_key| gtk::accelerator_name(gdk_key, to_state(modifiers)).to_string())
    .unwrap_or_default()
}

/// The text people read for one key (`Ctrl+Shift+O`).
pub fn combo_label(combo: KeyCombo) -> String {
  let (key, modifiers) = combo;
  to_gdk(key).map_or_else(
    || keymap::display_combo(combo),
    |gdk_key| gtk::accelerator_get_label(gdk_key, to_state(modifiers)).to_string(),
  )
}

fn first_key(action: Action) -> Option<KeyCombo> {
  keymap::with_active(|map| map.keys(action).first().copied())
}

/// The first key of an action in the active map as a label, `None` when the action has no key.
pub fn shortcut_label(action: Action) -> Option<String> {
  first_key(action).map(combo_label)
}

/// The first key of an action as a GTK accelerator string, for the `accel` attribute of a menu item.
pub fn first_accelerator(action: Action) -> Option<String> {
  first_key(action)
    .map(accelerator)
    .filter(|text| !text.is_empty())
}

/// `text` with the action's key in brackets, for tooltips: `Next (N)`.
pub fn with_shortcut(text: &str, action: Action) -> String {
  match shortcut_label(action) {
    Some(label) => format!("{text} ({label})"),
    None => text.to_string(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_default_key_has_a_gdk_name() {
    for def in &keymap::ACTIONS {
      for &(key, _) in def.defaults {
        assert!(!gdk_name(key).is_empty(), "{} {key:?}", def.id);
      }
    }
  }

  #[test]
  fn keys_get_the_gdk_names() {
    assert_eq!(gdk_name(Key::Char('o')), "o");
    assert_eq!(gdk_name(Key::Char('7')), "7");
    assert_eq!(gdk_name(Key::Char(',')), "comma");
    assert_eq!(gdk_name(Key::Char('+')), "plus");
    assert_eq!(gdk_name(Key::Char('\u{e9}')), "U00E9");
    assert_eq!(gdk_name(Key::Space), "space");
    assert_eq!(gdk_name(Key::Enter), "Return");
    assert_eq!(gdk_name(Key::PageDown), "Page_Down");
    assert_eq!(gdk_name(Key::F(12)), "F12");
  }

  #[test]
  fn character_keys_get_the_keyval_a_key_press_reports() {
    // `==` and not `assert_eq!`: formatting a key would need GTK.
    assert!(to_gdk(Key::Char('o')) == Some(gdk::Key::o));
    assert!(to_gdk(Key::Char(',')) == Some(gdk::Key::comma));
    assert!(to_gdk(Key::Char('+')) == Some(gdk::Key::plus));
    assert!(to_gdk(Key::Char('7')) == Some(gdk::Key::_7));
    for &(character, _) in &PUNCTUATION {
      assert!(
        to_gdk(Key::Char(character)).is_some_and(|key| key.to_unicode() == Some(character)),
        "{character}"
      );
    }
  }

  #[test]
  fn modifiers_become_a_state_mask() {
    let all = Modifiers {
      shift: true,
      ctrl: true,
      alt: true,
      logo: true,
    };
    assert_eq!(to_state(Modifiers::NONE), gdk::ModifierType::empty());
    assert_eq!(to_state(Modifiers::CTRL), gdk::ModifierType::CONTROL_MASK);
    assert_eq!(
      to_state(all),
      gdk::ModifierType::SHIFT_MASK
        | gdk::ModifierType::CONTROL_MASK
        | gdk::ModifierType::ALT_MASK
        | gdk::ModifierType::SUPER_MASK
    );
  }
}
