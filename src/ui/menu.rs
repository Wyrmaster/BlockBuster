use gtk::gio;
use gtk::prelude::*;

use super::shortcut_label::first_accelerator;
use super::transport::MENU_ENTRIES;
use crate::keymap::{Action, AppAction};

/// A menu item whose key hint is `accel` (a GTK accelerator string; empty for no hint). The attribute is always set:
/// without it GTK falls back to the accelerators registered for the action, and a hint that was cleared in the
/// preferences kept showing.
pub fn item_with_accel(label: &str, action_name: &str, accel: &str) -> gio::MenuItem {
  let item = gio::MenuItem::new(Some(label), Some(action_name));
  item.set_attribute_value("accel", Some(&accel.to_variant()));
  item
}

/// An item that shows the current first key of `action`, or none.
pub fn item_for(label: &str, action_name: &str, action: Action) -> gio::MenuItem {
  item_with_accel(
    label,
    action_name,
    &first_accelerator(action).unwrap_or_default(),
  )
}

/// Primary menu shown from the header bar.
pub fn primary_menu() -> gio::Menu {
  let menu = gio::Menu::new();
  menu.append_section(None, &transport_section());
  let app = |label, name, action| item_for(label, name, Action::App(action));
  menu.append_item(&app("Open Files…", "win.open-files", AppAction::OpenFiles));
  menu.append_item(&app(
    "Open Folder…",
    "win.open-folder",
    AppAction::OpenFolder,
  ));
  menu.append_item(&app(
    "Preferences",
    "win.preferences",
    AppAction::Preferences,
  ));
  menu.append(Some("About BlockBuster"), Some("win.about"));
  menu
}

/// The menu is built again each time it is about to open, so the key hints are the current ones.
pub fn keep_hints_current(button: &gtk::MenuButton) {
  button.set_create_popup_func(|button| button.set_menu_model(Some(&primary_menu())));
}

/// Back, Forward and Stop for the phone layout, where the control bar has no room for them. The entries hide while
/// their action is disabled, which is the case on wider windows.
fn transport_section() -> gio::Menu {
  let section = gio::Menu::new();
  for (name, label, _) in MENU_ENTRIES {
    let item = gio::MenuItem::new(Some(label), Some(&format!("win.{name}")));
    item.set_attribute_value("hidden-when", Some(&"action-disabled".to_variant()));
    section.append_item(&item);
  }
  section
}

#[cfg(test)]
mod tests {
  use super::*;

  fn accel_of(item: &gio::MenuItem) -> Option<String> {
    item
      .attribute_value("accel", Some(gtk::glib::VariantTy::STRING))
      .and_then(|value| value.get::<String>())
  }

  #[test]
  fn an_item_without_a_key_still_carries_an_empty_hint() {
    let cleared = item_with_accel("Open Files…", "win.open-files", "");
    assert_eq!(accel_of(&cleared).as_deref(), Some(""));
    let bound = item_with_accel("Open Files…", "win.open-files", "<Control>o");
    assert_eq!(accel_of(&bound).as_deref(), Some("<Control>o"));
  }
}
