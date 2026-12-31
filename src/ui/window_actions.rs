//! Window actions for the picture and the window (T-23, T-26, T-31): aspect ratio, rotate, flips, speed and track
//! cycling, always on top and screenshot, their keys (A, R, S, T) and the context menu on a right click. The menu
//! items are `win.*` actions, so the header menu can use them too.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib};

use super::mouse::Activity;
use super::osd::Osd;
use super::{context_menu, ontop, session, snapshot};
use crate::keymap::{Action, SpeedChange};
use crate::player::engine::Engine;
use crate::player::screenshot;
use crate::player::video_adjust::{AspectMode, Flip};

const ASPECT: &str = "aspect";
const ROTATE: &str = "rotate";
const FLIP_HORIZONTAL: &str = "flip-horizontal";
const FLIP_VERTICAL: &str = "flip-vertical";
const ON_TOP: &str = "always-on-top";
const SHOT: &str = "screenshot";
const TOGGLE_PLAYLIST: &str = "toggle-playlist";

/// The action a plain key triggers, if any. Only keys the keymap does not use.
pub fn action_for_key(character: char) -> Option<&'static str> {
  match character {
    'a' => Some("aspect-next"),
    'r' => Some(ROTATE),
    's' => Some(SHOT),
    't' => Some(ON_TOP),
    _ => None,
  }
}

/// Adds the actions, keys and context menu once the overlay is in a window.
pub fn install(
  overlay: &gtk::Overlay,
  video: &impl IsA<gtk::Widget>,
  engine: &Rc<Engine>,
  osd: Rc<Osd>,
  activity: Activity,
) {
  let (engine, video) = (Rc::downgrade(engine), video.clone().upcast::<gtk::Widget>());
  let done = std::cell::Cell::new(false);
  overlay.connect_realize(move |overlay| {
    let Some(window) = overlay.root().and_downcast::<adw::ApplicationWindow>() else {
      return;
    };
    let Some(engine) = engine.upgrade() else {
      return;
    };
    if done.replace(true) {
      return;
    }
    add_actions(&window, &engine, &osd, &video);
    add_keys(&window, activity.clone());
    context_menu::install(&video);
  });
}

fn add_actions(
  window: &adw::ApplicationWindow,
  engine: &Rc<Engine>,
  osd: &Rc<Osd>,
  video: &gtk::Widget,
) {
  add_aspect(window, engine, osd);
  add_rotate(window, engine, osd);
  add_flip(window, engine, osd, FLIP_HORIZONTAL, Flip::Horizontal);
  add_flip(window, engine, osd, FLIP_VERTICAL, Flip::Vertical);
  add_speed_and_tracks(window, engine, osd);
  add_screenshot(window, engine, osd, video);
  add_on_top(window, osd);
  add_playlist_toggle(window);
}

/// The right-click menu entry for the playlist panel; the key goes through `keys`.
fn add_playlist_toggle(window: &adw::ApplicationWindow) {
  let action = gio::SimpleAction::new(TOGGLE_PLAYLIST, None);
  action.connect_activate(|_, _| session::toggle_playlist());
  window.add_action(&action);
}

fn show_error(osd: &Osd, what: &str, error: &dyn std::fmt::Display) {
  glib::g_warning!("blockbuster", "{what}: {error}");
  osd.show(what);
}

fn add_aspect(window: &adw::ApplicationWindow, engine: &Rc<Engine>, osd: &Rc<Osd>) {
  let action = gio::SimpleAction::new_stateful(
    ASPECT,
    Some(glib::VariantTy::STRING),
    &AspectMode::Auto.id().to_variant(),
  );
  let (shared_engine, shared_osd) = (engine.clone(), osd.clone());
  action.connect_activate(move |action, parameter| {
    let (engine, osd) = (&shared_engine, &shared_osd);
    let mode = parameter
      .and_then(|value| value.str())
      .and_then(AspectMode::from_id);
    if let Some(mode) = mode {
      apply_aspect(action, engine, osd, mode);
    }
  });
  window.add_action(&action);
  let next = gio::SimpleAction::new("aspect-next", None);
  let (action, engine, osd) = (action.clone(), engine.clone(), osd.clone());
  next.connect_activate(move |_, _| {
    let current = action
      .state()
      .and_then(|state| state.str().and_then(AspectMode::from_id));
    apply_aspect(
      &action,
      &engine,
      &osd,
      current.unwrap_or(AspectMode::Auto).next(),
    );
  });
  window.add_action(&next);
}

fn apply_aspect(action: &gio::SimpleAction, engine: &Engine, osd: &Osd, mode: AspectMode) {
  match engine.set_aspect_mode(mode) {
    Ok(()) => {
      action.set_state(&mode.id().to_variant());
      osd.show(&format!("Aspect ratio: {}", mode.label()));
    }
    Err(error) => show_error(osd, "Cannot change the aspect ratio", &error),
  }
}

fn add_rotate(window: &adw::ApplicationWindow, engine: &Rc<Engine>, osd: &Rc<Osd>) {
  let action = gio::SimpleAction::new(ROTATE, None);
  let (engine, osd) = (engine.clone(), osd.clone());
  action.connect_activate(move |_, _| match engine.rotate_video() {
    Ok(degrees) => osd.show(&format!("Rotation: {degrees}°")),
    Err(error) => show_error(&osd, "Cannot rotate the video", &error),
  });
  window.add_action(&action);
}

fn add_flip(
  window: &adw::ApplicationWindow,
  engine: &Rc<Engine>,
  osd: &Rc<Osd>,
  name: &str,
  flip: Flip,
) {
  let action = gio::SimpleAction::new_stateful(name, None, &false.to_variant());
  let (engine, osd) = (engine.clone(), osd.clone());
  action.connect_activate(move |action, _| {
    let on = !action
      .state()
      .and_then(|state| state.get::<bool>())
      .unwrap_or(false);
    match engine.set_flip(flip, on) {
      Ok(()) => {
        action.set_state(&on.to_variant());
        osd.show(if on { "Flipped" } else { "Not flipped" });
      }
      Err(error) => show_error(&osd, "Cannot flip the video", &error),
    }
  });
  window.add_action(&action);
}

fn add_speed_and_tracks(window: &adw::ApplicationWindow, engine: &Rc<Engine>, osd: &Rc<Osd>) {
  let speeds = [
    ("speed-faster", SpeedChange::Faster),
    ("speed-slower", SpeedChange::Slower),
    ("speed-reset", SpeedChange::Reset),
  ];
  for (name, change) in speeds {
    let action = gio::SimpleAction::new(name, None);
    let (engine, osd) = (engine.clone(), osd.clone());
    action.connect_activate(move |_, _| {
      let outcome = engine.perform(Action::Speed(change), &crate::keymap::seek_steps());
      if let Some(outcome) = outcome {
        osd.show(&outcome.message());
      }
    });
    window.add_action(&action);
  }
  for (name, key) in [
    ("next-audio", Action::CycleAudio),
    ("next-subtitle", Action::CycleSubtitle),
  ] {
    let action = gio::SimpleAction::new(name, None);
    let (engine, osd) = (engine.clone(), osd.clone());
    action.connect_activate(move |_, _| {
      if let Some(outcome) = engine.perform(key, &crate::keymap::seek_steps()) {
        osd.show(&outcome.message());
      }
    });
    window.add_action(&action);
  }
}

fn add_screenshot(
  window: &adw::ApplicationWindow,
  engine: &Rc<Engine>,
  osd: &Rc<Osd>,
  video: &gtk::Widget,
) {
  let action = gio::SimpleAction::new(SHOT, None);
  let (engine, osd, video) = (engine.clone(), osd.clone(), video.clone());
  action.connect_activate(move |_, _| take_screenshot(&engine, &osd, &video));
  window.add_action(&action);
}

fn take_screenshot(engine: &Engine, osd: &Osd, video: &gtk::Widget) {
  let Some(stem) = engine.media_stem() else {
    osd.show("Nothing to capture");
    return;
  };
  let dir = pictures_dir();
  let name = screenshot::file_name(&stem, &time_stamp());
  let path = screenshot::unique_path(&dir, &name, |candidate| candidate.exists());
  match save_frame(engine, video, &path) {
    Ok(()) => osd.show(&format!("Saved {name} in {}", dir.display())),
    Err(error) => {
      let _ = std::fs::remove_file(&path);
      let what = format!("Cannot save the screenshot to {}", dir.display());
      show_error(osd, &what, &error);
    }
  }
}

/// mpv's decoded frame; when mpv cannot make one (hardware frames), the picture as the window shows it.
fn save_frame(engine: &Engine, video: &gtk::Widget, path: &std::path::Path) -> Result<(), String> {
  if engine.save_screenshot(path).is_ok() {
    return Ok(());
  }
  snapshot::save_png(video, path)
}

fn pictures_dir() -> std::path::PathBuf {
  screenshot::target_dir(
    glib::user_special_dir(glib::UserDirectory::Pictures),
    glib::home_dir(),
    |dir| dir.is_dir(),
  )
}

fn time_stamp() -> String {
  glib::DateTime::now_local()
    .and_then(|now| now.format("%Y%m%d-%H%M%S"))
    .map_or_else(|_| "frame".to_string(), |text| text.to_string())
}

fn add_on_top(window: &adw::ApplicationWindow, osd: &Rc<Osd>) {
  let action = gio::SimpleAction::new_stateful(ON_TOP, None, &false.to_variant());
  let osd = osd.clone();
  action.connect_activate(move |action, _| {
    let on = !action
      .state()
      .and_then(|state| state.get::<bool>())
      .unwrap_or(false);
    match ontop::set(on) {
      Ok(message) => {
        action.set_state(&on.to_variant());
        osd.show(message);
      }
      Err(hint) => osd.show(hint),
    }
  });
  window.add_action(&action);
}

/// Whether no modifier that changes a key's meaning is held. Lock keys and mouse buttons do not count.
fn is_plain(shift: bool, ctrl: bool, alt: bool, logo: bool) -> bool {
  !(shift || ctrl || alt || logo)
}

fn plain_state(state: gdk::ModifierType) -> bool {
  is_plain(
    state.contains(gdk::ModifierType::SHIFT_MASK),
    state.contains(gdk::ModifierType::CONTROL_MASK),
    state.contains(gdk::ModifierType::ALT_MASK),
    state.contains(gdk::ModifierType::SUPER_MASK),
  )
}

/// Plain letters, after the focused widget had its chance (bubble phase), so text fields keep their typing.
fn add_keys(window: &adw::ApplicationWindow, activity: Activity) {
  let controller = gtk::EventControllerKey::new();
  let target = window.downgrade();
  controller.connect_key_pressed(move |_, key, _, state| {
    let name = key
      .to_unicode()
      .filter(|_| plain_state(state))
      .and_then(|c| action_for_key(c.to_ascii_lowercase()));
    match (name, target.upgrade()) {
      (Some(name), Some(window)) => {
        activity();
        let _ = WidgetExt::activate_action(&window, &format!("win.{name}"), None);
        glib::Propagation::Stop
      }
      _ => glib::Propagation::Proceed,
    }
  });
  window.add_controller(controller);
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_keys_do_not_clash_with_the_keymap() {
    use crate::keymap::{lookup, Key, Modifiers};
    for character in ['a', 'r', 's', 't'] {
      assert!(action_for_key(character).is_some());
      assert_eq!(lookup(Key::Char(character), Modifiers::NONE), None);
    }
    assert_eq!(action_for_key('m'), None);
  }

  #[test]
  fn lock_keys_and_buttons_are_not_modifiers() {
    let state = gdk::ModifierType::LOCK_MASK
      | gdk::ModifierType::BUTTON1_MASK
      | gdk::ModifierType::NO_MODIFIER_MASK;
    assert!(plain_state(state));
    assert!(!plain_state(state | gdk::ModifierType::CONTROL_MASK));
    assert!(is_plain(false, false, false, false));
    assert!(!is_plain(false, false, true, false));
  }
}
