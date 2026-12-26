//! The right-click menu on the picture (AC-7.6): open, tracks, speed, aspect ratio, rotate and flip, always on top
//! and screenshot. Every item is a `win.*` action (see `window_actions`).

use gtk::prelude::*;
use gtk::{gdk, gio};

use crate::player::video_adjust::AspectMode;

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
  section.append(Some("Open Files…"), Some("win.open-files"));
  section.append(Some("Open Folder…"), Some("win.open-folder"));
  section
}

fn playback_section() -> gio::Menu {
  let tracks = gio::Menu::new();
  tracks.append(Some("Next Audio Track"), Some("win.next-audio"));
  tracks.append(Some("Next Subtitle Track"), Some("win.next-subtitle"));
  let speed = gio::Menu::new();
  speed.append(Some("Faster"), Some("win.speed-faster"));
  speed.append(Some("Slower"), Some("win.speed-slower"));
  speed.append(Some("Normal"), Some("win.speed-reset"));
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
    popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    popover.popup();
  });
  video.add_controller(click);
}
