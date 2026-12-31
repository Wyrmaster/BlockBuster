//! The right-click menu on the picture (AC-7.6): open, tracks, speed, aspect ratio, rotate and flip, always on top,
//! screenshot and the playlist panel. Every item is a `win.*` action (see `window_actions`).

use gtk::prelude::*;
use gtk::{gdk, gio};

use crate::keymap::{Action, AppAction, SpeedChange};
use crate::player::video_adjust::AspectMode;

use super::menu::item_for as item;

pub fn model() -> gio::Menu {
  let menu = gio::Menu::new();
  menu.append_section(None, &open_section());
  menu.append_section(None, &playback_section());
  menu.append_section(None, &picture_section());
  menu.append_section(None, &window_section());
  menu
}

fn open_section() -> gio::Menu {
  let section = gio::Menu::new();
  let app = |label, name, action| item(label, name, Action::App(action));
  section.append_item(&app("Open Files…", "win.open-files", AppAction::OpenFiles));
  section.append_item(&app(
    "Open Folder…",
    "win.open-folder",
    AppAction::OpenFolder,
  ));
  section
}

fn playback_section() -> gio::Menu {
  let tracks = gio::Menu::new();
  tracks.append_item(&item(
    "Next Audio Track",
    "win.next-audio",
    Action::CycleAudio,
  ));
  tracks.append_item(&item(
    "Next Subtitle Track",
    "win.next-subtitle",
    Action::CycleSubtitle,
  ));
  let speed = gio::Menu::new();
  speed.append_item(&item(
    "Faster",
    "win.speed-faster",
    Action::Speed(SpeedChange::Faster),
  ));
  speed.append_item(&item(
    "Slower",
    "win.speed-slower",
    Action::Speed(SpeedChange::Slower),
  ));
  speed.append_item(&item(
    "Normal",
    "win.speed-reset",
    Action::Speed(SpeedChange::Reset),
  ));
  let section = gio::Menu::new();
  section.append_submenu(Some("Tracks"), &tracks);
  section.append_submenu(Some("Speed"), &speed);
  section
}

fn picture_section() -> gio::Menu {
  let aspect = gio::Menu::new();
  for mode in AspectMode::ALL {
    let item = gio::MenuItem::new(Some(mode.label()), None);
    item.set_action_and_target_value(Some("win.aspect"), Some(&mode.id().to_variant()));
    aspect.append_item(&item);
  }
  let flip = gio::Menu::new();
  flip.append(Some("Horizontal"), Some("win.flip-horizontal"));
  flip.append(Some("Vertical"), Some("win.flip-vertical"));
  let section = gio::Menu::new();
  section.append_submenu(Some("Aspect Ratio"), &aspect);
  section.append(Some("Rotate"), Some("win.rotate"));
  section.append_submenu(Some("Flip"), &flip);
  section
}

fn window_section() -> gio::Menu {
  let section = gio::Menu::new();
  section.append_item(&item(
    "Show or Hide Playlist",
    "win.toggle-playlist",
    Action::TogglePlaylist,
  ));
  section.append(Some("Always on Top"), Some("win.always-on-top"));
  section.append(Some("Screenshot"), Some("win.screenshot"));
  section
}

/// Opens the menu where the pointer is on a right click on `video`.
pub fn install(video: &gtk::Widget) {
  let popover = gtk::PopoverMenu::from_model(Some(&model()));
  popover.set_parent(video);
  popover.set_has_arrow(false);
  popover.set_halign(gtk::Align::Start);
  let owned = popover.clone();
  video.connect_destroy(move |_| owned.unparent());
  let click = gtk::GestureClick::builder()
    .button(gdk::BUTTON_SECONDARY)
    .build();
  click.connect_pressed(move |_, _, x, y| {
    // Built again each time, so the keys shown are the current ones.
    popover.set_menu_model(Some(&model()));
    popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    popover.popup();
  });
  video.add_controller(click);
}
